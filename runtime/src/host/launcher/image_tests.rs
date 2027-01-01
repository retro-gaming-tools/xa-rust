//! The launcher from a picked file to the folder that runs (user, 2026-11-22: a
//! German image started the English game's Glide, and its path wasn't saved).
//! The discs are made here and hold no game data.

use super::*;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const ENGLISH: &[(&str, &str)] = &[("XA_3DFX.EXE", "english glide"), ("XA.EXE", "english software")];
const GERMAN: &[(&str, &str)] = &[("XA.EXE", "german software")];
const GERMAN_GLIDE: &str = "german glide";
const PATCHED: &[(&str, &str)] = &[("XA_3DFX.EXE", "patched glide"), ("XA.EXE", "patched software")];
const GLIDE: usize = 0;
const SOFTWARE: usize = 1;

/// A small ISO 9660 image holding these files in its top folder.
fn iso(files: &[(&str, &str)]) -> Vec<u8> {
    const SECTOR: usize = 2048;
    fn record(name: &[u8], sector: usize, size: usize, flags: u8) -> Vec<u8> {
        let mut record = vec![0u8; (33 + name.len() + 1) & !1];
        record[0] = record.len() as u8;
        record[2..6].copy_from_slice(&(sector as u32).to_le_bytes());
        record[10..14].copy_from_slice(&(size as u32).to_le_bytes());
        record[25] = flags;
        record[32] = name.len() as u8;
        record[33..33 + name.len()].copy_from_slice(name);
        record
    }
    let mut image = vec![0u8; (19 + files.len()) * SECTOR];
    image[16 * SECTOR + 1..16 * SECTOR + 6].copy_from_slice(b"CD001");
    let top = record(&[0], 18, SECTOR, 2);
    image[16 * SECTOR + 156..16 * SECTOR + 156 + top.len()].copy_from_slice(&top);
    let mut at = 18 * SECTOR;
    for (number, (file, contents)) in files.iter().enumerate() {
        let entry = record(format!("{file};1").as_bytes(), 19 + number, contents.len(), 0);
        image[at..at + entry.len()].copy_from_slice(&entry);
        at += entry.len();
        let data = (19 + number) * SECTOR;
        image[data..data + contents.len()].copy_from_slice(contents.as_bytes());
    }
    image
}

/// The parts of an Ogg Vorbis file that give its length: the sample rate in the first page
/// and the number of frames in the last.
fn ogg(frames: i64) -> Vec<u8> {
    let mut bytes = b"OggS\0\x02".to_vec();
    bytes.extend([0u8; 20]);
    bytes.extend(b"\x01vorbis");
    bytes.extend(0u32.to_le_bytes());
    bytes.push(2);
    bytes.extend(44100u32.to_le_bytes());
    bytes.extend([0u8; 400]);
    bytes.extend(b"OggS\0\x04");
    bytes.extend(frames.to_le_bytes());
    bytes.extend([0u8; 30]);
    bytes
}

struct Player {
    game: Game,
    root: PathBuf,
    beside: PathBuf,
}

impl Player {
    fn new(test: &str) -> Player {
        let root = std::env::temp_dir().join(format!("launcher-test-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let beside = root.join("program");
        std::fs::create_dir_all(&beside).unwrap();
        recomp_host::settings::set_program_folder_for_tests(Some(beside.clone()));
        let module = |file: &'static str, contents: &str, name: &'static str| {
            let sha256: String = Sha256::digest(contents.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
            loader::Module { file, base: 0, sha256: Box::leak(sha256.into_boxed_str()), code: "", pointers: "", program: true, name }
        };
        let modules = vec![
            module("XA_3DFX.EXE@1.1", ENGLISH[0].1, "English CD 1.1.0"),
            module("XA.EXE@1.1", ENGLISH[1].1, "English CD 1.1.0"),
            module("XA.EXE@de", GERMAN[0].1, "German CD 1.0.1"),
            module("XA_3DFX.EXE@de", GERMAN_GLIDE, "German 3dfx patch 1.1.0"),
            module("XA_3DFX.EXE", PATCHED[0].1, "version 1.23 (patched)"),
            module("XA.EXE", PATCHED[1].1, "version 1.22 (patched)"),
        ];
        let game = Game {
            title: "Test",
            version: "0",
            needs: "a test disc",
            command: "XA_3DFX.EXE",
            switches: &[],
            renderers: &[("XA_3DFX.EXE", "Glide"), ("XA.EXE", "Software")],
            languages: &[],
            mods: &[],
            modules: Box::leak(modules.into_boxed_slice()),
            tables: &[],
            icon: &[],
            music: &[],
            registry: &[],
            cd: "",
            install: &[],
            cd_tracks: &[],
            normal_exits: &[],
        };
        Player { game, root, beside }
    }

    /// A folder with a `.cue` and the ISO 9660 `.bin` it names; returns the `.cue`.
    fn disc(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let folder = self.root.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{name}.bin")), iso(files)).unwrap();
        let cue = folder.join(format!("{name}.cue"));
        std::fs::write(&cue, format!("FILE \"{name}.bin\" BINARY\n  TRACK 01 MODE1/2048\n    INDEX 01 00:00:00\n")).unwrap();
        cue
    }

    /// A repacked game as made for DOSBox: the installed game in `HDD/BLUEBYTE/EXTREME` and the
    /// CD in `CD`, a `.cue` with an ISO and one Ogg file for the audio track. Returns the
    /// folder that holds both.
    fn package(&self, name: &str, installed: &[(&str, &str)], on_the_disc: &[(&str, &str)]) -> PathBuf {
        let top = self.root.join(name);
        self.folder(&top.join("HDD/BLUEBYTE/EXTREME"), installed);
        std::fs::create_dir_all(top.join("HDD/BLUEBYTE/EXTREME/SAVEGAME")).unwrap();
        let cd = top.join("CD");
        std::fs::create_dir_all(&cd).unwrap();
        std::fs::write(cd.join("track01.iso"), iso(on_the_disc)).unwrap();
        // 14191 sectors of 588 frames, as the real disc's second track is.
        std::fs::write(cd.join("track02.ogg"), ogg(8_344_308)).unwrap();
        let sheet = "FILE \"track01.iso\" BINARY\n  TRACK 01 MODE1/2048\n    INDEX 01 00:00:00\nFILE \"track02.ogg\" MP3\n  TRACK 02 AUDIO\n    PREGAP 00:02:00\n    INDEX 01 00:00:00\n";
        std::fs::write(cd.join("track01.cue"), sheet).unwrap();
        top
    }

    /// The folder beside the program that this port unpacks into, with `ending`.
    fn own_folder(&self, ending: &str) -> PathBuf {
        self.beside.join(format!("{}{ending}", loader::own_folder_name()))
    }

    fn folder(&self, path: &Path, files: &[(&str, &str)]) {
        std::fs::create_dir_all(path).unwrap();
        for (file, contents) in files {
            std::fs::write(path.join(file), contents).unwrap();
        }
    }

    fn settings(&self, folder: &Path) -> Settings {
        Settings {
            folder: folder.display().to_string(),
            height: crate::host::aspect::DISPLAY_HEIGHT,
            aspect: crate::host::aspect::DEFAULT,
            fullscreen: false,
            actual_size: false,
            vsync: true,
            processor: false,
            anisotropy: crate::loader::DEFAULT_ANISOTROPY,
            msaa: 1,
            midi_music: Default::default(),
            xdg: false,
            skip_launcher: false,
            switches: Vec::new(),
            renderer: GLIDE,
            language: 0,
            mods: Vec::new(),
        }
    }

    fn pick(&self, settings: &mut Settings, path: &Path) -> (String, bool) {
        choose_game(&self.game, settings, &path.display().to_string())
    }

    /// Start, as the launcher does it and then the loader; returns the folder that runs.
    fn start(&self, settings: &Settings) -> PathBuf {
        prepare_start(&self.game, settings, &mut |_, _| {}).unwrap();
        save(&self.game, settings);
        PathBuf::from(loader::playable_folder(&self.game, &settings.folder, &mut |_, _| {}).unwrap())
    }

    fn next_launch(&self) -> Settings {
        let mut settings = self.settings(Path::new(""));
        load(&self.game, &mut settings, false);
        settings.renderer = loader::usable_renderer(&self.game, &settings.folder, settings.renderer);
        settings
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn contents(folder: &Path, file: &str) -> String {
    std::fs::read_to_string(folder.join(file)).unwrap()
}

#[test]
fn german_image_over_an_english_game_runs_german_software() {
    let player = Player::new("reported");
    let english = player.beside.join("game");
    player.folder(&english, ENGLISH);
    let german = player.disc("german", GERMAN);
    let mut settings = player.settings(&english);

    let status = player.pick(&mut settings, &german);
    assert_eq!(status, ("Found: German CD 1.0.1, disc image".to_string(), true));
    assert_eq!(settings.renderer, SOFTWARE);
    let runs = player.start(&settings);
    assert_eq!(runs, player.own_folder(""));
    assert_eq!(contents(&runs, "XA.EXE"), GERMAN[0].1);
    assert_eq!(contents(&english, "XA.EXE"), ENGLISH[1].1);
}

#[test]
fn an_image_offers_only_the_renderers_on_it() {
    let player = Player::new("renderers");
    let german = player.disc("german", GERMAN).display().to_string();
    let english = player.disc("english", ENGLISH).display().to_string();
    assert!(!loader::renderer_available(&player.game, &german, GLIDE));
    assert!(loader::renderer_available(&player.game, &german, SOFTWARE));
    assert!(loader::renderer_available(&player.game, &english, GLIDE));
    assert!(loader::renderer_available(&player.game, &english, SOFTWARE));
}

#[test]
fn the_image_path_is_saved_and_used_next_launch() {
    let player = Player::new("saved");
    let german = player.disc("german", GERMAN);
    let mut settings = player.settings(Path::new(""));
    player.pick(&mut settings, &german);
    let runs = player.start(&settings);

    let again = player.next_launch();
    assert_eq!(Path::new(&again.folder), std::fs::canonicalize(&german).unwrap());
    assert_eq!(again.renderer, SOFTWARE);
    assert_eq!(player.start(&again), runs);
}

#[test]
fn switching_images_keeps_each_copy_and_its_saves() {
    let player = Player::new("switching");
    let (english, german) = (player.disc("english", ENGLISH), player.disc("german", GERMAN));
    let mut settings = player.settings(Path::new(""));
    player.pick(&mut settings, &german);
    let german_copy = player.start(&settings);
    std::fs::write(german_copy.join("SAVE"), "progress").unwrap();

    player.pick(&mut settings, &english);
    let english_copy = player.start(&settings);
    assert_ne!(english_copy, german_copy);
    assert_eq!(contents(&english_copy, "XA.EXE"), ENGLISH[1].1);

    player.pick(&mut settings, &german);
    assert_eq!(player.start(&settings), german_copy);
    assert_eq!(contents(&german_copy, "SAVE"), "progress");
}

#[test]
fn a_patched_copy_gives_its_image_glide() {
    let player = Player::new("patched");
    let german = player.disc("german", GERMAN);
    let mut settings = player.settings(Path::new(""));
    player.pick(&mut settings, &german);
    let copy = player.start(&settings);
    std::fs::write(copy.join("XA_3DFX.EXE"), GERMAN_GLIDE).unwrap();

    assert!(loader::renderer_available(&player.game, &settings.folder, GLIDE));
    assert!(!patch_wanted(&player.game, &settings.folder));
    assert_eq!(player.start(&settings), copy);
}

#[test]
fn every_way_of_picking_replaces_the_saved_folder() {
    let player = Player::new("picking");
    let old = player.beside.join("game");
    player.folder(&old, ENGLISH);
    let cue = player.disc("german", GERMAN);
    let installed = player.root.join("installed");
    player.folder(&installed, GERMAN);
    let cases = [
        (cue.clone(), cue.clone()),                                    // the sheet
        (cue.with_extension("bin"), cue.with_extension("bin")),        // the image
        (cue.parent().unwrap().to_path_buf(), cue.clone()),            // a folder holding only an image
        (installed.join("XA.EXE"), installed.clone()),                 // a file of the game
        (installed.clone(), installed.clone()),                        // the game's folder
    ];
    for (picked, chosen) in cases {
        let mut settings = player.settings(&old);
        assert!(player.pick(&mut settings, &picked).1, "{}", picked.display());
        assert_eq!(Path::new(&settings.folder), chosen);
        assert_eq!(contents(&player.start(&settings), "XA.EXE"), GERMAN[0].1, "{}", picked.display());
        assert_eq!(Path::new(&player.next_launch().folder), std::fs::canonicalize(&chosen).unwrap());
    }
}

#[test]
fn a_folder_in_the_way_is_left_alone() {
    let player = Player::new("in-the-way");
    player.folder(&player.own_folder(""), ENGLISH);
    let blocked = player.own_folder("-german-cd-1-0-1");
    player.folder(&blocked, &[("NOTES.TXT", "the player's")]);
    let mut settings = player.settings(Path::new(""));
    player.pick(&mut settings, &player.disc("german", GERMAN));

    assert!(prepare_start(&player.game, &settings, &mut |_, _| {}).unwrap_err().contains("in the way"));
    assert_eq!(contents(&blocked, "NOTES.TXT"), "the player's");
}

#[test]
fn an_image_of_something_else_is_refused() {
    let player = Player::new("other-disc");
    let mut settings = player.settings(Path::new(""));
    assert!(!player.pick(&mut settings, &player.disc("other", &[("OTHER.EXE", "other")])).1);
    assert!(prepare_start(&player.game, &settings, &mut |_, _| {}).is_err());
    assert!(!player.own_folder("").exists());
}

#[test]
fn another_ports_game_folder_is_left_alone() {
    let player = Player::new("other-port");
    let theirs = player.beside.join("game");
    player.folder(&theirs, &[("OTHER.EXE", "other")]);
    let mut settings = player.settings(Path::new(""));
    player.pick(&mut settings, &player.disc("english", ENGLISH));

    assert_eq!(player.start(&settings), player.own_folder(""));
    assert_eq!(contents(&theirs, "OTHER.EXE"), "other");
}

#[test]
fn an_old_settings_file_counts_only_for_this_games_folder() {
    let player = Player::new("old-settings");
    let ours = player.root.join("installed");
    player.folder(&ours, GERMAN);
    let theirs = player.root.join("other-port");
    player.folder(&theirs, &[("OTHER.EXE", "other")]);
    // `settings.ini`, which every port's launcher wrote before each had its own name.
    let write_old = |folder: &Path| {
        let text = format!("{SETTINGS_HEADER}folder={}\nscale=5\n", folder.display());
        std::fs::write(player.beside.join(OLD_SETTINGS_FILE), text).unwrap();
    };

    write_old(&theirs);
    let ignored = player.next_launch();
    assert_eq!((ignored.folder.as_str(), ignored.height), ("", crate::host::aspect::DISPLAY_HEIGHT));
    write_old(&ours);
    let taken = player.next_launch();
    // An old file's `scale=5` is 2400 high; with no `aspect=` it is Auto, which draws at
    // the display's own size (user, 2026-12-14), 1440 high with no display known.
    assert_eq!((Path::new(&taken.folder), taken.height), (ours.as_path(), 2400));
    assert_eq!(crate::host::aspect::fit_height(taken.aspect, None, taken.height), 1440);
    assert_eq!(crate::host::aspect::size_for(taken.aspect, Some((1920, 1080)), taken.height), (1920, 1080));
}

#[test]
fn a_saved_cpu_drawing_no_longer_counts() {
    let player = Player::new("drawing");
    let installed = player.root.join("installed");
    player.folder(&installed, ENGLISH);
    // As 0.61-beta and earlier saved the launcher's row "3D drawn by".
    let text = format!("{SETTINGS_HEADER}folder={}\nscale=5\ndrawing=processor\n", installed.display());
    std::fs::write(player.beside.join(settings_file()), text).unwrap();
    let settings = player.next_launch();
    assert_eq!((settings.height, settings.processor), (2400, false));
    save(&player.game, &settings);
    let saved = std::fs::read_to_string(player.beside.join(settings_file())).unwrap();
    assert!(!saved.contains("drawing="), "{saved}");
}

#[test]
fn the_aspect_ratio_is_kept_for_next_launch() {
    let player = Player::new("aspect");
    let installed = player.root.join("installed");
    player.folder(&installed, ENGLISH);
    // A settings file from before shapes: the default, Auto (the display's own size).
    let text = format!("{SETTINGS_HEADER}folder={}\nscale=3\n", installed.display());
    std::fs::write(player.beside.join(settings_file()), text).unwrap();
    let mut settings = player.next_launch();
    assert_eq!((settings.aspect, settings.height), (crate::host::aspect::DEFAULT, 1440));
    assert_eq!(crate::host::aspect::NAMES[settings.aspect], "Auto");
    settings.aspect = crate::host::aspect::index_of("21:9").unwrap();
    settings.height = 1080;
    save(&player.game, &settings);
    let saved = std::fs::read_to_string(player.beside.join(settings_file())).unwrap();
    assert!(saved.contains("aspect=21:9\n") && saved.contains("height=1080\n") && !saved.contains("scale="), "{saved}");
    let again = player.next_launch();
    assert_eq!((again.aspect, again.height), (settings.aspect, 1080));
}

/// A first start has no height of its own: it takes the display's (user,
/// 2026-12-13: the Steam Deck got 1440p), and keeps doing so until the
/// player picks one, also after the launcher saved.
#[test]
fn a_fresh_start_keeps_the_displays_height() {
    let player = Player::new("fresh-height");
    let installed = player.root.join("installed");
    player.folder(&installed, ENGLISH);
    let text = format!("{SETTINGS_HEADER}folder={}\n", installed.display());
    std::fs::write(player.beside.join(settings_file()), text).unwrap();
    let settings = player.next_launch();
    assert_eq!(settings.height, crate::host::aspect::DISPLAY_HEIGHT);
    save(&player.game, &settings);
    let saved = std::fs::read_to_string(player.beside.join(settings_file())).unwrap();
    assert!(saved.contains("height=0\n"), "{saved}");
    let again = player.next_launch();
    assert_eq!(again.height, crate::host::aspect::DISPLAY_HEIGHT);
    assert_eq!(crate::host::aspect::size_for(again.aspect, Some((1280, 800)), again.height), (1280, 800));
}

/// A row changed and then left with Quit stays changed next time (user, 2026-12-12).
#[test]
fn quitting_the_launcher_keeps_the_settings() {
    let player = Player::new("quit");
    let installed = player.root.join("installed");
    player.folder(&installed, ENGLISH);
    let text = format!("{SETTINGS_HEADER}folder={}\nheight=1080\nfullscreen=0\n", installed.display());
    std::fs::write(player.beside.join(settings_file()), text).unwrap();
    let mut settings = player.next_launch();
    assert_eq!((settings.height, settings.fullscreen), (1080, false));
    settings.height = 1440;
    settings.fullscreen = true;
    settings.actual_size = true;
    assert!(matches!(close(&player.game, settings, false), Outcome::Quit));
    let again = player.next_launch();
    assert_eq!((again.height, again.fullscreen, again.actual_size), (1440, true, true));
    // Start keeps them as before.
    let mut settings = again;
    settings.height = 720;
    assert!(matches!(close(&player.game, settings, true), Outcome::Start(_)));
    assert_eq!(player.next_launch().height, 720);
}

/// An FM card, once chosen, is chosen at the next start too; a settings file from before the
/// row, or with a name nobody knows, means the soundfont.
#[test]
fn the_midi_music_choice_is_kept_for_next_launch() {
    use crate::host::fm_music::MidiMusic;
    let player = Player::new("midi-music");
    let installed = player.root.join("installed");
    player.folder(&installed, ENGLISH);
    let text = format!("{SETTINGS_HEADER}folder={}\n", installed.display());
    std::fs::write(player.beside.join(settings_file()), &text).unwrap();
    let mut settings = player.next_launch();
    assert_eq!(settings.midi_music, MidiMusic::Soundfont);
    for music in [MidiMusic::Opl3, MidiMusic::AdLib] {
        settings.midi_music = music;
        save(&player.game, &settings);
        assert_eq!(player.next_launch().midi_music, music);
    }
    std::fs::write(player.beside.join(settings_file()), format!("{text}midi_music=organ\n")).unwrap();
    assert_eq!(player.next_launch().midi_music, MidiMusic::Soundfont);
}

/// The folder of a repacked game, as the player picks it, is the whole game: the installed
/// programs run over the CD's files, with the CD's music kept where it is.
#[test]
fn a_repacked_game_is_put_together_at_start() {
    let player = Player::new("repack");
    let package = player.package("package", &[("XA_3DFX.EXE", PATCHED[0].1), ("XA.EXE", PATCHED[1].1), ("INIT.CFG", "MUSIC=CD_AUDIO\r\n")], &[("XA_3DFX.EXE", ENGLISH[0].1), ("XA.EXE", ENGLISH[1].1), ("LEVEL.DAT", "from the disc")]);
    let mut settings = player.settings(Path::new(""));

    let status = player.pick(&mut settings, &package);
    assert_eq!(status, ("Found: version 1.23 (patched), repacked".to_string(), true));
    assert_eq!(settings.folder, package.display().to_string());
    assert!(loader::renderer_available(&player.game, &settings.folder, GLIDE));
    assert!(loader::renderer_available(&player.game, &settings.folder, SOFTWARE));

    let runs = player.start(&settings);
    assert_eq!(runs, player.own_folder(""));
    // The installed programs, not the disc's, and the files only the disc has.
    assert_eq!(contents(&runs, "XA_3DFX.EXE"), PATCHED[0].1);
    assert_eq!(contents(&runs, "XA.EXE"), PATCHED[1].1);
    assert_eq!(contents(&runs, "LEVEL.DAT"), "from the disc");
    assert!(runs.join("SAVEGAME").is_dir());
    assert!(loader::check_files(&player.game, &runs.display().to_string()).is_ok());
    // The disc's music stays in the player's files: the sheet points at them, and counts the
    // data track, the pregap and the Ogg file's 14191 sectors.
    let sheet = crate::host::cue::load(&runs.join("disc.cue")).expect("the sheet is kept");
    assert_eq!(sheet.starts.len(), 3);
    assert_eq!(sheet.starts[2] - sheet.starts[1], 14191);
    let sound = sheet.sounds[1].as_ref().unwrap();
    assert!(sound.ogg && sound.file == std::fs::canonicalize(package.join("CD/track02.ogg")).unwrap());
}

/// The folder above the installed game isn't the installed game. In the real game, the
/// `recompInstall` fallback (`EXTREME`) makes it look like it holds the programs, and a repack
/// that took it copied the wrong files: the disc's 1.1 programs ran, not the patched ones.
#[test]
fn the_installed_game_is_the_folder_with_the_program_in_it() {
    let player = Player::new("repack-install");
    let package = player.package("package", &[("XA_3DFX.EXE", PATCHED[0].1)], &[("XA_3DFX.EXE", ENGLISH[0].1)]);
    let installed = package.join("HDD/BLUEBYTE/EXTREME");
    assert!(loader::holds_programs_itself(&player.game, &installed));
    assert!(!loader::holds_programs_itself(&player.game, installed.parent().unwrap()));
    assert!(!loader::holds_programs_itself(&player.game, &package));
    // A program of another version in a folder isn't the game either.
    let other = package.join("HDD/OTHER");
    player.folder(&other, &[("XA_3DFX.EXE", "something else")]);
    assert!(!loader::holds_programs_itself(&player.game, &other));
    let repack = loader::repack_in(&player.game, &package).unwrap();
    assert_eq!(repack.install, installed);
    assert_eq!(repack.image, package.join("CD/track01.cue"));
}

#[test]
fn a_repacked_game_keeps_its_saves_and_is_found_again() {
    let player = Player::new("repack-again");
    let package = player.package("package", &[("XA_3DFX.EXE", PATCHED[0].1)], &[("XA_3DFX.EXE", ENGLISH[0].1)]);
    let mut settings = player.settings(Path::new(""));
    player.pick(&mut settings, &package);
    let runs = player.start(&settings);
    std::fs::write(runs.join("SAVEGAME/P0L01M02.BIN"), "progress").unwrap();

    // The next launch: the saved folder, the same game folder, nothing put together twice.
    let again = player.next_launch();
    assert_eq!(Path::new(&again.folder), std::fs::canonicalize(&package).unwrap());
    assert_eq!(player.start(&again), runs);
    assert_eq!(contents(&runs, "SAVEGAME/P0L01M02.BIN"), "progress");
}

/// A copy of the installed game alone beside the program (as a read-only install's copy, or
/// an earlier run of the install picked on its own, leaves) has the repack's programs but no
/// CD: the repack is put together in a folder of its own, not run in that copy with no disc.
#[test]
fn a_copy_of_the_installed_game_alone_isnt_taken_for_the_repack() {
    let player = Player::new("repack-stale");
    let package = player.package("package", &[("XA_3DFX.EXE", PATCHED[0].1), ("XA.EXE", PATCHED[1].1)], &[("XA_3DFX.EXE", ENGLISH[0].1), ("XA.EXE", ENGLISH[1].1), ("LEVEL.DAT", "from the disc")]);
    let stale = player.own_folder("");
    player.folder(&stale, &[("XA_3DFX.EXE", PATCHED[0].1), ("XA.EXE", PATCHED[1].1), ("NOTES.TXT", "the copy's")]);
    let mut settings = player.settings(Path::new(""));
    player.pick(&mut settings, &package);

    let runs = player.start(&settings);
    assert_ne!(runs, stale);
    assert_eq!(contents(&runs, "XA_3DFX.EXE"), PATCHED[0].1);
    assert_eq!(contents(&runs, "LEVEL.DAT"), "from the disc");
    // The copy is left as it was, and the next start finds the repack's own folder again.
    assert_eq!(contents(&stale, "NOTES.TXT"), "the copy's");
    assert!(!stale.join("LEVEL.DAT").exists());
    assert_eq!(player.start(&settings), runs);
}

/// The parts of a repack picked on their own are what they were before: the installed game is
/// a game folder, and the CD's folder is the English disc. Nothing guesses that a game
/// folder and a disc image that happen to be near each other belong together.
#[test]
fn the_parts_of_a_repack_picked_alone_stay_what_they_are() {
    let player = Player::new("repack-inside");
    let package = player.package("package", &[("XA_3DFX.EXE", PATCHED[0].1)], &[("XA_3DFX.EXE", ENGLISH[0].1)]);
    let mut settings = player.settings(Path::new(""));
    let installed = package.join("HDD/BLUEBYTE/EXTREME");
    let status = player.pick(&mut settings, &installed);
    assert_eq!(status, ("Found: version 1.23 (patched)".to_string(), true));
    assert_eq!(Path::new(&settings.folder), installed);
    let status = player.pick(&mut settings, &package.join("CD"));
    assert_eq!(status, ("Found: English CD 1.1.0, disc image".to_string(), true));
}

/// A folder beside a repacked game's two parts isn't the game (found in Lands of Lore II,
/// 2026-12-23, whose launcher then unpacked a game nobody had chosen), but a folder on the
/// way to one of the parts still stands for the whole.
#[test]
fn a_folder_beside_a_repacks_parts_is_not_the_game() {
    let player = Player::new("repack-beside");
    let package = player.package("package", &[("XA_3DFX.EXE", PATCHED[0].1)], &[("XA_3DFX.EXE", ENGLISH[0].1)]);
    let videos = package.join("Videos");
    player.folder(&videos, &[("INTRO.MP4", "a video")]);
    let mut settings = player.settings(Path::new(""));
    let (status, found) = player.pick(&mut settings, &videos);
    assert!(!found, "{status}");
    assert_eq!(Path::new(&settings.folder), videos);

    let status = player.pick(&mut settings, &package.join("HDD"));
    assert_eq!(status, ("Found: version 1.23 (patched), repacked".to_string(), true));
    assert_eq!(Path::new(&settings.folder), package);
}

#[test]
fn a_repack_needs_both_the_game_and_its_disc() {
    let player = Player::new("repack-parts");
    // The game with no CD beside it is the game as before (it runs, and finds no CD).
    let alone = player.root.join("alone");
    player.folder(&alone.join("HDD/EXTREME"), &[("XA_3DFX.EXE", PATCHED[0].1)]);
    assert!(loader::repack_in(&player.game, &alone).is_none());
    // A CD of something else beside it isn't this game's CD.
    let other = player.package("other", &[("XA_3DFX.EXE", PATCHED[0].1)], &[("GAME.EXE", "something else")]);
    assert!(loader::repack_in(&player.game, &other).is_none());
    // A folder that is a game itself is never a repack, whatever is beside it.
    let plain = player.package("plain", &[], &[("XA_3DFX.EXE", ENGLISH[0].1)]);
    player.folder(&plain, &[("XA_3DFX.EXE", PATCHED[0].1)]);
    assert!(loader::repack_in(&player.game, &plain).is_none());
}
