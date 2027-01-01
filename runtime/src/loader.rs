//! Sets up guest memory and starts the game.
//!
//! The game's data sections are read from the player's own files at run time,
//! at the same addresses the recompiler used.

use crate::cpu::{Cpu, GuestFn, Host, IMPORT_BASE};
use crate::{host, pe};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

const STACK_TOP: u32 = 0x7000_0000;
const STACK_SIZE: u32 = 0x0040_0000;
const THREAD_BLOCK: u32 = 0x7ffd_0000;
/// Rust frames stand in for the guest's calls, so the host stack has to be deep.
const HOST_STACK: usize = 512 * 1024 * 1024;

/// DLLs Windows would start before the program, dependencies first. The others
/// wait for LoadLibrary.
const STARTED_FIRST: &[&str] = &["msvcrt.dll", "msvcirt.dll", "newtoolsr.dll"];

pub struct Module {
    pub file: &'static str,
    pub base: u32,
    pub sha256: &'static str,
    /// `pe::Image::fingerprint` of that file: its code, and the places in its
    /// data that name places in the code.
    pub code: &'static str,
    pub pointers: &'static str,
    /// A program, which starts a program of its own with the DLLs after it.
    /// A port can carry several, such as a game's DOS and Windows versions,
    /// and starts the one the game folder holds.
    pub program: bool,
    /// The version players know a program by, from `recompVersionNames`, such
    /// as `patched to 1.23`. The launcher names the version it finds with it.
    pub name: &'static str,
}

/// The name of the version in a folder or disc image, when its program is
/// one the port carries and has a name for.
pub(crate) fn version_in(game: &Game, place: &str) -> Option<&'static str> {
    let path = std::path::Path::new(place);
    // A repacked game is the version of its installed game.
    let installed;
    let place = match repack_in(game, path) {
        Some(repack) => {
            installed = repack.install.display().to_string();
            installed.as_str()
        }
        None => place,
    };
    let path = std::path::Path::new(place);
    let program = if host::disc::is_image(path) {
        programs_on_image(game, path).first().copied()?
    } else {
        let program = program_in(game, place);
        let path = find_file(place, program[0].file)?;
        fits(file_fit(&program[0], &path)).then_some(program)?
    };
    Some(program[0].name).filter(|name| !name.is_empty())
}

/// The port's programs that a disc image holds, by their contents.
fn programs_on_image(game: &Game, image: &std::path::Path) -> Vec<&'static [Module]> {
    let Ok(mut disc) = host::disc::Disc::open(image) else { return Vec::new() };
    let files = disc.files();
    best_fitting(programs(game), |module| {
        let name = without_tag(module.file);
        let places: Vec<String> = std::iter::once(name.to_string()).chain(install_folders().iter().map(|folder| format!("{folder}/{name}"))).collect();
        let Some(entry) = places.iter().find_map(|place| files.iter().find(|entry| entry.path.eq_ignore_ascii_case(place))) else { return Fit::Different("not there") };
        match disc.read(entry) {
            Ok(data) => checked_file(module, &format!("{} : {}", image.display(), entry.path), &data),
            Err(_) => Fit::Different("can't be read"),
        }
    })
}

/// The programs whose first file fits, as `fit_of` finds it: those of a supported
/// release, or if there are none, those an untested release fits. Two versions
/// of one program share a name, so the exact build counts first.
fn best_fitting(all: Vec<&'static [Module]>, mut fit_of: impl FnMut(&Module) -> Fit) -> Vec<&'static [Module]> {
    let verdicts: Vec<(&'static [Module], Fit)> = all.into_iter().map(|program| (program, fit_of(&program[0]))).collect();
    let wanted = if verdicts.iter().any(|(_, fit)| *fit == Fit::Supported) { Fit::Supported } else { Fit::Untested };
    verdicts.into_iter().filter(|(_, fit)| *fit == wanted).map(|(program, _)| program).collect()
}

/// Whether a folder holds what's at the top of a disc image, its files and folders, as a
/// copy of that disc does. A copy of the installed game alone, such as one made of a
/// read-only folder, holds the same programs but not the disc.
fn holds_disc(folder: &std::path::Path, image: &std::path::Path) -> bool {
    let Ok(mut disc) = host::disc::Disc::open(image) else { return false };
    let mut tops: Vec<String> = disc.files().iter().filter_map(|entry| entry.path.split('/').next().map(str::to_string)).collect();
    tops.sort_unstable_by_key(|top| top.to_ascii_uppercase());
    tops.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let Ok(here) = std::fs::read_dir(folder) else { return false };
    let here: Vec<String> = here.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    !tops.is_empty() && tops.iter().all(|top| here.iter().any(|name| name.eq_ignore_ascii_case(top)))
}

/// Whether the folder has each of these programs, the same builds.
fn holds(folder: &std::path::Path, wanted: &[&[Module]]) -> bool {
    let folder = folder.to_string_lossy();
    !wanted.is_empty() && wanted.iter().all(|program| program.iter().all(|module| find_file(&folder, module.file).is_some_and(|path| fits(file_fit(module, &path)))))
}

/// The programs a port carries: each program's module, then its DLLs.
fn programs(game: &Game) -> Vec<&'static [Module]> {
    let modules = game.modules;
    let starts: Vec<usize> = (0..modules.len()).filter(|&index| index == 0 || modules[index].program).collect();
    starts.iter().enumerate().map(|(n, &start)| &modules[start..starts.get(n + 1).copied().unwrap_or(modules.len())]).collect()
}

/// The program whose file is in the folder, the exact build first, since two
/// versions of one program can have the same name; or else the first. A
/// program of the chosen renderer comes before the others (see
/// `choose_renderer`).
pub(crate) fn program_in(game: &Game, folder: &str) -> &'static [Module] {
    let all = programs(game);
    let preferred = *PREFERRED_PROGRAM.lock().unwrap();
    let chosen = |program: &&[Module]| preferred.is_some_and(|file| same_program(program[0].file, file));
    let fit = |program: &&[Module]| find_file(folder, program[0].file).map(|path| file_fit(&program[0], &path));
    let matches = |program: &&[Module]| fit(program) == Some(Fit::Supported);
    // Another release with the same code, such as a translation nobody tried.
    let untested = |program: &&[Module]| fit(program) == Some(Fit::Untested);
    let present = |program: &&[Module]| find_file(folder, program[0].file).is_some();
    let first = |test: &dyn Fn(&&[Module]) -> bool| all.iter().copied().find(|program| test(program));
    first(&|p| chosen(p) && matches(p))
        .or_else(|| first(&matches))
        .or_else(|| first(&|p| chosen(p) && untested(p)))
        .or_else(|| first(&untested))
        .or_else(|| first(&|p| chosen(p) && present(p)))
        .or_else(|| first(&present))
        .unwrap_or(all[0])
}

/// The program file a renderer stands for, when the game's renderers are
/// separate programs, as Extreme Assault's `XA_3DFX.EXE` (Glide) and `XA.EXE`
/// (software) are: `recompRenderers` then names the file in place of a switch.
static PREFERRED_PROGRAM: std::sync::Mutex<Option<&'static str>> = std::sync::Mutex::new(None);

/// Whether a module's file, such as `XA.EXE@1.1`, is the program `file` names.
fn same_program(module: &str, file: &str) -> bool {
    let name = without_tag(module);
    name.rsplit('/').next().unwrap_or(name).eq_ignore_ascii_case(file)
}

/// The program a renderer's switch names, if it names one of the port's programs.
fn renderer_program(game: &Game, index: usize) -> Option<&'static str> {
    let (switch, _) = *game.renderers.get(index)?;
    programs(game).iter().any(|program| same_program(program[0].file, switch)).then_some(switch)
}

/// Makes the programs of the chosen renderer the ones started, when there's one in the folder.
pub(crate) fn choose_renderer(game: &Game, index: usize) {
    *PREFERRED_PROGRAM.lock().unwrap() = renderer_program(game, index);
}

/// Whether the folder can run the renderer: always, unless the renderer is a
/// program of its own that the folder lacks, such as Glide on the German disc,
/// which has only the software `XA.EXE`. A disc image has its own programs, or
/// those of its unpacked copy, which a patch may have added to.
pub(crate) fn renderer_available(game: &Game, folder: &str, index: usize) -> bool {
    let Some(file) = renderer_program(game, index) else { return index < game.renderers.len() };
    let path = std::path::Path::new(folder);
    let unpacked;
    let mut folder = folder;
    // A repacked game has the programs of its installed game.
    if let Some(repack) = repack_in(game, path) {
        unpacked = repack.install.display().to_string();
        folder = &unpacked;
    } else if host::disc::is_image(path) {
        match unpacked_copy(game, path) {
            Some(copy) => {
                unpacked = copy.display().to_string();
                folder = &unpacked;
            }
            None => return programs_on_image(game, path).iter().any(|program| same_program(program[0].file, file)),
        }
    }
    programs(game).iter().any(|program| same_program(program[0].file, file) && find_file(folder, program[0].file).is_some_and(|path| fits(file_fit(&program[0], &path))))
}

/// The chosen renderer if the folder can run it, or else the first it can.
pub(crate) fn usable_renderer(game: &Game, folder: &str, chosen: usize) -> usize {
    if game.renderers.is_empty() || renderer_available(game, folder, chosen) {
        return chosen;
    }
    (0..game.renderers.len()).find(|&index| renderer_available(game, folder, index)).unwrap_or(chosen)
}

/// Larger than any program of the game: nothing bigger is read as one.
const LARGEST_PROGRAM: usize = 16 << 20;

/// How a file stands to a module's translated code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fit {
    /// The release translated.
    Supported,
    /// Another release, such as a translation, whose code and every address of
    /// it in its data are the translated one's: the code fits it, and its data
    /// comes from the player's file. Nobody tried it.
    Untested,
    /// Not a file the code fits, and why, for the log.
    Different(&'static str),
}

/// Whether the translated code fits a file of this verdict.
fn fits(fit: Fit) -> bool {
    !matches!(fit, Fit::Different(_))
}

/// How the file with these contents and this SHA-256 stands to the module.
fn fit(module: &Module, data: &[u8], found: &str) -> Fit {
    if found == module.sha256 {
        return Fit::Supported;
    }
    if module.code.is_empty() {
        return Fit::Different("the port has no fingerprint of its code");
    }
    let image = (data.len() <= LARGEST_PROGRAM).then(|| pe::Image::parse_any(data)).flatten();
    let Some(mut image) = image else { return Fit::Different("not a program this can read") };
    image.rebase(module.base);
    let (code, pointers) = image.fingerprint();
    if code != module.code {
        Fit::Different("its code differs")
    } else if pointers != module.pointers {
        Fit::Different("its data names other places in the code")
    } else {
        Fit::Untested
    }
}

/// `checked_file` for a file on disk.
fn file_fit(module: &Module, path: &std::path::Path) -> Fit {
    let data = std::fs::read(path).unwrap_or_default();
    checked_file(module, &path.display().to_string(), &data)
}

/// Checks a file against a module, and writes its hash and the verdict to the
/// log, so a player's log says which version they have even when it isn't a
/// supported one (the supported versions' hashes are in the README). Once per
/// file and contents, since the launcher checks again whenever the folder changes.
fn checked_file(module: &Module, place: &str, data: &[u8]) -> Fit {
    static LOGGED: std::sync::Mutex<Vec<(String, Fit)>> = std::sync::Mutex::new(Vec::new());
    let found: String = Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect();
    let key = format!("{} {} {place} {found}", module.file, module.sha256);
    let mut logged = LOGGED.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(&(_, verdict)) = logged.iter().find(|(known, _)| *known == key) {
        return verdict;
    }
    let verdict = fit(module, data, &found);
    let words = match verdict {
        Fit::Supported => "supported".to_string(),
        Fit::Untested => "an untested release with the supported one's code".to_string(),
        Fit::Different(why) => format!("not {}: {why}", without_tag(module.file)),
    };
    crate::runlog::line(&format!("checked {place}: {} bytes, sha256 {found}, {words}", data.len()));
    logged.push((key, verdict));
    verdict
}

/// Folders of an unpacked disc whose files the game's installer copied to the
/// game's own folder, from `recompInstall`, such as `EXTREME/ROOT` and then
/// `EXTREME`. The game then runs on the disc's files as if installed: a file
/// that isn't in the game folder is looked for in these.
static INSTALL_FOLDERS: std::sync::OnceLock<&'static [&'static str]> = std::sync::OnceLock::new();

pub(crate) fn install_folders() -> &'static [&'static str] {
    INSTALL_FOLDERS.get().copied().unwrap_or(&[])
}

/// The game's CD as its table of contents says, from `recompCdTracks`: where
/// each track starts, in sectors from the start of the disc, track 1 first,
/// and where the disc ends. Empty when the port doesn't give it.
static CD_TRACKS: std::sync::OnceLock<&'static [u32]> = std::sync::OnceLock::new();

pub(crate) fn cd_tracks() -> &'static [u32] {
    CD_TRACKS.get().copied().unwrap_or(&[])
}

/// A module's file name without the tag that tells two versions apart, as
/// in `XA_3DFX.EXE@1.1`.
fn without_tag(name: &str) -> &str {
    name.split_once('@').map_or(name, |(path, _)| path)
}

pub struct Game {
    pub title: &'static str,
    /// The release, from the generated repo's `VERSION` file, such as `0.5-beta`.
    pub version: &'static str,
    pub needs: &'static str,
    pub command: &'static str,
    /// Command-line switches, the guest address each sets to 1, and its label.
    /// With address 0 the game reads the switch itself, from its command line.
    pub switches: &'static [(&'static str, u32, &'static str)],
    /// The renderers the launcher offers, from `recompRenderers`: the game's own switch that
    /// picks each, or the program file that is that renderer, and its label. The first is the
    /// default.
    pub renderers: &'static [(&'static str, &'static str)],
    /// The languages the launcher offers, from `recompLanguages`, the same way.
    pub languages: &'static [(&'static str, &'static str)],
    /// Mods the player can turn off in the launcher: the file in `mods/`, its
    /// label, whether it starts on, and whether its row is on the launcher's
    /// advanced page. Mods not listed are always on.
    pub mods: &'static [(&'static str, &'static str, bool, bool)],
    pub modules: &'static [Module],
    /// Each program's translated functions, by address: one table per program crate.
    pub tables: &'static [&'static [(u32, GuestFn)]],
    pub icon: &'static [u8],
    /// CD music files, from `recompMusic`: see `host::State::music`.
    pub music: &'static [(&'static str, u32, u32)],
    /// Registry strings the game expects from its installer, from
    /// `recompRegistry`: the key and name, and the text.
    pub registry: &'static [(&'static str, &'static str)],
    /// The volume label of the game's CD, from `recompCd`. With one, the game
    /// finds a CD drive D: with that label, which is the game folder.
    pub cd: &'static str,
    /// Folders of the disc that its installer copied into the game's folder,
    /// from `recompInstall`: see `install_folders`.
    pub install: &'static [&'static str],
    /// The CD's track layout, from `recompCdTracks`: see `cd_tracks`.
    pub cd_tracks: &'static [u32],
    /// Exit codes besides 0 that mean the player quit, from `recompNormalExits`.
    pub normal_exits: &'static [i32],
}

/// A program with no console would otherwise end without a word, so a crash
/// goes into `<program>.log` and tells the player.
fn report_crashes(title: &'static str) {
    std::panic::set_hook(Box::new(move |information| {
        let text = format!("{title} stopped with an error:\n\n{information}");
        let backtrace = std::backtrace::Backtrace::force_capture();
        crate::runlog::write_panic(&format!("\n{text}\n\nbacktrace:\n{backtrace}\n"));
        let text = match crate::runlog::path() {
            Some(path) => format!("{text}\n\nPlease send this file with your report:\n{}", path.display()),
            None => text,
        };
        if crate::runlog::automated() {
            eprintln!("{text}");
        } else {
            host::video::show_error(title, &text);
        }
    }));
}

#[cfg(test)]
mod crash_tests;
#[cfg(test)]
mod fit_tests;

/// What the run chose, at the top of `recomp.log`.
fn log_settings(game: &Game, settings: &Settings, folder: &str, command: &str) {
    let on = |list: Vec<&str>| if list.is_empty() { "none".to_string() } else { list.join(", ") };
    crate::runlog::line(&format!("game folder: {folder}"));
    if let Some((_, label)) = game.renderers.get(settings.renderer) {
        crate::runlog::line(&format!("renderer: {label}"));
    }
    if let Some((_, label)) = game.languages.get(settings.language) {
        crate::runlog::line(&format!("language: {label}"));
    }
    let switches: Vec<&str> = game.switches.iter().zip(&settings.switches).filter(|(_, on)| **on).map(|((name, _, _), _)| *name).collect();
    crate::runlog::line(&format!("switches: {}", on(switches)));
    let off: Vec<&str> = game.mods.iter().zip(&settings.mods).filter(|(_, on)| !**on).map(|((file, _, _, _), _)| *file).collect();
    crate::runlog::line(&format!("mods off: {}", on(off)));
    crate::runlog::line(&format!(
        "3D height {}, aspect {}, fullscreen {}, vsync {}, Glide on the processor {}",
        settings.height,
        host::aspect::NAMES.get(settings.aspect).copied().unwrap_or("?"),
        settings.fullscreen,
        settings.vsync,
        settings.processor
    ));
    crate::runlog::line(&format!("command: {command}"));
    crate::runlog::line("--- the game's output ---");
}

/// The game folder's name that every port knows: where earlier builds unpacked
/// discs, and where a player may put the game's files by hand.
const PLAIN_FOLDER: &str = "game";

/// The folder a port unpacks or copies a disc into, `<program>-game`, so that
/// ports whose programs are in one folder each keep their own.
pub(crate) fn own_folder_name() -> String {
    format!("{}-game", host::launcher::program_name())
}

/// Without a path, the game folder is `<program>-game` or `game` here or beside
/// the program, or else this folder or the program's own, for a build copied in
/// with the game's files.
pub(crate) fn default_folder(game: &Game) -> String {
    let program = std::env::current_exe().ok().and_then(|path| Some(path.parent()?.to_path_buf()));
    // With the XDG folders chosen, an unpacked disc is in the data folder.
    let bases = [Some(std::path::PathBuf::new()), program.clone(), host::launcher::files_folder()];
    let own = own_folder_name();
    let mut places: Vec<std::path::PathBuf> = bases.into_iter().flatten().flat_map(|base| [base.join(&own), base.join(PLAIN_FOLDER)]).collect();
    places.push(std::path::PathBuf::from("."));
    places.extend(program);
    let firsts: Vec<&str> = programs(game).iter().map(|program| program[0].file).collect();
    let found = places.iter().map(|place| place.to_string_lossy().to_string()).find(|place| firsts.iter().any(|file| find_file(place, file).is_some()));
    found.unwrap_or(own)
}

/// A repacked game, as someone made it for DOSBox: the installed game in one
/// folder and the CD as an image in another, such as `HDD/BLUEBYTE/EXTREME` and
/// `CD/track01.cue` (a `.iso` and an Ogg file for each audio track). Neither
/// alone is the game: the installer put only a part on the disk, and the rest
/// is read from the CD. The player picks the folder that holds both.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Repack {
    /// The folder with the game's program, which is the installed game.
    pub install: std::path::PathBuf,
    /// The CD's image, a `.cue` sheet or a single image file.
    pub image: std::path::PathBuf,
}

/// The folders below `folder` down to `depth` levels, folder first, each level in name
/// order, and at most `LOOK_AT` of them, so a wrong pick such as a home folder is quick.
fn folders_below(folder: &std::path::Path, depth: usize) -> Vec<std::path::PathBuf> {
    const LOOK_AT: usize = 300;
    let mut found = vec![folder.to_path_buf()];
    let mut from = 0;
    for _ in 0..depth {
        let to = found.len();
        for index in from..to {
            let mut inside: Vec<std::path::PathBuf> = std::fs::read_dir(&found[index]).into_iter().flatten().flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())).map(|entry| entry.path()).collect();
            inside.sort();
            found.extend(inside);
            found.truncate(LOOK_AT);
        }
        from = to;
    }
    found
}

/// Whether a folder has one of the port's programs in it, as a file of its own with the
/// right contents, and not in one of the folders `recompInstall` names (`EXTREME`, `EXTREME/ROOT`).
/// Those make a folder above the installed game look like it holds the game too, and the
/// installed game's files would be copied from the wrong place (2026-12-06: the disc's
/// 1.1 programs ran instead of the patched ones).
pub(crate) fn holds_programs_itself(game: &Game, folder: &std::path::Path) -> bool {
    let direct = |name: &str| {
        let mut path = folder.to_path_buf();
        for part in without_tag(name).split('/') {
            path = std::fs::read_dir(&path).ok()?.flatten().find(|entry| entry.file_name().to_string_lossy().eq_ignore_ascii_case(part)).map(|entry| entry.path())?;
        }
        Some(path)
    };
    programs(game).iter().any(|program| program.iter().all(|module| direct(module.file).is_some_and(|path| fits(file_fit(module, &path)))))
}

/// Whether the folder holds a repacked game (see `Repack`): not a game folder itself, with
/// one below that is, and a disc image of this game beside it or below. Folders that
/// qualify are remembered for the session; the others are looked at again, since the player
/// may be fixing them.
pub(crate) fn repack_in(game: &Game, folder: &std::path::Path) -> Option<Repack> {
    static KNOWN: std::sync::Mutex<Vec<(std::path::PathBuf, Repack)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, repack)) = KNOWN.lock().ok()?.iter().find(|(known, _)| known == folder) {
        return Some(repack.clone()).filter(|repack| repack.install.is_dir() && repack.image.exists());
    }
    if !folder.is_dir() || check_folder(game, &folder.to_string_lossy()).is_ok() {
        return None;
    }
    let install = folders_below(folder, 3).into_iter().skip(1).find(|inside| holds_programs_itself(game, inside))?;
    let image = folders_below(folder, 2).into_iter().filter(|inside| !inside.starts_with(&install)).find_map(|inside| host::disc::image_in(&inside).filter(|image| check_image(game, image).is_ok()))?;
    let repack = Repack { install, image };
    KNOWN.lock().ok()?.push((folder.to_path_buf(), repack.clone()));
    Some(repack)
}

/// Copies a folder's files into another that exists, over what's there. Names are matched
/// without regard to case, as on the DOS and Windows the files come from, and a copied
/// file isn't read-only whatever it was on a disc.
fn copy_over(from: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("The game couldn't be copied into {}: {error}", to.display());
    std::fs::create_dir_all(to).map_err(failed)?;
    for entry in std::fs::read_dir(from).map_err(|error| format!("{} can't be read: {error}", from.display()))?.flatten() {
        let name = entry.file_name();
        let existing = std::fs::read_dir(to).map_err(failed)?.flatten().find(|other| other.file_name().eq_ignore_ascii_case(&name)).map(|other| other.path());
        let place = existing.unwrap_or_else(|| to.join(&name));
        if entry.file_type().map_err(failed)?.is_dir() {
            copy_over(&entry.path(), &place)?;
        } else {
            std::fs::copy(entry.path(), &place).map_err(|error| format!("{} can't be copied: {error}", entry.path().display()))?;
            if let Ok(meta) = std::fs::metadata(&place) {
                let mut permissions = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                permissions.set_readonly(false);
                let _ = std::fs::set_permissions(&place, permissions);
            }
        }
    }
    Ok(())
}

/// The port's programs that a folder holds, by their contents.
fn programs_in(game: &Game, folder: &std::path::Path) -> Vec<&'static [Module]> {
    let folder = folder.to_string_lossy();
    best_fitting(programs(game), |module| find_file(&folder, module.file).map_or(Fit::Different("not there"), |path| file_fit(module, &path)))
}

/// Makes the folder a repacked game runs in, unless that's done: the CD's image unpacked,
/// as for any disc, with the installed game's files over it, which are the patched
/// programs. The CD's music stays in the player's files (see `cue::keep`). Returns the
/// folder. `progress` gets the bytes written so far and the total.
pub(crate) fn assemble_repack(game: &Game, repack: &Repack, progress: &mut dyn FnMut(u64, u64)) -> Result<String, String> {
    check_image(game, &repack.image).map_err(|problem| format!("{} can't use this disc image:\n{}\n\n{problem}", game.title, repack.image.display()))?;
    let base = host::launcher::files_folder().unwrap_or_default();
    // Put together earlier only if the disc's files are there too: a copy of the installed
    // game alone has the same programs and no CD (the zone `repack` ran in one, 2026-12-12).
    let (target, done) = target_with(&base, &programs_in(game, &repack.install), &|folder| holds_disc(folder, &repack.image));
    if !done {
        if target.exists() {
            return Err(format!("{} is in the way: it holds other files. Move or delete it.", target.display()));
        }
        println!("unpacking {} into {}, with the game from {} over it", repack.image.display(), target.display(), repack.install.display());
        host::disc::unpack_with(&repack.image, &target, progress, &mut |partial| copy_over(&repack.install, partial))?;
        choose_cd_music(&repack.image, &target);
    }
    host::cue::keep(&repack.image, &target);
    Ok(target.display().to_string())
}

/// Checks the files the code was recompiled from, before anything starts. A folder that
/// holds a repacked game passes: it's put together at start (`assemble_repack`).
pub(crate) fn check_files(game: &Game, folder: &str) -> Result<(), String> {
    check_folder(game, folder).or_else(|problem| if repack_in(game, std::path::Path::new(folder)).is_some() { Ok(()) } else { Err(problem) })
}

fn check_folder(game: &Game, folder: &str) -> Result<(), String> {
    folder_fit(game, folder).map(|_| ())
}

/// Whether `folder`, which isn't the game, belongs to the game `above` it: one below a game
/// folder does, but of a repacked game only one with the installed game or the CD's image in
/// it. Any other folder there, such as one of videos, was picked by mistake.
pub(crate) fn is_inside_game(game: &Game, folder: &std::path::Path, above: &std::path::Path) -> bool {
    check_folder(game, &above.to_string_lossy()).is_ok() || repack_in(game, above).is_some_and(|repack| repack.install.starts_with(folder) || repack.image.starts_with(folder))
}

/// Whether a folder or disc image passes its check with a release nobody tried
/// (`Fit::Untested`), for the launcher's warning. A repacked game is its installed game.
pub(crate) fn untested_in(game: &Game, place: &str) -> bool {
    let path = std::path::Path::new(place);
    if let Some(repack) = repack_in(game, path) {
        return folder_fit(game, &repack.install.display().to_string()) == Ok(true);
    }
    match host::disc::is_image(path) {
        true => image_fit(game, path) == Ok(true),
        false => folder_fit(game, place) == Ok(true),
    }
}

/// `check_folder`, telling whether the folder holds a release nobody tried.
fn folder_fit(game: &Game, folder: &str) -> Result<bool, String> {
    let mut missing = Vec::new();
    let mut different = Vec::new();
    let mut untested = false;
    for module in program_in(game, folder) {
        match find_file(folder, module.file) {
            None => missing.push(module.file),
            Some(path) => match file_fit(module, &path) {
                Fit::Supported => {}
                Fit::Untested => untested = true,
                Fit::Different(_) => different.push(without_tag(module.file)),
            },
        }
    }
    let missing: Vec<&str> = missing.into_iter().map(without_tag).collect();
    if missing.is_empty() && different.is_empty() {
        return Ok(untested);
    }
    let absolute = std::fs::canonicalize(folder).map_or(folder.to_string(), |path| path.display().to_string());
    let mut text = format!("{} can't start, because of the files in this folder:\n{absolute}\n", game.title);
    if !missing.is_empty() {
        text.push_str(&format!("\nMissing: {}\n", missing.join(", ")));
    }
    if !different.is_empty() {
        text.push_str(&format!("\nFrom a different version: {}\n", different.join(", ")));
    }
    text.push_str(&format!(
        "\n{} needs {}.\n\nPut this program in the game's folder, or put the game's files in a folder named {} beside it, or start it with the folder as its argument.",
        game.title,
        game.needs,
        own_folder_name()
    ));
    Err(text)
}

/// Checks a disc image as `check_files` checks a folder, with a reason short
/// enough for the launcher.
pub(crate) fn check_image(game: &Game, image: &std::path::Path) -> Result<(), String> {
    image_fit(game, image).map(|_| ())
}

/// `check_image`, telling whether the image holds a release nobody tried. A
/// supported program on the image counts before an untested one.
fn image_fit(game: &Game, image: &std::path::Path) -> Result<bool, String> {
    let mut disc = host::disc::Disc::open(image).map_err(|_| "Not a disc image this can read".to_string())?;
    let files = disc.files();
    // The count tells a disc of something else from an image that couldn't
    // be read: that one has no files at all.
    let mut problem = format!("Not this game's disc ({} files)", files.len());
    let mut untested_found = false;
    'programs: for program in programs(game) {
        let mut untested = false;
        for module in program {
            let name = without_tag(module.file);
            let places: Vec<String> = std::iter::once(name.to_string()).chain(install_folders().iter().map(|folder| format!("{folder}/{name}"))).collect();
            let Some(entry) = places.iter().find_map(|place| files.iter().find(|entry| entry.path.eq_ignore_ascii_case(place))) else {
                continue 'programs;
            };
            let data = disc.read(entry).map_err(|_| "The disc image is damaged".to_string())?;
            match checked_file(module, &format!("{} : {}", image.display(), entry.path), &data) {
                Fit::Supported => {}
                Fit::Untested => untested = true,
                Fit::Different(_) => {
                    problem = "This disc is a different version".to_string();
                    continue 'programs;
                }
            }
        }
        if !untested {
            return Ok(false);
        }
        untested_found = true;
    }
    if untested_found {
        return Ok(true);
    }
    Err(problem)
}

/// Where a disc image is unpacked, and whether that's done already:
/// `<program>-game` beside the program, which is also where a start without any
/// path looks first, or the same with the version's name when that folder holds
/// something else.
pub(crate) fn unpack_target(game: &Game, image: &std::path::Path) -> (std::path::PathBuf, bool) {
    let base = host::launcher::files_folder().unwrap_or_default();
    target_for(&base, &programs_on_image(game, image))
}

fn target_for(base: &std::path::Path, wanted: &[&[Module]]) -> (std::path::PathBuf, bool) {
    target_with(base, wanted, &|_| true)
}

/// `target_for`, where a folder counts as done only if `also` says so too.
fn target_with(base: &std::path::Path, wanted: &[&[Module]], also: &dyn Fn(&std::path::Path) -> bool) -> (std::path::PathBuf, bool) {
    let own = own_folder_name();
    let plain = base.join(&own);
    let Some(first) = wanted.first() else { return (plain, false) };
    // The version's name without its spaces and dots.
    let version: String = first[0].name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let named = base.join(format!("{own}-{version}"));
    // A copy made earlier stays in use, with its saves, even if the first name
    // has become free since; also one an earlier build made in `game`.
    let earlier = [base.join(PLAIN_FOLDER), base.join(format!("{PLAIN_FOLDER}-{version}"))];
    if let Some(copy) = [&plain, &named, &earlier[0], &earlier[1]].into_iter().find(|folder| holds(folder, wanted) && also(folder)) {
        return (copy.clone(), true);
    }
    (if plain.exists() { named } else { plain }, false)
}

/// Where a copy of a read-only game folder goes under `base`, and whether it's
/// there already: the port's own folder, or a `game` that `holds` the game.
fn game_copy(base: &std::path::Path, holds: impl Fn(&std::path::Path) -> bool) -> (std::path::PathBuf, bool) {
    let own = base.join(own_folder_name());
    match [own.clone(), base.join(PLAIN_FOLDER)].into_iter().find(|folder| holds(folder)) {
        Some(copy) => (copy, true),
        None => (own, false),
    }
}

/// The folder an image was unpacked to earlier, if it was.
pub(crate) fn unpacked_copy(game: &Game, image: &std::path::Path) -> Option<std::path::PathBuf> {
    let (folder, done) = unpack_target(game, image);
    done.then_some(folder)
}

/// Unpacks a disc image where `unpack_target` says, unless that's done, and
/// returns the folder. `progress` gets the bytes written so far and the total.
pub(crate) fn unpack_image(game: &Game, image: &std::path::Path, progress: &mut dyn FnMut(u64, u64)) -> Result<String, String> {
    check_image(game, image)?;
    let (target, done) = unpack_target(game, image);
    if !done {
        if target.exists() {
            return Err(format!("{} is in the way: it holds other files. Move or delete it.", target.display()));
        }
        println!("unpacking {} into {}", image.display(), target.display());
        host::disc::unpack(image, &target, progress)?;
        choose_cd_music(image, &target);
    }
    // The image's music is played from the image, so the folder keeps where it is.
    host::cue::keep(image, &target);
    Ok(target.display().to_string())
}

/// The drive behind a read-only folder that is a mounted CD or DVD, read like a disc image.
pub(crate) fn disc_drive(folder: &std::path::Path) -> Option<std::path::PathBuf> {
    (folder.is_dir() && !host::disc::is_writable(folder)).then(|| host::disc::drive_of(folder)).flatten()
}

/// A game folder that can't be written to, such as a mounted CD or DVD, is copied into
/// `<program>-game` beside the program, since the game writes its saves and settings
/// beside its files. Gives the folder to use: the copy, or `folder` itself when it's
/// writable or doesn't hold the game.
pub(crate) fn copy_read_only(game: &Game, folder: &str, progress: &mut dyn FnMut(u64, u64)) -> Result<String, String> {
    let path = std::path::Path::new(folder);
    if !path.is_dir() || check_files(game, folder).is_err() || host::disc::is_writable(path) {
        return Ok(folder.to_string());
    }
    let base = host::launcher::files_folder().unwrap_or_default();
    let (target, done) = game_copy(&base, |copy| check_files(game, &copy.display().to_string()).is_ok());
    let copy = target.display().to_string();
    if done {
        return Ok(copy);
    }
    if target.exists() {
        return Err(format!("{folder} can't be written to, and {copy} is in the way of a copy: it holds other files. Move or delete it."));
    }
    host::disc::copy_folder(path, &target, progress)?;
    Ok(copy)
}

/// The folder the game runs in for what the player chose: that folder, or a
/// disc image's unpacked copy. A folder that holds only an image stands for it.
pub(crate) fn playable_folder(game: &Game, chosen: &str, progress: &mut dyn FnMut(u64, u64)) -> Result<String, String> {
    let mut place = std::path::PathBuf::from(chosen);
    // A mounted CD or DVD whose game is somewhere on it stands for its drive.
    if check_files(game, chosen).is_err() {
        if let Some(drive) = disc_drive(&place).filter(|drive| check_image(game, drive).is_ok()) {
            place = drive;
        }
    }
    if place.is_dir() && check_files(game, chosen).is_err() {
        place = host::disc::image_in(&place).unwrap_or(place);
    }
    if let Some(repack) = repack_in(game, &place) {
        return assemble_repack(game, &repack, progress);
    }
    if !host::disc::is_image(&place) {
        return copy_read_only(game, chosen, progress);
    }
    unpack_image(game, &place, progress).map_err(|problem| {
        format!("{} can't use this disc image:\n{}\n\n{problem}\n\n{} needs {}.", game.title, place.display(), game.title, game.needs)
    })
}

/// After a disc image is unpacked: CD music from the image, rather than
/// MIDI, as the game's setting (see `cue::prefer_cd_music`). Only on a fresh
/// unpack, so a choice the player makes later stays.
pub(crate) fn choose_cd_music(image: &std::path::Path, target: &std::path::Path) {
    if let Some(config) = find_file(&target.display().to_string(), "INIT.CFG") {
        host::cue::prefer_cd_music(image, &config);
        write_config(&config, &controller_lines());
    }
}

/// Which of the port's own layouts `INIT.CFG` gets.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Layout {
    Controller,
    /// The controller's in place of what the player set in Adjust Controls.
    ControllerOverOwn,
    Keyboard,
}

/// The layout a start puts into `INIT.CFG`, or `None` to leave it. With a controller or a
/// joystick it's always the port's: the *Controls* list, in the launcher and in the game, says
/// what each stick and button does, and that only holds on this layout (user, 2026-12-31: the
/// launcher's controls did nothing after a change in Adjust Controls). Only a player who chose
/// "no joystick" in Controls Setup keeps their keys. Without a controller, the disc's own layout
/// changes, and any that needs a joystick to fly (user, 2026-12-31: the keyboard did nothing).
fn layout_for(text: &str, controller: bool) -> Option<Layout> {
    let disc = is_disc_binding(text);
    if !controller {
        return (disc || needs_joystick(text)).then_some(Layout::Keyboard);
    }
    if disc || is_port_keyboard(text) {
        return Some(Layout::Controller);
    }
    (!is_port_controller(text) && !joystick_is_off(text)).then_some(Layout::ControllerOverOwn)
}

fn joystick_is_off(text: &str) -> bool {
    has_line(text, "JOYSTICKTYP=NO")
}

/// The player's own keyboard controls, beside `INIT.CFG`, while the controller's layout is in it.
const OWN_CONTROLS: &str = "INIT.OWN";

/// The lines `OWN_CONTROLS` is kept for.
const CONTROL_LINES: [&str; 13] =
    ["STEERING", "JOYSTICKTYP", "JOY1X", "JOY1Y", "JOY2X", "JOY2Y", "SLIDE", "FORBACK", "ROTATE", "HEIGHT", "SHOOT", "CHANGEWEAPON", "ROCKET"];

/// The rest of the game's functions, as the disc has them.
const OTHER_FUNCTIONS: [(&str, &str); 18] = [
    ("SELECTENEMY2", "TAB"), ("SMARTBOMB", "SPACE"), ("FREEZEBOMB", "t"), ("RADARZOOM", "r"), ("INTERNEXTERN", "0"), ("VIRTUALCOCKPIT", "9"),
    ("HUD", "3"), ("VIEWFRONT", "8"), ("VIEWBACK", "2"), ("VIEWLEFT", "4"), ("VIEWRIGHT", "6"), ("VIEWUP", "7"), ("VIEWDOWN", "1"),
    ("EXTERNCAMERA", "5"), ("SETEXTERNCAMERA", ","), ("ZOOMPLUS", "+"), ("ZOOMMINUS", "-"), ("ZOOMRESET", "*"),
];

fn value_of<'a>(text: &'a str, wanted: &str) -> Option<&'a str> {
    text.lines().filter_map(|line| line.split_once('=')).find(|(name, _)| name.trim().eq_ignore_ascii_case(wanted)).map(|(_, value)| value.trim())
}

/// The controller's layout for a file with controls of the player's own. The other functions
/// keep their keys, unless one is on a joystick button: the game takes no key at all when one
/// is there twice, so then they all go back to the disc's.
fn controller_lines_over(text: &str) -> Vec<(&'static str, String)> {
    let mut lines: Vec<(&str, String)> = controller_lines().into_iter().filter(|(name, _)| *name != "BRIEFING").collect();
    lines.extend(disc_buttons().into_iter().filter(|(name, _)| *name != "SELECTENEMY2"));
    let on_a_button = |name: &str| value_of(text, name).is_some_and(|value| ["JY1BT", "JY2BT"].iter().any(|button| value.contains(button)));
    if OTHER_FUNCTIONS.iter().any(|(name, _)| on_a_button(name)) || on_a_button("FIXKAMERA") {
        lines.extend(OTHER_FUNCTIONS.map(|(name, key)| (name, format!("KEY@{key}"))));
        lines.push(("FIXKAMERA", "KEY@RSHIFT".to_string()));
    }
    lines
}

/// Whether the helicopter flies without a joystick's axes, so that the controls are of use to a
/// player who has none connected.
fn flies_without_joystick(text: &str) -> bool {
    ["SLIDE", "FORBACK", "ROTATE", "HEIGHT"].iter().all(|name| value_of(text, name).is_some_and(|value| !value.to_ascii_uppercase().starts_with("JOY@")))
}

/// Whether the helicopter can't be flown with nothing connected. The game's own control types
/// bring their keys, whatever the file has, as long as its joystick is off.
fn needs_joystick(text: &str) -> bool {
    !flies_without_joystick(text) && !(joystick_is_off(text) && !has_line(text, "STEERING=INDIVIDUAL"))
}

/// The controls in `OWN_CONTROLS`, if there are any.
fn own_lines(own: &std::path::Path) -> Option<Vec<(&'static str, String)>> {
    let data = std::fs::read(own).ok()?;
    let text = String::from_utf8_lossy(&data);
    let names = CONTROL_LINES.into_iter().chain(["SELECTENEMY1", "FIXKAMERA"]).chain(OTHER_FUNCTIONS.map(|(name, _)| name));
    Some(names.filter_map(|name| Some((name, value_of(&text, name)?.to_string()))).collect())
}

/// Whether a controller is there that the game doesn't listen to, as the player chose "no
/// joystick" in it. Told once, when a button is pressed (`button_pressed`).
static JOYSTICK_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn button_pressed(cpu: &mut crate::cpu::Cpu) {
    if JOYSTICK_OFF.swap(false, std::sync::atomic::Ordering::Relaxed) && !crate::runlog::automated() {
        host::show_note(cpu, "The game's joystick is off: Options, Controls Setup");
    }
}

/// Whether this start flies by the keyboard because there was no controller, for the note
/// when one is connected later (`controller_connected`).
static KEYBOARD_LAYOUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A controller connected while the game runs flies only after a restart when the port chose
/// the keyboard: the game reads `INIT.CFG` once, at its start. Told once.
pub(crate) fn controller_connected(cpu: &mut crate::cpu::Cpu) {
    if KEYBOARD_LAYOUT.swap(false, std::sync::atomic::Ordering::Relaxed) {
        host::show_note(cpu, "Restart to fly with the controller or joystick");
    }
}

/// Puts the controls into the port's layout at each start (`layout_for`): the controller's when
/// one or a joystick is connected, else the player's own keys or the original's.
fn settle_controls(folder: &str, controller: bool) {
    let Some(config) = find_file(folder, "INIT.CFG") else { return };
    let Ok(data) = std::fs::read(&config) else { return };
    let text = String::from_utf8_lossy(&data);
    let german = text.lines().any(|line| line.trim().eq_ignore_ascii_case("LANGUAGE=GERMAN"));
    host::gamepad::GERMAN.store(german, std::sync::atomic::Ordering::Relaxed);
    let own = config.with_file_name(OWN_CONTROLS);
    if is_disc_binding(&text) && !is_port_keyboard(&text) {
        // A reset in the game: the player's own aren't wanted any more.
        let _ = std::fs::remove_file(&own);
    }
    match layout_for(&text, controller) {
        Some(Layout::Controller) if is_port_keyboard(&text) => write_config(&config, &[controller_lines(), disc_buttons()].concat()),
        Some(Layout::Controller) => write_config(&config, &controller_lines()),
        // Not without the copy, or the player's keys would be lost.
        Some(Layout::ControllerOverOwn) if !flies_without_joystick(&text) || std::fs::write(&own, &data).is_ok() => {
            write_config(&config, &controller_lines_over(&text));
        }
        Some(Layout::ControllerOverOwn) => println!("the game's own controls stay: {} can't be written", own.display()),
        Some(Layout::Keyboard) => match own_lines(&own) {
            Some(lines) => {
                println!("no controller: the player's own keys are back, from {}", own.display());
                write_config(&config, &lines);
            }
            None => write_config(&config, &keyboard_lines()),
        },
        None => {}
    }
    let settled = std::fs::read(&config).map(|data| String::from_utf8_lossy(&data).into_owned()).unwrap_or_default();
    // What a joystick's buttons press, which is what the game has for each function.
    host::joystick::read_game_bindings(&settled, german);
    KEYBOARD_LAYOUT.store(!controller && layout_for(&settled, true).is_some(), std::sync::atomic::Ordering::Relaxed);
    CONTROLLER_LAYOUT.store(is_port_controller(&settled), std::sync::atomic::Ordering::Relaxed);
    JOYSTICK_OFF.store(controller && joystick_is_off(&settled), std::sync::atomic::Ordering::Relaxed);
}

/// Whether this start flies by the controller's layout, for the note when the player changes the
/// controls in the game (`config_closed`). Taken when it's told: once a session.
static CONTROLLER_LAYOUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the game wrote to `INIT.CFG` since it last closed it.
static CONFIG_WRITTEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn is_config(path: &std::path::Path) -> bool {
    path.file_name().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("INIT.CFG"))
}

/// The game wrote to a file; only `INIT.CFG` counts (`config_closed`).
pub(crate) fn config_written(path: &std::path::Path) {
    if is_config(path) {
        CONFIG_WRITTEN.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Whether the player was told this session that the controls were reset.
static TOLD_OF_RESET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The game closed a file. When it's `INIT.CFG` with the disc's bindings
/// again, the player reset the controls in Adjust Controls, which the game
/// applies at once and writes when the player leaves that screen (user's
/// test, 2026-11-29); the controller's come back only at the next start
/// (`settle_controls`), so the player is told (user, 2026-11-29: "just
/// the fallback with the message"). Once a session. Any other change of the controls there
/// lasts as long, which a note says.
pub(crate) fn config_closed(cpu: &mut crate::cpu::Cpu, path: &std::path::Path) {
    if !is_config(path) || !CONFIG_WRITTEN.swap(false, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Ok(data) = std::fs::read(path) else { return };
    let text = String::from_utf8_lossy(&data);
    // The game uses a new key at once, so the controller's buttons press that one from now on.
    host::joystick::read_game_bindings(&text, host::gamepad::GERMAN.load(std::sync::atomic::Ordering::Relaxed));
    if layout_for(&text, true) == Some(Layout::ControllerOverOwn) && CONTROLLER_LAYOUT.swap(false, std::sync::atomic::Ordering::Relaxed) {
        host::show_note(cpu, "The port's Controls list counts again after a restart");
    }
    if !is_disc_binding(&text) || is_port_keyboard(&text) || TOLD_OF_RESET.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    TOLD_OF_RESET.store(true, std::sync::atomic::Ordering::Relaxed);
    println!("the controls were reset: the controller's layout comes back at the next start");
    tell_of_reset(cpu);
}

/// The message itself; the script's `message:reset` shows it too.
pub(crate) fn tell_of_reset(cpu: &mut crate::cpu::Cpu) {
    let (title, text) = reset_message(host::gamepad::GERMAN.load(std::sync::atomic::Ordering::Relaxed));
    host::ask(cpu, title, text, "OK", "");
}

fn reset_message(german: bool) -> (&'static str, &'static str) {
    if german {
        ("Controller", "Die Steuerung ist zurückgesetzt. Die Standardbelegung des Controllers gilt wieder nach einem Neustart des Spiels.")
    } else {
        ("Controller", "The controls are reset. The default controller layout will work again after restarting the game.")
    }
}

/// The disc's bindings, which the game's reset brings back too: forward and
/// back on a and z, or a and y on the German disc, where a German keyboard
/// has y (user, 2026-12-12: no message after a reset in the German game).
fn is_disc_binding(text: &str) -> bool {
    let has = |wanted: &str| has_line(text, wanted);
    (has("FORBACK=KEY@<NO_KEY>@a@z") || has("FORBACK=KEY@<NO_KEY>@a@y")) && has("HEIGHT=JOY@<NO_KEY>@Y_AXES_1_N")
}

#[cfg(test)]
#[test]
fn only_the_discs_bindings_are_replaced() {
    assert!(is_disc_binding("STEERING=NORMAL\r\nFORBACK=KEY@<NO_KEY>@a@z\r\nHEIGHT=JOY@<NO_KEY>@Y_AXES_1_N\r\n"));
    assert!(is_disc_binding("LANGUAGE=GERMAN\r\nSTEERING=NORMAL\r\nFORBACK=KEY@<NO_KEY>@a@y\r\nHEIGHT=JOY@<NO_KEY>@Y_AXES_1_N\r\n"), "the German disc's");
    assert!(!is_disc_binding("FORBACK=JOY@<NO_KEY>@Y_AXES_1_N\r\nHEIGHT=JOY@<NO_KEY>@Y_AXES_2_N\r\n"));
    assert!(!is_disc_binding("FORBACK=KEY@<NO_KEY>@w@s\r\nHEIGHT=JOY@<NO_KEY>@Y_AXES_1_N\r\n"));
}

/// The controls of the English disc's `INIT.CFG`.
#[cfg(test)]
const DISC_CONTROLS: &str = "BRIEFING=2\r\nSTEERING=NORMAL\r\nJOYSTICKTYP=NO\r\nPEDALS=OFF\r\nSLIDE=JOY@ALT@X_AXES_1\r\nFORBACK=KEY@<NO_KEY>@a@z\r\n\
ROTATE=JOY@<NO_KEY>@X_AXES_1\r\nHEIGHT=JOY@<NO_KEY>@Y_AXES_1_N\r\nSHOOT=KEY@JY1BTA\r\nCHANGEWEAPON=KEY@JY2BTB\r\nROCKET=KEY@JY2BTA\r\n\
SELECTENEMY1=KEY@JY1BTB\r\nSELECTENEMY2=KEY@TAB\r\nJOY1X=240@505@966\r\nJOY1Y=175@670@1020\r\nJOY2X=651@671@1021\r\nJOY2Y=0@653@1306\r\n";

/// A player without a controller gets the original's keys, or their own, and the controller's
/// layout is back when one is connected, whatever was set in the game.
#[cfg(test)]
#[test]
fn the_controls_follow_the_controller() {
    let _turn = host::joystick::tests::take_turn();
    let folder = std::env::temp_dir().join(format!("loader-test-controls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let config = folder.join("INIT.CFG");
    let start = |text: Option<&str>, controller: bool| {
        if let Some(text) = text {
            std::fs::write(&config, text).unwrap();
        }
        settle_controls(&folder.display().to_string(), controller);
        std::fs::read_to_string(&config).unwrap()
    };
    let with = start(Some(DISC_CONTROLS), true);
    assert!(is_port_controller(&with), "{with}");
    assert_eq!(start(None, true), with, "nothing left to do");

    // Without one: the original's keys, nothing else changed.
    let without = start(None, false);
    assert!(is_port_keyboard(&without) && has_line(&without, "STEERING=NORMAL") && has_line(&without, "JOYSTICKTYP=NO"), "{without}");
    assert_eq!(without.lines().count(), DISC_CONTROLS.lines().count());
    assert_eq!(start(None, false), without);
    assert!(is_port_keyboard(&start(Some(DISC_CONTROLS), false)), "a disc never started before");

    // The game saves its keys over the bindings; the controller still gets all of its own back.
    let saved = without
        .replace("SHOOT=KEY@JY1BTA", "SHOOT=KEY@STRG")
        .replace("CHANGEWEAPON=KEY@JY2BTB", "CHANGEWEAPON=KEY@BS")
        .replace("ROCKET=KEY@JY2BTA", "ROCKET=KEY@RETURN")
        .replace("SELECTENEMY1=KEY@JY1BTB", "SELECTENEMY1=KEY@TAB")
        .replace("SELECTENEMY2=KEY@TAB", "SELECTENEMY2=KEY@q")
        .replace("FORBACK=JOY@<NO_KEY>@Y_AXES_1_N", "FORBACK=KEY@<NO_KEY>@UP@DOWN");
    assert_eq!(start(Some(&saved), false), saved);
    assert_eq!(start(Some(&saved), true), with);

    // "No joystick" chosen in the game: the keys stay though a controller is there.
    let keys_chosen = with.replace("STEERING=INDIVIDUAL", "STEERING=NORMAL").replace("JOYSTICKTYP=4BUTTON", "JOYSTICKTYP=NO");
    assert_eq!(start(Some(&keys_chosen), true), keys_chosen);
    assert_eq!(start(Some(&keys_chosen), false), keys_chosen);

    // Changed in Adjust Controls, as the user had it (2026-12-31): the port's list counts again.
    let mixed = with.replace("SLIDE=JOY@<NO_KEY>@X_AXES_2", "SLIDE=JOY@<NO_KEY>@X_AXES_1").replace("ROTATE=JOY@<NO_KEY>@X_AXES_1", "ROTATE=KEY@<NO_KEY>@LEFT@RIGHT");
    let swapped = with.replace("SHOOT=KEY@JY1BTA", "SHOOT=KEY@JY1BTB").replace("SELECTENEMY1=KEY@JY1BTB", "SELECTENEMY1=KEY@JY1BTA");
    let preset = with.replace("STEERING=INDIVIDUAL", "STEERING=ARCADE");
    for chosen in [&mixed, &swapped, &preset] {
        assert!(is_port_keyboard(&start(Some(chosen), false)), "nothing to fly it with: {chosen}");
        assert_eq!(start(Some(chosen), true), with);
        assert!(is_port_keyboard(&start(None, false)), "of no use without a joystick, so not kept");
    }

    // The game's reset puts the second target key on Q, and the file keeps it (the user's, XA-T7).
    let after_reset = with.replace("SELECTENEMY2=KEY@TAB", "SELECTENEMY2=KEY@q");
    assert_eq!(start(Some(&after_reset), true), after_reset);
    assert!(is_port_keyboard(&start(None, false)));

    // Keys of their own are kept for a start without a controller, more than once.
    let keys = with
        .replace("SLIDE=JOY@<NO_KEY>@X_AXES_2", "SLIDE=KEY@<NO_KEY>@q@e")
        .replace("FORBACK=JOY@<NO_KEY>@Y_AXES_1_N", "FORBACK=KEY@<NO_KEY>@w@s")
        .replace("ROTATE=JOY@<NO_KEY>@X_AXES_1", "ROTATE=KEY@<NO_KEY>@a@d")
        .replace("HEIGHT=JOY@<NO_KEY>@Y_AXES_2_N", "HEIGHT=KEY@<NO_KEY>@UP@DOWN")
        .replace("SHOOT=KEY@JY1BTA", "SHOOT=KEY@SPACE");
    assert_eq!(start(Some(&keys), true), with);
    assert_eq!(start(None, false), keys);
    assert_eq!(start(None, true), with);
    assert_eq!(start(None, false), keys);
    // Until the player resets the controls in the game.
    start(Some(DISC_CONTROLS), true);
    assert!(is_port_keyboard(&start(None, false)));
    let _ = std::fs::remove_dir_all(&folder);
}

/// The game takes no key at all when one is there twice.
#[cfg(test)]
#[test]
fn the_controllers_layout_leaves_no_button_twice() {
    let named = |lines: &[(&str, String)], wanted: &str| lines.iter().find(|(name, _)| *name == wanted).map(|(_, value)| value.clone());
    // Other functions keep their keys, and the briefing's setting isn't touched.
    let own = "BRIEFING=2\r\nSHOOT=KEY@SPACE\r\nSMARTBOMB=KEY@b\r\nHUD=KEY@h\r\n";
    let lines = controller_lines_over(own);
    assert_eq!((named(&lines, "SHOOT"), named(&lines, "SMARTBOMB"), named(&lines, "BRIEFING")), (Some("KEY@JY1BTA".into()), None, None));
    // The smart bomb on the first button: that button fires again, so the bomb needs its key.
    let lines = controller_lines_over("SHOOT=KEY@SPACE\r\nSMARTBOMB=KEY@JY1BTA\r\nHUD=KEY@h\r\n");
    assert_eq!((named(&lines, "SMARTBOMB"), named(&lines, "HUD")), (Some("KEY@SPACE".into()), Some("KEY@3".into())));
    let mut keys: Vec<&String> = lines.iter().filter(|(_, value)| value.starts_with("KEY@")).map(|(_, value)| value).collect();
    let all = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), all, "{lines:?}");
}

fn has_line(text: &str, wanted: &str) -> bool {
    text.lines().any(|line| line.trim().eq_ignore_ascii_case(wanted))
}

fn has_lines(text: &str, wanted: &[(&str, String)]) -> bool {
    wanted.iter().all(|(name, value)| has_line(text, &format!("{name}={value}")))
}

/// Whether the controls are the port's for a controller, down to the buttons, which the port
/// leaves as the disc has them. A new calibration doesn't matter, nor do the other settings, nor
/// the second key for a target, which the game's own reset puts on another key than the disc.
fn is_port_controller(text: &str) -> bool {
    const NOT_CONTROLS: [&str; 6] = ["JOY1X", "JOY1Y", "JOY2X", "JOY2Y", "BRIEFING", "SELECTENEMY2"];
    let controls: Vec<(&str, String)> = controller_lines().into_iter().chain(disc_buttons()).filter(|(name, _)| !NOT_CONTROLS.contains(name)).collect();
    has_lines(text, &controls)
}

/// Whether the controls are the ones the port wrote for a start without a controller. A
/// player who chooses the same in Controls Setup hasn't `KEYBOARD_MARK`, so theirs stay.
fn is_port_keyboard(text: &str) -> bool {
    has_lines(text, &keyboard_lines())
}

/// The calibration of the second stick's y in the port's keyboard layout, which tells it from
/// the same choice made by the player. The game keeps the line and has no use for it without
/// a joystick; it is one count off the port's own (`gamepad::port_calibration`).
const KEYBOARD_MARK: &str = "100@500@901";

/// The original's own layout for a player without a joystick: arrows to fly and turn, with Alt
/// to slide, A and Z for the height, Ctrl to fire. The game sets the keys itself for this
/// control type, whatever the bindings in the file say.
fn keyboard_lines() -> Vec<(&'static str, String)> {
    vec![("JOYSTICKTYP", "NO".to_string()), ("STEERING", "NORMAL".to_string()), ("JOY2Y", KEYBOARD_MARK.to_string())]
}

/// The disc's bindings of the joystick's four buttons. The game writes its keys over them when
/// it saves the keyboard's layout, so they come back with the controller's.
fn disc_buttons() -> Vec<(&'static str, String)> {
    [("SHOOT", "JY1BTA"), ("CHANGEWEAPON", "JY2BTB"), ("ROCKET", "JY2BTA"), ("SELECTENEMY1", "JY1BTB"), ("SELECTENEMY2", "TAB")].map(|(name, key)| (name, format!("KEY@{key}"))).to_vec()
}

/// The controller as the game's joystick (see
/// `gamepad::game_port_read`): a 4-button joystick, calibrated to the
/// runtime's counts, so no calibration is needed. The disc's own controls
/// already put turning and height on the joystick.
fn controller_lines() -> Vec<(&'static str, String)> {
    let calibrated = host::gamepad::port_calibration();
    vec![
        ("JOYSTICKTYP", "4BUTTON".to_string()),
        // The game's presets (`NORMAL`, `PILOT`, `ARCADE`) bring their own
        // bindings, so the lines below only count with its own choice.
        ("STEERING", "INDIVIDUAL".to_string()),
        ("JOY1X", calibrated.clone()),
        ("JOY1Y", calibrated.clone()),
        ("JOY2X", calibrated.clone()),
        ("JOY2Y", calibrated),
        // The left stick flies: forward and back, and turning. The
        // triggers are the throttle, for height, and the right stick slides.
        ("FORBACK", "JOY@<NO_KEY>@Y_AXES_1_N".to_string()),
        ("ROTATE", "JOY@<NO_KEY>@X_AXES_1".to_string()),
        ("HEIGHT", "JOY@<NO_KEY>@Y_AXES_2_N".to_string()),
        ("SLIDE", "JOY@<NO_KEY>@X_AXES_2".to_string()),
        // Not the controller: the briefings as text and voice (Options'
        // "Briefing", 0 text, 1 both, 2 voice). The disc says 2, which leaves
        // every spoken line without its text box; an installed copy set up
        // on DOS (and the original in the user's recording) has 1.
        ("BRIEFING", "1".to_string()),
    ]
}

/// Changes the named lines of `INIT.CFG` and nothing else; the file keeps its DOS line endings.
fn write_config(config: &std::path::Path, wanted: &[(&'static str, String)]) {
    let Ok(data) = std::fs::read(config) else { return };
    let text = String::from_utf8_lossy(&data);
    let changed: String = text
        .split_inclusive('\n')
        .map(|line| {
            let name = line.split('=').next().unwrap_or_default().trim();
            match wanted.iter().find(|(wanted, _)| name.eq_ignore_ascii_case(wanted)) {
                Some((name, value)) => format!("{name}={value}{}", if line.ends_with("\r\n") { "\r\n" } else if line.ends_with('\n') { "\n" } else { "" }),
                None => line.to_string(),
            }
        })
        .collect();
    if changed != text && std::fs::write(config, changed).is_ok() {
        println!("controls written to {}: joystick type {}", config.display(), wanted.iter().find(|(name, _)| *name == "JOYSTICKTYP").map_or("unchanged", |(_, value)| value));
    }
}

fn find_file(folder: &str, name: &str) -> Option<std::path::PathBuf> {
    // A name may hold folders, such as `Z/WINZ.EXE` on a copy of a disc. Each
    // part is matched without regard to case. On an unpacked disc, the file
    // may be in one of the folders the installer would have copied.
    let name = without_tag(name);
    let find = |name: &str| {
        let mut path = std::path::PathBuf::from(folder);
        for part in name.split('/') {
            path = std::fs::read_dir(&path).ok()?.flatten().find(|entry| entry.file_name().to_string_lossy().eq_ignore_ascii_case(part)).map(|entry| entry.path())?;
        }
        Some(path)
    };
    find(name).or_else(|| install_folders().iter().find_map(|install| find(&format!("{install}/{name}"))))
}

fn load_images(modules: &[Module], folder: &str) -> Vec<(String, pe::Image)> {
    modules
        .iter()
        .map(|module| {
            let path = find_file(folder, module.file).unwrap_or_else(|| panic!("{} is missing from {folder}", module.file));
            let file = std::fs::read(path).expect("a game file can't be read");
            let mut image = pe::Image::parse_any(&file).expect("a game file isn't a 32-bit Windows or DOS/4GW program");
            image.rebase(module.base);
            // Other modules import it by its name alone, whatever folder it's in.
            let file = without_tag(module.file);
            (file.rsplit('/').next().unwrap_or(file).to_lowercase(), image)
        })
        .collect()
}

fn resolve(image: &pe::Image, others: &[(String, pe::Image)], cpu: &mut Cpu, known: &mut HashMap<String, u32>) {
    for import in &image.imports {
        let label = match &import.name {
            Some(name) => format!("{}!{name}", import.dll),
            None => format!("{}!#{}", import.dll, import.ordinal),
        };
        let export = others.iter().find(|(file, _)| *file == import.dll).and_then(|(_, other)| {
            other.exports.iter().find(|e| match &import.name {
                Some(name) => e.name.as_deref() == Some(name),
                None => e.ordinal == import.ordinal,
            })
        });
        let address = match export {
            Some(export) => export.address,
            None => *known.entry(label.clone()).or_insert_with(|| {
                let key = import.name.clone().unwrap_or_else(|| format!("#{}", import.ordinal));
                let function = host::find(&import.dll, &key);
                cpu.imports.push(Host { name: label.clone(), function });
                IMPORT_BASE + cpu.imports.len() as u32 - 1
            }),
        };
        cpu.w32(import.slot, address);
    }
}

fn start(game: &'static Game, folder: String, switches: Vec<bool>, mods: Vec<bool>, command: &'static str) {
    let table: Vec<(u32, GuestFn)> = game.tables.iter().flat_map(|table| table.iter().copied()).collect();
    let images = load_images(program_in(game, &folder), &folder);
    host::cue::find(std::path::Path::new(&folder));
    let mut cpu = Cpu {
        eax: 0, ecx: 0, edx: 0, ebx: 0, esp: STACK_TOP - 0x100, ebp: 0, esi: 0, edi: 0, returned_to: 0,
        segments: [host::dos::FLAT; 6], bases: [0; 6],
        cf: false, zf: false, sf: false, of: false, df: false, parity: 1,
        fs_base: THREAD_BLOCK,
        st: [0.0; 8], top: 0, c0: false, c1: false, c2: false, c3: false, fpu_control: 0x27f,
        memory: crate::sys::reserve_memory(),
        functions: table.iter().copied().collect(),
        imports: Vec::new(),
        host: Box::new(host::State::new(&folder)),
        trace: std::env::var_os("RECOMP_TRACE").is_some(),
        trace_filter: std::env::var("RECOMP_TRACE").ok().filter(|value| value != "1"),
        watched: HashMap::new(),
        watch_counts: HashMap::new(),
        profiling: false,
        hits: HashMap::new(),
        error_function: None,
    };
    // Where guest memory and the runtime's state lie, for a crash report's addresses.
    println!(
        "memory: guest {:p} to {:p}, the game thread's host heap at {:p}",
        cpu.memory,
        cpu.memory.wrapping_add(1 << 32),
        &*cpu.host as *const host::State
    );
    let errors = cpu.host.script.steps.front().and_then(|step| step.strip_prefix("errors:").map(str::to_string));
    if let Some(address) = errors {
        cpu.host.script.steps.pop_front();
        cpu.error_function = u32::from_str_radix(&address, 16).ok();
        cpu.profiling = true;
    }
    // A script can name a DLL with a `watch:` first step, to log its exports.
    let watched = cpu.host.script.steps.front().and_then(|step| step.strip_prefix("watch:").map(str::to_string));
    if let Some(watched) = watched {
        cpu.host.script.steps.pop_front();
        for (name, image) in &images {
            if *name == watched.to_lowercase() {
                for export in &image.exports {
                    cpu.watched.insert(export.address, export.name.clone().unwrap_or_default());
                }
            }
        }
    }
    for (_, image) in &images {
        unsafe { std::ptr::copy_nonoverlapping(image.memory.as_ptr(), cpu.memory.add(image.base as usize), image.memory.len()) };
    }
    let mut known = HashMap::new();
    for (_, image) in &images {
        resolve(image, &images, &mut cpu, &mut known);
    }
    for ((_, address, _), on) in game.switches.iter().zip(switches) {
        // A switch at 0 went on the command line instead.
        if on && *address != 0 {
            cpu.w32(*address, 1);
        }
    }
    cpu.w32(THREAD_BLOCK, 0xffff_ffff); // No exception handlers yet.
    cpu.w32(THREAD_BLOCK + 4, STACK_TOP);
    cpu.w32(THREAD_BLOCK + 8, STACK_TOP - STACK_SIZE);
    cpu.w32(THREAD_BLOCK + 0x18, THREAD_BLOCK);

    println!("{} modules loaded, {} functions, {} imports for the runtime", images.len(), table.len(), cpu.imports.len());
    if let Ok(path) = std::env::var("RECOMP_IMPORTS") {
        let missing: Vec<&str> = cpu.imports.iter().filter(|host| host.function.is_none()).map(|host| host.name.as_str()).collect();
        let _ = std::fs::write(path, missing.join("\n"));
    }
    cpu.host.title = game.title;
    cpu.host.command = command;
    cpu.host.icon = game.icon;
    cpu.host.music = game.music;
    cpu.host.cd = game.cd;
    cpu.host.registry = host::registry::Registry::load(&cpu.host.folder, game.registry);
    cpu.host.mods_off = game.mods.iter().zip(mods).filter(|(_, on)| !on).map(|((file, ..), _)| *file).collect();
    let entry = images[0].1.entry;
    if images[0].1.is_dos() {
        // DOS's start: the PSP, the environment and the selectors, with the
        // program as `Z.BAT` and friends named it.
        let program = format!("C:\\{}", images[0].0.to_uppercase());
        // The words after the program's name, as a batch file such as
        // `LOWMEM.BAT` passed them (`forbidhires`).
        let line = std::env::var("RECOMP_COMMAND").unwrap_or_else(|_| command.to_string());
        let from_command = line.split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
        let arguments = std::env::var("RECOMP_DOS_ARGUMENTS").ok().filter(|text| !text.is_empty()).unwrap_or(from_command);
        if !arguments.is_empty() {
            println!("{program} {arguments}");
        }
        // The program really started, which the renderer chose (XA.EXE or XA_3DFX.EXE).
        crate::runlog::line(&format!("started: {program} {arguments}"));
        host::dos::start(&mut cpu, images[0].1.stack, &program, &arguments);
    }
    for (name, image) in images {
        cpu.host.modules.push(host::LoadedModule {
            name,
            base: image.base,
            entry: image.entry,
            exports: image.exports,
            started: !image.is_dll, // The program's entry point runs last, below.
        });
    }
    for name in STARTED_FIRST {
        if let Some(index) = cpu.host.modules.iter().position(|module| module.name == *name) {
            cpu.start_module(index);
        }
    }
    cpu.push(0); // Returning from here ends the game.
    cpu.call(entry);
    // A program that ends normally exits through DOS or Windows. Returning
    // means a `ret` went somewhere unexpected and the frames unwound.
    println!("the game's entry point returned, to {:#x}, with esp {:#x} and eax {:#x}", cpu.returned_to, cpu.esp, cpu.eax);
}

/// What the player chose, on the command line or in the launcher.
pub struct Settings {
    pub folder: String,
    /// The height asked for 3D (480 to 2880), or `host::aspect::DISPLAY_HEIGHT`
    /// (0) for the display's own; what is drawn is the nearest the aspect
    /// offers (`host::aspect::fit_height`), and its width follows from it.
    pub height: usize,
    /// The picture's shape, an index into `host::aspect::NAMES`: Auto, the display's own
    /// size, unless chosen (`host::aspect::DEFAULT`). The launcher's one *3D resolution* row
    /// sets it with the height (`host::aspect::choices`).
    pub aspect: usize,
    pub fullscreen: bool,
    /// The launcher's *Scaling* is *Actual size* (`recomp_host::scaling`), off by default.
    pub actual_size: bool,
    /// Whether each picture waits for the display's refresh, so none is torn. Off by default.
    pub vsync: bool,
    /// Whether Glide is drawn by the processor, only as `--drawing=processor` asks: the
    /// graphics card draws it otherwise, where it has OpenGL 3.3.
    pub processor: bool,
    /// Anisotropic filtering on the graphics card: 1 (off), 2, 4, 8 or 16.
    pub anisotropy: u32,
    /// Anti-aliasing of Glide on the graphics card, samples per pixel: 1 (off, the default), 2, 4
    /// or 8 (`recomp_msaa`). The launcher's *Anti-aliasing* row, `--msaa=N`, or the hotkey's last
    /// choice.
    pub msaa: i32,
    /// What plays the game's MIDI music (`host::fm_music`): the soundfont unless chosen.
    pub midi_music: host::fm_music::MidiMusic,
    /// Whether settings, `recomp.log` and unpacked discs go to the XDG folders (Linux).
    pub xdg: bool,
    /// Whether later starts go straight into the game, past the launcher.
    pub skip_launcher: bool,
    /// One for each of the game's switches.
    pub switches: Vec<bool>,
    /// An index into the game's renderers.
    pub renderer: usize,
    /// An index into the game's languages.
    pub language: usize,
    /// One for each of the game's optional mods: whether it's on.
    pub mods: Vec<bool>,
}

/// The renderer or language named by a label or a switch, ignoring case.
pub fn find_choice(choices: &[(&str, &str)], name: &str) -> Option<usize> {
    choices.iter().position(|(switch, label)| label.eq_ignore_ascii_case(name) || switch.eq_ignore_ascii_case(name))
}

/// The game's command line, with the chosen renderer's and language's switches in place of
/// any others from those lists, and the switches the game reads itself that are on. A
/// renderer that is a program of its own is the command's first word, its program.
fn command_with_choices(game: &Game, settings: &Settings) -> String {
    let lists = [(game.renderers, settings.renderer), (game.languages, settings.language)];
    let listed = |word: &str| lists.iter().any(|(list, _)| list.iter().any(|(switch, _)| switch.eq_ignore_ascii_case(word)));
    let mut words: Vec<&str> = game.command.split_whitespace().filter(|word| !listed(word)).collect();
    for (number, (list, index)) in lists.into_iter().enumerate() {
        if let Some((chosen, _)) = list.get(index) {
            if number == 0 && renderer_program(game, index).is_some() {
                words.insert(0, chosen);
            } else {
                words.push(chosen);
            }
        }
    }
    for ((name, address, _), on) in game.switches.iter().zip(&settings.switches) {
        if *on && *address == 0 {
            words.push(name);
        }
    }
    words.join(" ")
}

pub const DEFAULT_ANISOTROPY: u32 = 16;

/// The nearest offered anisotropy at or below `wanted`: 1 (off), 2, 4, 8 or 16.
pub fn anisotropy_step(wanted: u32) -> u32 {
    [16, 8, 4, 2].into_iter().find(|&step| wanted >= step).unwrap_or(1)
}

/// Reads `[folder] [--height=480 to 2880, the nearest the aspect offers] [--scale=N, the same as 480·N] [--aspect=4:3|16:10|16:9|21:9|auto, auto the display's own size, 4:3 when only a size is given] [--fullscreen] [--scaling=fit|1:1] [--vsync=on|off] [--drawing=processor|card] [--renderer=NAME] [--language=NAME]
/// [--midi-music=soundfont|opl3|adlib] [--mod-off=NAME] [--mod-on=NAME] [--add-patch=FILE] [--controller=on|off, whether one counts as connected] [--play] [game switches]`.
pub(crate) fn settings_from_arguments(game: &Game, arguments: &[String]) -> Settings {
    let has = |wanted: &str| arguments.iter().any(|argument| argument.eq_ignore_ascii_case(wanted));
    // `--scale=N` and `RECOMP_SCALE` (the tool's `zoneCheck.scale`) are the
    // earlier versions' way, 480·N high.
    let height = arguments.iter().find_map(|argument| argument.strip_prefix("--height=")?.parse::<usize>().ok());
    let scale = arguments.iter().find_map(|argument| argument.strip_prefix("--scale=")?.parse::<usize>().ok());
    let scale = scale.or_else(|| std::env::var("RECOMP_SCALE").ok()?.parse().ok());
    let height = height.or(scale.map(|scale| 480 * scale)).map_or(host::aspect::DISPLAY_HEIGHT, |height| height.clamp(host::aspect::LOWEST, host::aspect::HIGHEST));
    // Auto is the display's own size, so a size given alone means 4:3, as it
    // did before there were shapes (the zones' `zoneCheck.scale`).
    let unshaped = if height == host::aspect::DISPLAY_HEIGHT { host::aspect::DEFAULT } else { 0 };
    Settings {
        folder: arguments.iter().find(|argument| !argument.starts_with("--")).cloned().unwrap_or_else(|| default_folder(game)),
        height,
        aspect: arguments.iter().find_map(|argument| host::aspect::index_of(argument.strip_prefix("--aspect=")?)).unwrap_or(unshaped),
        fullscreen: has("--fullscreen"),
        actual_size: arguments.iter().any(|argument| argument.strip_prefix("--scaling=").is_some_and(recomp_host::scaling::named)),
        // Off unless asked for or saved: the launcher's VSync row and the F9 hotkey turn it on
        // (user, 2026-12-11; it was on by default before).
        vsync: has("--vsync=on"),
        processor: has("--drawing=processor"),
        anisotropy: arguments.iter().find_map(|argument| argument.strip_prefix("--anisotropy=")?.parse().ok()).map_or(DEFAULT_ANISOTROPY, anisotropy_step),
        msaa: recomp_msaa::from_arguments(arguments).unwrap_or(1),
        midi_music: host::fm_music::from_arguments(arguments).unwrap_or_default(),
        xdg: host::launcher::xdg_on(),
        skip_launcher: false,
        switches: game.switches.iter().map(|(name, _, _)| has(name)).collect(),
        renderer: arguments.iter().find_map(|argument| find_choice(game.renderers, argument.strip_prefix("--renderer=")?)).unwrap_or(0),
        language: arguments.iter().find_map(|argument| find_choice(game.languages, argument.strip_prefix("--language=")?)).unwrap_or(0),
        mods: game.mods.iter().map(|(file, _, on, _)| {
            let named = |prefix: &str| arguments.iter().any(|argument| argument.strip_prefix(prefix).is_some_and(|name| name.eq_ignore_ascii_case(file)));
            if named("--mod-off=") { false } else if named("--mod-on=") { true } else { *on }
        }).collect(),
    }
}

/// Runs the game on a thread with a host stack deep enough for its calls.
pub fn run(game: &'static Game) {
    host::launcher::choose_folders(game, &std::env::args().skip(1).collect::<Vec<String>>());
    crate::runlog::start(game.title, game.version, game.normal_exits, || host::launcher::settings_folder(game));
    report_crashes(game.title);
    let _ = INSTALL_FOLDERS.set(game.install);
    let _ = CD_TRACKS.set(game.cd_tracks);
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut settings = settings_from_arguments(game, &arguments);
    // A test's own command line (`./port recomp NAME STEPS "" "XA.EXE forbidhires"`) picks
    // the renderer that its first word names.
    let test_command = std::env::var("RECOMP_COMMAND").ok();
    if let Some(index) = test_command.as_deref().and_then(|command| find_choice(game.renderers, command.split_whitespace().next()?)) {
        settings.renderer = index;
    }
    choose_renderer(game, settings.renderer);
    host::launcher::snapshot(game, &settings);
    // The port's keys as the player set them, with or without the launcher.
    host::launcher::load_hotkeys(game);
    if host::launcher::wanted(&arguments) {
        // The launcher guesses no folder: it shows the one saved last time, or none to choose.
        if !arguments.iter().any(|argument| !argument.starts_with("--")) {
            settings.folder = String::new();
        }
        // A player starts in fullscreen unless they chose a window before
        // (the saved setting wins) or asked for one with `--window`.
        settings.fullscreen = !arguments.iter().any(|argument| argument == "--window");
        if host::launcher::skipped(game, &arguments, &mut settings) {
            // Straight into the game with the saved settings.
        } else {
            match host::launcher::show(game, settings) {
                host::launcher::Outcome::Start(chosen) => settings = chosen,
                host::launcher::Outcome::Quit => std::process::exit(0),
                host::launcher::Outcome::Unavailable(unchanged) => settings = unchanged,
            }
        }
    }
    // The graphics code reads these when the game opens its window.
    std::env::set_var("RECOMP_HEIGHT", settings.height.to_string());
    // Only Glide is drawn wider (`host::aspect`): the software renderer stays 4:3.
    let software = game.renderers.get(settings.renderer).is_some_and(|(_, label)| label.eq_ignore_ascii_case("Software"));
    let aspect = if software { 0 } else { settings.aspect };
    std::env::set_var("RECOMP_ASPECT", host::aspect::NAMES[aspect.min(host::aspect::NAMES.len() - 1)]);
    if settings.fullscreen {
        std::env::set_var("RECOMP_FULLSCREEN", "1");
    }
    if settings.actual_size {
        std::env::set_var(recomp_host::scaling::VARIABLE, recomp_host::scaling::name(true));
    }
    // Only ever set: the player's own RECOMP_NO_VSYNC wins, as it does for tests.
    if !settings.vsync {
        std::env::set_var("RECOMP_NO_VSYNC", "1");
    }
    if std::env::var_os("RECOMP_ANISOTROPY").is_none() {
        std::env::set_var("RECOMP_ANISOTROPY", settings.anisotropy.to_string());
    }
    host::fm_music::choose(settings.midi_music);
    // The player's own RECOMP_MSAA wins, as it does for tests.
    if std::env::var_os("RECOMP_MSAA").is_none() {
        std::env::set_var("RECOMP_MSAA", settings.msaa.to_string());
    }
    // The player's own RECOMP_GLIDE wins, as it does for tests.
    if settings.processor && std::env::var_os("RECOMP_GLIDE").is_none() {
        std::env::set_var("RECOMP_GLIDE", "cpu");
    }
    // The launcher has unpacked a chosen image already; one given on the command line is unpacked here.
    let folder = playable_folder(game, &settings.folder, &mut |_, _| {}).unwrap_or_else(|text| {
        host::video::show_error(game.title, &text);
        std::process::exit(1);
    });
    // `--add-patch=FILE`: Extreme Assault's German 3dfx patch (`xa_r110.zip`), as the
    // launcher adds it. A relative FILE may also be in the game folder, as in tests.
    if let Some(file) = arguments.iter().find_map(|argument| argument.strip_prefix("--add-patch=")) {
        let path = std::path::Path::new(file);
        let path = if path.exists() { path.to_path_buf() } else { std::path::Path::new(&folder).join(file) };
        let added = host::rtpatch::patch_program(&path).ok_or_else(|| format!("{file} isn't the German 3dfx patch (xa_r110.zip)"))
            .and_then(|patch| host::rtpatch::apply_to(&folder, &patch));
        match added {
            Ok(written) => println!("3dfx patch added: {written} files written"),
            Err(problem) => {
                host::video::show_error(game.title, &problem);
                std::process::exit(1);
            }
        }
    }
    // A renderer the folder lacks gives way to one it has: the German disc has only software.
    settings.renderer = usable_renderer(game, &folder, settings.renderer);
    choose_renderer(game, settings.renderer);
    let command: &'static str = Box::leak(command_with_choices(game, &settings).into_boxed_str());
    log_settings(game, &settings, &folder, command);
    settle_controls(&folder, host::gamepad::connected(&arguments));
    let Settings { switches, mods, .. } = settings;
    if let Err(text) = check_files(game, &folder) {
        host::video::show_error(game.title, &text);
        std::process::exit(1);
    }
    // The installer makes SAVEGAME, and a disc doesn't hold one. Without it the
    // game can't write its saves. A read-only folder, as in tests, keeps none.
    let has_saves = std::fs::read_dir(&folder).is_ok_and(|mut entries| entries.any(|entry| entry.is_ok_and(|entry| entry.file_name().eq_ignore_ascii_case("SAVEGAME"))));
    if !game.install.is_empty() && !has_saves {
        let _ = std::fs::create_dir(std::path::Path::new(&folder).join("SAVEGAME"));
    }
    // Named, so that a crash report tells the game's thread from a library's.
    let thread = std::thread::Builder::new().name("game".to_string()).stack_size(HOST_STACK).spawn(move || start(game, folder, switches, mods, command));
    if thread.expect("couldn't start the game's thread").join().is_err() {
        crate::runlog::line("the game exited with code 1 after the error above");
        std::process::exit(1);
    }
    crate::runlog::line("the game exited with code 0");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_only_reuses_its_own_version() {
        let base = std::env::temp_dir().join("loader-test-image-version");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let module = |name: &'static str, contents: &str| {
            let sha256 = Sha256::digest(contents.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
            [Module { file: "XA.EXE", base: 0, sha256: Box::leak(sha256.into_boxed_str()), code: "", pointers: "", program: true, name }]
        };
        let (english, german) = (module("English CD 1.1.0", "english"), module("German CD 1.0.1", "german"));
        let own = own_folder_name();
        let (plain, named) = (base.join(&own), base.join(format!("{own}-german-cd-1-0-1")));

        assert_eq!(target_for(&base, &[&german]), (plain.clone(), false));
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::write(plain.join("XA.EXE"), "english").unwrap();
        assert_eq!(target_for(&base, &[&english]), (plain.clone(), true));
        assert_eq!(target_for(&base, &[&german]), (named.clone(), false));
        std::fs::create_dir_all(&named).unwrap();
        std::fs::write(named.join("XA.EXE"), "german").unwrap();
        assert_eq!(target_for(&base, &[&german]), (named.clone(), true));
        std::fs::remove_dir_all(&plain).unwrap();
        assert_eq!(target_for(&base, &[&german]), (named, true));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn copies_an_earlier_build_made_stay_in_use() {
        let base = std::env::temp_dir().join(format!("loader-test-earlier-copies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let sha256 = Sha256::digest(b"german").iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let german = [Module { file: "XA.EXE", base: 0, sha256: Box::leak(sha256.into_boxed_str()), code: "", pointers: "", program: true, name: "German CD 1.0.1" }];
        let own = base.join(own_folder_name());
        // Another port's `game` doesn't push this disc to a second name.
        std::fs::create_dir_all(base.join("game")).unwrap();
        assert_eq!(target_for(&base, &[&german]), (own.clone(), false));
        for earlier in ["game-german-cd-1-0-1", "game"] {
            let folder = base.join(earlier);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("XA.EXE"), "german").unwrap();
            assert_eq!(target_for(&base, &[&german]), (folder, true));
        }
        assert_eq!(game_copy(&base, |_| false), (own, false));
        assert_eq!(game_copy(&base, |folder| folder == base.join("game")), (base.join("game"), true));
        let _ = std::fs::remove_dir_all(&base);
    }
}
