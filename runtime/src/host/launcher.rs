//! A settings screen before the game starts: the game folder, how sharp 3D is,
//! window or fullscreen, the game's own switches, and the mods that can be
//! turned off. It uses SDL's built-in
//! 8x8 font, works with the mouse, the keyboard and a controller, and keeps the
//! choices for next time.

use crate::host::{disc, hotkeys};
use crate::host::video::{symbol, Event};
use crate::loader::{self, Game, Settings};
use crate::sys;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::Mutex;

mod message;

type Pointer = *mut c_void;

const INIT_VIDEO: u32 = 0x20;
const INIT_GAMEPAD: u32 = 0x2000;
const WINDOW_RESIZABLE: u64 = 0x20;
const LOGICAL_LETTERBOX: c_int = 2;
const PIXELFORMAT_RGBA32: u32 = 0x1676_2004;
const ICON_SIZE: c_int = 64;
const EVENT_QUIT: u32 = 0x100;
const EVENT_KEY_DOWN: u32 = 0x300;
const EVENT_MOUSE_MOTION: u32 = 0x400;
const EVENT_MOUSE_BUTTON_DOWN: u32 = 0x401;
const EVENT_GAMEPAD_BUTTON_DOWN: u32 = 0x651;
const EVENT_GAMEPAD_ADDED: u32 = 0x653;
const EVENT_DROP_FILE: u32 = 0x1000;
const KEY_RETURN: u32 = 13;
const KEY_ESCAPE: u32 = 27;
const KEY_SPACE: u32 = 32;
const KEY_RIGHT: u32 = 0x4000_004f;
const KEY_LEFT: u32 = 0x4000_0050;
const KEY_DOWN: u32 = 0x4000_0051;
const KEY_UP: u32 = 0x4000_0052;
const BUTTON_SOUTH: u8 = 0;
const BUTTON_EAST: u8 = 1;
const BUTTON_WEST: u8 = 2;
const KEY_BACKSPACE: u32 = 8;
const KEY_DELETE: u32 = 0x7f;
const BUTTON_START: u8 = 6;
const BUTTON_UP: u8 = 11;
const BUTTON_DOWN: u8 = 12;
const BUTTON_LEFT: u8 = 13;
const BUTTON_RIGHT: u8 = 14;

/// The screen is laid out at 320x240, and scaled up to the window.
const WIDTH: f32 = 320.0;
const HEIGHT: f32 = 240.0;
const CHARACTER: f32 = 8.0;
const MARGIN: f32 = 12.0;
const LONGEST_TEXT: usize = ((WIDTH - 2.0 * MARGIN - 8.0) / CHARACTER) as usize;
/// The window opens at the largest whole scale of 320x240 that fits the screen's usable area
/// with room for a title bar, up to this.
const WINDOW_SCALE: c_int = 4;
/// When the screen's size isn't known: 640x480, which fits a 1024x768 screen.
const FALLBACK_WINDOW_SCALE: c_int = 2;
/// Room for the window's title bar and frame, which the usable area doesn't take off.
const WINDOW_FRAME: c_int = 48;

/// The window's scale for a usable screen area of `usable` (width, height), if known.
fn window_scale(usable: Option<(c_int, c_int)>) -> c_int {
    match usable {
        Some((width, height)) if width > 0 && height > 0 => {
            let fits = (width / WIDTH as c_int).min((height - WINDOW_FRAME) / HEIGHT as c_int);
            fits.clamp(1, WINDOW_SCALE)
        }
        _ => FALLBACK_WINDOW_SCALE,
    }
}
/// The game's path is written at 3/4 size, so a long one fits on two lines. At the
/// window's scale of 4, that's still whole pixels.
const SMALL: f32 = 0.75;
const SMALL_LONGEST: usize = ((WIDTH - 2.0 * MARGIN - 8.0) / (CHARACTER * SMALL)) as usize;
const FRAME_MILLISECONDS: u32 = 16;
const FIRST_SCALE: u32 = 1;
const LAST_SCALE: u32 = 6;
/// An organisation name for the settings folder, shared by every recompiled game.
const SETTINGS_OWNER: &str = "Recompiled Games";
const USER_SETTINGS_FILE: &str = "launcher.ini";
/// The shared name earlier builds kept beside the program; read only when the program's own
/// file isn't there yet, so its settings carry over.
const OLD_SETTINGS_FILE: &str = "settings.ini";

/// The started program's name without its extension (`z-rust`), so that two ports' programs
/// in one folder keep their own settings and logs. Inside an AppImage this is the program in
/// the mount, whose name stays the same from one release to the next.
pub(crate) fn program_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|program| program.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| "recomp".to_string())
}

/// The settings file beside the program: `<program>.settings.ini`.
fn settings_file() -> String {
    format!("{}.settings.ini", program_name())
}
/// Marks a settings file as the launcher's, so a game's own file of that name is never overwritten.
const SETTINGS_HEADER: &str = "; Launcher settings for this recompiled game\n";

pub enum Outcome {
    Start(Settings),
    Quit,
    /// SDL couldn't open a window, so the game goes on with what it had.
    Unavailable(Settings),
}

/// The launcher shows unless `--play` is given, or a run is scripted or headless.
pub fn wanted(arguments: &[String]) -> bool {
    let scripted = std::env::var("RECOMP_SCRIPT").is_ok_and(|script| !script.trim().is_empty());
    let play = arguments.iter().any(|argument| argument.eq_ignore_ascii_case("--play"));
    !play && !scripted && std::env::var_os("RECOMP_HEADLESS").is_none()
}

/// Whether this start skips the launcher, as its "Skip launcher next time" row chose, and if so
/// fills `settings` with what was saved. The launcher still opens with `--launcher`, with Shift
/// held as the program starts, and when the saved game folder no longer checks out.
pub fn skipped(game: &Game, arguments: &[String], settings: &mut Settings) -> bool {
    if arguments.iter().any(|argument| argument.eq_ignore_ascii_case("--launcher")) {
        return false;
    }
    let gave_folder = arguments.iter().any(|argument| !argument.starts_with("--"));
    load(game, settings, gave_folder);
    if !settings.skip_launcher {
        return false;
    }
    if shift_held() {
        note("Shift held: showing the launcher");
        return false;
    }
    let (status, ok) = folder_status(game, &settings.folder);
    if !ok {
        note(&format!("launcher skipping is on, but the game folder no longer checks out ({status}): showing it"));
        return false;
    }
    // A disc image or a read-only folder needs the launcher to unpack or copy it.
    let path = std::path::Path::new(&settings.folder);
    if disc::is_image(path) || !disc::is_writable(path) {
        return false;
    }
    settings.renderer = loader::usable_renderer(game, &settings.folder, settings.renderer);
    note("skipped, as chosen; --launcher or Shift at start brings it back");
    note_settings(game, settings);
    true
}

/// Whether a Shift key is held now, before any window of ours is open.
fn shift_held() -> bool {
    #[cfg(windows)]
    {
        extern "system" {
            fn GetAsyncKeyState(key: i32) -> i16;
        }
        const VK_SHIFT: i32 = 0x10;
        unsafe { GetAsyncKeyState(VK_SHIFT) < 0 }
    }
    #[cfg(not(windows))]
    unsafe {
        // SDL knows the keyboard only for a window that has the focus, so on Linux this
        // finds Shift only where the system tells SDL at once; `--launcher` always works.
        let library = sys::open_sdl();
        if library.is_null() {
            return false;
        }
        let init: unsafe extern "C" fn(u32) -> bool = symbol(library, "SDL_Init");
        if !init(INIT_VIDEO) {
            return false;
        }
        let pump: unsafe extern "C" fn() = symbol(library, "SDL_PumpEvents");
        let modifiers: unsafe extern "C" fn() -> u16 = symbol(library, "SDL_GetModState");
        pump();
        const SHIFT: u16 = 0x0003;
        modifiers() & SHIFT != 0
    }
}

/// Reads the hotkeys from the saved settings, for every start, the launcher's or not.
pub fn load_hotkeys(game: &Game) {
    let beside = read_beside_program(game);
    let Some(text) = beside.or_else(|| settings_path(game).and_then(|path| std::fs::read_to_string(path).ok())) else { return };
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            hotkeys::read_setting(key.trim(), value);
        }
    }
}

/// A step of the launcher in `<program>.log`, written at once in case the next one crashes.
pub(crate) fn note(text: &str) {
    crate::runlog::line(&format!("launcher: {text}"));
}

fn note_settings(game: &Game, settings: &Settings) {
    let renderer = game.renderers.get(settings.renderer).map_or("the game's only one", |(_, label)| *label);
    note(&format!("game {:?}, renderer {renderer}, scale {}, fullscreen {}, vsync {}, 3D on the processor {}", settings.folder, settings.scale, settings.fullscreen, settings.vsync, settings.processor));
}

/// Why SDL couldn't do what was asked.
fn sdl_error() -> String {
    unsafe {
        let library = sys::open_sdl();
        if library.is_null() {
            return "SDL3 couldn't be loaded".to_string();
        }
        let error: unsafe extern "C" fn() -> *const c_char = symbol(library, "SDL_GetError");
        CStr::from_ptr(error()).to_string_lossy().into_owned()
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Row {
    /// Shows the game's folder or disc image, and picks a folder.
    Folder,
    /// Picks a disc image, or a folder by a file in it.
    File,
    /// Picks Extreme Assault's German 3dfx patch, for a German disc without Glide.
    Patch,
    Scale,
    Display,
    Renderer,
    Language,
    Switch(usize),
    Mod(usize),
    /// Where settings, `recomp.log` and unpacked discs go: beside the program or in the XDG
    /// folders (Linux only).
    Files,
    /// Whether later starts go straight into the game. Offered once the game folder checks out.
    SkipLauncher,
    /// Opens the page where the port's own keys are chosen.
    Hotkeys,
    /// Opens the page of settings most players should leave alone.
    Advanced,
    /// Leaves that page.
    Back,
    Start,
    Quit,
}

/// What the player picked or dropped, as the game's place: a disc image stays
/// as it is, any other file stands for the folder it's in, and a folder inside
/// the game, such as the one holding the program on a copy of a disc, stands
/// for the folder above it when only that one has the game's files.
fn game_place(game: &Game, picked: &str) -> String {
    let path = std::path::Path::new(picked);
    if disc::is_image(path) && disc::Disc::open(path).is_ok() {
        return picked.to_string();
    }
    let folder = if path.is_dir() { path.to_path_buf() } else { path.parent().map(|p| p.to_path_buf()).unwrap_or_default() };
    let passes = |folder: &std::path::Path| loader::check_files(game, &folder.to_string_lossy()).is_ok();
    // A mounted CD or DVD whose game is somewhere on it stands for its drive.
    if !passes(&folder) {
        if let Some(drive) = loader::disc_drive(&folder).filter(|drive| loader::check_image(game, drive).is_ok()) {
            return drive.display().to_string();
        }
    }
    // A folder that holds only the disc image, such as a `.bin` and its `.cue`.
    if !passes(&folder) {
        if let Some(image) = disc::image_in(&folder).filter(|image| disc::Disc::open(image).is_ok()) {
            return image.display().to_string();
        }
    }
    match folder.parent() {
        Some(above) if !passes(&folder) && passes(above) => above.display().to_string(),
        _ => folder.display().to_string(),
    }
}

/// Unpacks a chosen disc image beside the program, showing how far
/// it is, and returns that folder. A folder that already holds this image's
/// version is used as it is (see `loader::unpack_target`).
fn unpack_image(sdl: &Sdl, game: &Game, image: &str) -> Result<String, String> {
    loader::unpack_image(game, std::path::Path::new(image), &mut unpack_progress(sdl, game))
}

/// Takes what the player picked or dropped as the game, with a renderer it can
/// run, and returns what to show.
fn choose_game(game: &Game, settings: &mut Settings, picked: &str) -> (String, bool) {
    settings.folder = game_place(game, picked);
    settings.renderer = loader::usable_renderer(game, &settings.folder, settings.renderer);
    folder_status(game, &settings.folder)
}

/// What Start does before the launcher closes: unpacks a chosen disc image. The
/// image stays the choice that's saved, and `loader::run` finds its copy again.
fn prepare_start(game: &Game, settings: &Settings, progress: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let chosen = std::path::Path::new(&settings.folder);
    if disc::is_image(chosen) {
        loader::unpack_image(game, chosen, progress)?;
    }
    // A repacked game is put together here, with the progress shown, as a disc image is.
    if let Some(repack) = loader::repack_in(game, chosen) {
        loader::assemble_repack(game, &repack, progress)?;
        return Ok(());
    }
    // A game folder that can't be written to, such as a mounted disc, is copied: the game
    // saves beside its files. The disc stays the choice, and `loader::run` finds the copy.
    loader::copy_read_only(game, &settings.folder, progress)?;
    Ok(())
}

/// Draws how far unpacking is.
fn unpack_progress<'a>(sdl: &'a Sdl, game: &'a Game) -> impl FnMut(u64, u64) + 'a {
    let mut shown = u64::MAX;
    let mut event = Event([0; 128]);
    move |written, total| {
        let percent = written * 100 / total.max(1);
        if percent == shown {
            return;
        }
        shown = percent;
        // Reading the events keeps the system from calling the window frozen.
        while unsafe { (sdl.poll)(&mut event) } {}
        unsafe {
            sdl.color(BACKGROUND);
            (sdl.clear)(sdl.renderer);
        }
        let title = game.title.to_uppercase();
        sdl.write((WIDTH - title.len() as f32 * CHARACTER) / 2.0, 12.0, &title, VALUE);
        let text = format!("Unpacking the disc: {percent}%");
        sdl.write((WIDTH - text.len() as f32 * CHARACTER) / 2.0, HEIGHT / 2.0 - 12.0, &text, TEXT);
        let bar = [MARGIN, HEIGHT / 2.0 + 4.0, WIDTH - 2.0 * MARGIN, 10.0];
        sdl.rect(bar, PANEL, true);
        sdl.rect([bar[0], bar[1], bar[2] * percent as f32 / 100.0, bar[3]], BORDER, true);
        unsafe { (sdl.present)(sdl.renderer) };
    }
}

/// Where a dialog opens: the chosen folder, or the folder of the chosen image, if it's there,
/// else the program's folder. A folder that doesn't exist, such as the default `game`, makes
/// some dialogs fail to open.
fn dialog_start(chosen: &str) -> CString {
    let path = std::path::Path::new(chosen);
    let folder = if path.is_dir() { Some(path.to_path_buf()) } else if path.is_file() { path.parent().map(|p| p.to_path_buf()) } else { None };
    let start = match folder {
        Some(folder) => absolute(&folder.display().to_string()),
        None => program_folder().map(|p| p.display().to_string()).unwrap_or_default(),
    };
    let start = if start.ends_with(std::path::MAIN_SEPARATOR) { start } else { format!("{start}{}", std::path::MAIN_SEPARATOR) };
    CString::new(start).unwrap_or_default()
}

/// The end of a text, at most `longest` characters, with "..." for the rest.
fn shorten_to(text: &str, longest: usize) -> String {
    let count = text.chars().count();
    if count <= longest {
        return text.to_string();
    }
    let tail: String = text.chars().skip(count - (longest - 3)).collect();
    format!("...{tail}")
}

/// A path in two lines of the small font, broken after a separator. A path too long even for
/// that loses its start, which is the least telling part.
fn path_lines(path: &str) -> [String; 2] {
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= SMALL_LONGEST {
        return [path.to_string(), String::new()];
    }
    let chars = if chars.len() > 2 * SMALL_LONGEST {
        let mut short: Vec<char> = "...".chars().collect();
        short.extend(&chars[chars.len() - (2 * SMALL_LONGEST - 3)..]);
        short
    } else {
        chars
    };
    let earliest = chars.len().saturating_sub(SMALL_LONGEST);
    let split = (earliest..=SMALL_LONGEST.min(chars.len())).rev().find(|&at| at > 0 && matches!(chars[at - 1], '/' | '\\')).unwrap_or(SMALL_LONGEST.min(chars.len()));
    [chars[..split].iter().collect(), chars[split..].iter().collect()]
}

/// Where a folder chosen in SDL's dialog arrives, from its callback.
static PICKED: Mutex<Option<String>> = Mutex::new(None);

unsafe extern "C" fn folder_picked(_: *mut c_void, list: *const *const c_char, _: c_int) {
    if list.is_null() || (*list).is_null() {
        return; // Cancelled, or the system has no folder dialog.
    }
    let folder = CStr::from_ptr(*list).to_string_lossy().into_owned();
    *PICKED.lock().unwrap() = Some(folder);
}

struct Sdl {
    window: Pointer,
    renderer: Pointer,
    set_color: unsafe extern "C" fn(Pointer, u8, u8, u8, u8) -> bool,
    clear: unsafe extern "C" fn(Pointer) -> bool,
    fill_rect: unsafe extern "C" fn(Pointer, *const f32) -> bool,
    outline: unsafe extern "C" fn(Pointer, *const f32) -> bool,
    text: unsafe extern "C" fn(Pointer, f32, f32, *const c_char) -> bool,
    present: unsafe extern "C" fn(Pointer) -> bool,
    poll: unsafe extern "C" fn(*mut Event) -> bool,
    convert: unsafe extern "C" fn(Pointer, *mut Event) -> bool,
    /// The file dialog: callback, its data, the window, the file kinds and
    /// their count, where to start, and whether several files may be picked.
    pick_file: unsafe extern "C" fn(unsafe extern "C" fn(*mut c_void, *const *const c_char, c_int), *mut c_void, Pointer, *const c_void, c_int, *const c_char, bool),
    pick_folder: unsafe extern "C" fn(unsafe extern "C" fn(*mut c_void, *const *const c_char, c_int), *mut c_void, Pointer, *const c_char, bool),
    set_scale: unsafe extern "C" fn(Pointer, f32, f32) -> bool,
    open_gamepad: unsafe extern "C" fn(u32) -> Pointer,
    delay: unsafe extern "C" fn(u32),
    destroy_renderer: unsafe extern "C" fn(Pointer),
    destroy_window: unsafe extern "C" fn(Pointer),
    /// For the `launcher:NAME` script step: the drawn screen as a surface,
    /// turned into RGB.
    read_pixels: unsafe extern "C" fn(Pointer, *const c_void) -> Pointer,
    convert_surface: unsafe extern "C" fn(Pointer, u32) -> Pointer,
    destroy_surface: unsafe extern "C" fn(Pointer),
}

impl Sdl {
    fn open(game: &Game) -> Option<Sdl> {
        unsafe {
            let library = sys::open_sdl();
            if library.is_null() {
                return None;
            }
            let init: unsafe extern "C" fn(u32) -> bool = symbol(library, "SDL_Init");
            if !init(INIT_VIDEO) {
                return None;
            }
            init(INIT_GAMEPAD);
            let create_window: unsafe extern "C" fn(*const c_char, c_int, c_int, u64) -> Pointer = symbol(library, "SDL_CreateWindow");
            let title = CString::new(format!("{} - Rust - {} - Launcher", game.title, game.version)).unwrap();
            let primary: unsafe extern "C" fn() -> u32 = symbol(library, "SDL_GetPrimaryDisplay");
            let usable_bounds: unsafe extern "C" fn(u32, *mut [c_int; 4]) -> bool = symbol(library, "SDL_GetDisplayUsableBounds");
            let mut bounds = [0; 4];
            let usable = usable_bounds(primary(), &mut bounds).then_some((bounds[2], bounds[3]));
            let scale = window_scale(usable);
            let window = create_window(title.as_ptr(), WIDTH as c_int * scale, HEIGHT as c_int * scale, WINDOW_RESIZABLE);
            if window.is_null() {
                return None;
            }
            if game.icon.len() == (ICON_SIZE * ICON_SIZE * 4) as usize {
                let create_surface: unsafe extern "C" fn(c_int, c_int, u32, *const u8, c_int) -> Pointer = symbol(library, "SDL_CreateSurfaceFrom");
                let set_icon: unsafe extern "C" fn(Pointer, Pointer) -> bool = symbol(library, "SDL_SetWindowIcon");
                let surface = create_surface(ICON_SIZE, ICON_SIZE, PIXELFORMAT_RGBA32, game.icon.as_ptr(), ICON_SIZE * 4);
                if !surface.is_null() {
                    set_icon(window, surface);
                }
            }
            let create_renderer: unsafe extern "C" fn(Pointer, *const c_char) -> Pointer = symbol(library, "SDL_CreateRenderer");
            let renderer = create_renderer(window, std::ptr::null());
            if renderer.is_null() {
                return None;
            }
            let set_logical: unsafe extern "C" fn(Pointer, c_int, c_int, c_int) -> bool = symbol(library, "SDL_SetRenderLogicalPresentation");
            set_logical(renderer, WIDTH as c_int, HEIGHT as c_int, LOGICAL_LETTERBOX);
            Some(Sdl {
                window,
                renderer,
                set_color: symbol(library, "SDL_SetRenderDrawColor"),
                clear: symbol(library, "SDL_RenderClear"),
                fill_rect: symbol(library, "SDL_RenderFillRect"),
                outline: symbol(library, "SDL_RenderRect"),
                text: symbol(library, "SDL_RenderDebugText"),
                present: symbol(library, "SDL_RenderPresent"),
                poll: symbol(library, "SDL_PollEvent"),
                convert: symbol(library, "SDL_ConvertEventToRenderCoordinates"),
                pick_file: symbol(library, "SDL_ShowOpenFileDialog"),
                pick_folder: symbol(library, "SDL_ShowOpenFolderDialog"),
                set_scale: symbol(library, "SDL_SetRenderScale"),
                open_gamepad: symbol(library, "SDL_OpenGamepad"),
                delay: symbol(library, "SDL_Delay"),
                destroy_renderer: symbol(library, "SDL_DestroyRenderer"),
                destroy_window: symbol(library, "SDL_DestroyWindow"),
                read_pixels: symbol(library, "SDL_RenderReadPixels"),
                convert_surface: symbol(library, "SDL_ConvertSurface"),
                destroy_surface: symbol(library, "SDL_DestroySurface"),
            })
        }
    }

    fn color(&self, (red, green, blue): (u8, u8, u8)) {
        unsafe { (self.set_color)(self.renderer, red, green, blue, 255) };
    }

    fn rect(&self, area: [f32; 4], colour: (u8, u8, u8), filled: bool) {
        self.color(colour);
        unsafe {
            if filled {
                (self.fill_rect)(self.renderer, area.as_ptr());
            } else {
                (self.outline)(self.renderer, area.as_ptr());
            }
        }
    }

    fn write(&self, x: f32, y: f32, text: &str, colour: (u8, u8, u8)) {
        self.color(colour);
        // The built-in font has only ASCII.
        let plain: String = text.chars().map(|c| if c.is_ascii() && !c.is_ascii_control() { c } else { '?' }).collect();
        let text = CString::new(plain).unwrap();
        unsafe { (self.text)(self.renderer, x, y, text.as_ptr()) };
    }

    /// Writes at 3/4 size, at a place on the usual 320x240 screen.
    fn write_small(&self, x: f32, y: f32, text: &str, colour: (u8, u8, u8)) {
        unsafe { (self.set_scale)(self.renderer, SMALL, SMALL) };
        self.write(x / SMALL, y / SMALL, text, colour);
        unsafe { (self.set_scale)(self.renderer, 1.0, 1.0) };
    }

    /// A line of a row: at full size, at 3/4 when only that holds it whole, and of a still
    /// longer one its end.
    fn write_whole(&self, x: f32, y: f32, text: &str, colour: (u8, u8, u8)) {
        if text.chars().count() <= LONGEST_TEXT {
            self.write(x, y, text, colour);
        } else {
            self.write_small(x, y + 1.0, &shorten_to(text, SMALL_LONGEST), colour);
        }
    }

    fn write_right(&self, y: f32, text: &str, colour: (u8, u8, u8)) {
        self.write(WIDTH - MARGIN - 4.0 - text.len() as f32 * CHARACTER, y, text, colour);
    }

    fn close(self) {
        unsafe {
            (self.destroy_renderer)(self.renderer);
            (self.destroy_window)(self.window);
        }
    }
}

// In the manner of Extreme Assault's menus, drawn from scratch: a dark
// night-vision green screen in a riveted steel frame, with a red accent.
const BACKGROUND: (u8, u8, u8) = (8, 22, 16);
const PANEL: (u8, u8, u8) = (16, 38, 28);
const SELECTED: (u8, u8, u8) = (30, 70, 50);
const BORDER: (u8, u8, u8) = (150, 210, 175);
const TEXT: (u8, u8, u8) = (200, 225, 210);
const VALUE: (u8, u8, u8) = (235, 245, 238);
const GOOD: (u8, u8, u8) = (120, 230, 150);
const BAD: (u8, u8, u8) = (235, 50, 40);
const DIM: (u8, u8, u8) = (95, 130, 110);
const SCANLINE: (u8, u8, u8) = (5, 15, 11);
const STEEL_LIGHT: (u8, u8, u8) = (170, 180, 190);
const STEEL: (u8, u8, u8) = (95, 105, 118);
const STEEL_DARK: (u8, u8, u8) = (40, 46, 56);
const ACCENT: (u8, u8, u8) = (220, 30, 25);
/// The frame's width around the screen.
const FRAME: f32 = 5.0;

/// The steel frame, its rivets, the screen's scanlines and the red marks
/// beside the title, under everything else.
fn draw_frame(sdl: &Sdl) {
    // Scanlines across the screen, as on the menus' monitors.
    let mut y = FRAME;
    while y < HEIGHT - FRAME {
        sdl.rect([FRAME, y, WIDTH - 2.0 * FRAME, 1.0], SCANLINE, true);
        y += 2.0;
    }
    // A bevelled frame: light on the top and left, dark on the bottom and right.
    sdl.rect([0.0, 0.0, WIDTH, FRAME], STEEL, true);
    sdl.rect([0.0, HEIGHT - FRAME, WIDTH, FRAME], STEEL_DARK, true);
    sdl.rect([0.0, 0.0, FRAME, HEIGHT], STEEL, true);
    sdl.rect([WIDTH - FRAME, 0.0, FRAME, HEIGHT], STEEL_DARK, true);
    sdl.rect([0.0, 0.0, WIDTH, 1.0], STEEL_LIGHT, true);
    sdl.rect([0.0, 0.0, 1.0, HEIGHT], STEEL_LIGHT, true);
    sdl.rect([FRAME - 1.0, FRAME - 1.0, WIDTH - 2.0 * FRAME + 2.0, HEIGHT - 2.0 * FRAME + 2.0], STEEL_DARK, false);
    for (x, y) in [(1.5, 1.5), (WIDTH - 3.5, 1.5), (1.5, HEIGHT - 3.5), (WIDTH - 3.5, HEIGHT - 3.5)] {
        sdl.rect([x, y, 2.0, 2.0], STEEL_LIGHT, true);
    }
    // Red chevrons pointing in at the title, each a stack of bars.
    for row in 0..7 {
        // 0 at the top and bottom bars, 3 at the middle one.
        let reach = 3.0 - (row as f32 - 3.0).abs();
        let y = 9.0 + row as f32 * 2.0;
        sdl.rect([MARGIN + reach, y, 3.0, 2.0], ACCENT, true);
        sdl.rect([WIDTH - MARGIN - 3.0 - reach, y, 3.0, 2.0], ACCENT, true);
    }
}

/// The folder's state, in a line short enough for the screen.
fn folder_status(game: &Game, folder: &str) -> (String, bool) {
    if disc::is_image(std::path::Path::new(folder)) {
        return match loader::check_image(game, std::path::Path::new(folder)) {
            Ok(()) => match loader::version_in(game, folder) {
                Some(name) => (format!("Found: {name}, disc image"), true),
                None => ("Disc image found, unpacked at start".to_string(), true),
            },
            Err(problem) => {
                note(&format!("the disc image can't be used: {problem}"));
                (message::IMAGE_PROBLEM.to_string(), false)
            }
        };
    }
    match loader::check_files(game, folder) {
        Ok(()) => {
            let path = std::path::Path::new(folder);
            let disc = if loader::repack_in(game, path).is_some() { ", repacked" } else if disc::is_writable(path) { "" } else { ", on disc" };
            match loader::version_in(game, folder) {
                Some(name) => (format!("Found: {name}{disc}"), true),
                None if disc.is_empty() => ("Game files found".to_string(), true),
                None => ("Game found on disc, copied at start".to_string(), true),
            }
        }
        Err(text) => {
            let problem = text.lines().find(|line| line.starts_with("Missing") || line.starts_with("From a different")).unwrap_or("Game files not found");
            // A long list doesn't fit, and names a wrong folder better than any file does.
            let files = problem.split_once(": ").map_or(0, |(_, list)| list.split(", ").count());
            let short = match problem {
                _ if files <= 2 && problem.len() <= LONGEST_TEXT => problem,
                _ if problem.starts_with("Missing") => "Game files are missing",
                _ => "Game files are from a different version",
            };
            (short.to_string(), false)
        }
    }
}

/// What the message page (`message.rs`) takes from this launcher's look: the colours of a
/// problem's title, of its text and of the hint under it,
fn message_colours() -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)) {
    (BAD, TEXT, DIM)
}

/// the screen behind it,
fn message_backdrop(sdl: &Sdl, game: &Game) {
    unsafe {
        sdl.color(BACKGROUND);
        (sdl.clear)(sdl.renderer);
    }
    draw_frame(sdl);
    let title = game.title.to_uppercase();
    let rest = format!(" - RUST - {}", game.version);
    let left = (WIDTH - (title.len() + rest.len()) as f32 * CHARACTER) / 2.0;
    sdl.write(left, 12.0, &title, VALUE);
    sdl.write(left + title.len() as f32 * CHARACTER, 12.0, &rest, DIM);
}

/// and its panel and buttons.
fn message_panel(sdl: &Sdl, area: [f32; 4], chosen: bool) {
    sdl.rect(area, if chosen { SELECTED } else { PANEL }, true);
    if chosen {
        sdl.rect(area, BORDER, false);
        sdl.rect([area[0], area[1], 2.0, area[3]], ACCENT, true);
    }
}

/// The page's title when adding the German 3dfx patch failed, which is also the folder
/// row's line for it.
const PATCH_FAILED: &str = "Adding the 3dfx patch failed";

/// Remembers a file or folder dropped onto the window.
fn take_drop(event: &Event) {
    let pointer = usize::from_le_bytes(event.0[40..48].try_into().unwrap()) as *const c_char;
    if !pointer.is_null() {
        let dropped = unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned();
        *PICKED.lock().unwrap() = Some(dropped);
    }
}

/// Everything there is to say about game files that can't be used, which the folder row's
/// one line only sums up. Read when it's shown, since it reads a disc image again.
fn problem_text(game: &Game, folder: &str) -> Option<String> {
    let files = loader::check_files(game, folder).err()?;
    let path = std::path::Path::new(folder);
    if disc::is_image(path) {
        return loader::check_image(game, path).err().map(|problem| format!("{folder}\n\n{problem}"));
    }
    Some(files)
}

/// Counts names in the game folder that another name in the same folder matches when case is
/// ignored. Windows can't hold both, so copying a patch over the game there replaces the old file,
/// but on Linux both stay, such as a translation's speech beside the original's, and the game
/// gets either one.
fn case_duplicates(folder: &str) -> usize {
    let mut count = 0;
    let mut folders = vec![std::path::PathBuf::from(folder)];
    while let Some(path) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&path) else { continue };
        let mut names = Vec::new();
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(entry.path());
            }
            names.push(entry.file_name().to_string_lossy().to_lowercase());
        }
        names.sort();
        let all = names.len();
        names.dedup();
        if names.len() < all {
            eprintln!("launcher: {} has names that differ only in case", path.display());
        }
        count += all - names.len();
    }
    count
}

/// A warning about the folder, in two short lines, when files of a patch sit beside the ones it
/// was meant to replace.
fn folder_warning(folder: &str) -> Option<[String; 2]> {
    match case_duplicates(folder) {
        0 => None,
        1 => Some(["Warning: 1 file is there twice".to_string(), "Patch not copied over the old one?".to_string()]),
        count => Some([format!("Warning: {count} files are there twice"), "Patch not copied over the old ones?".to_string()]),
    }
}

fn absolute(folder: &str) -> String {
    let full = std::fs::canonicalize(folder).map_or(folder.to_string(), |path| path.display().to_string());
    // Windows gives the long-path form, which nobody types.
    full.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(full)
}

/// The folder of the program the player started. An AppImage's program sits in a read-only
/// mount, so for one it's the folder holding the AppImage file.
pub(crate) fn program_folder() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    if let Some(folder) = TEST_PROGRAM_FOLDER.with(|folder| folder.borrow().clone()) {
        return Some(folder);
    }
    let program = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from).or_else(|| std::env::current_exe().ok())?;
    program.parent().map(|folder| folder.to_path_buf())
}

/// The XDG folders for settings and for data (`recomp.log`, unpacked discs), when the player
/// chose them; `None` keeps everything beside the program (the portable default).
static XDG: Mutex<Option<(std::path::PathBuf, std::path::PathBuf)>> = Mutex::new(None);

fn xdg() -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    XDG.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// Whether the launcher offers the choice of where files go: only Linux has XDG folders.
const XDG_OFFERED: bool = cfg!(target_os = "linux");

/// The XDG base folder from `variable`, or `fallback` under the home folder, as the spec says:
/// a relative path in the variable is ignored.
fn xdg_base(variable: &str, fallback: &str) -> Option<std::path::PathBuf> {
    let set = std::env::var_os(variable).map(std::path::PathBuf::from).filter(|path| path.is_absolute());
    set.or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(fallback)))
}

/// `$XDG_CONFIG_HOME/<game>-rust` and `$XDG_DATA_HOME/<game>-rust`, on Linux.
fn xdg_paths(game: &Game) -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    if !XDG_OFFERED {
        return None;
    }
    let name = format!("{}-rust", game.title.to_lowercase().replace(' ', "-"));
    Some((xdg_base("XDG_CONFIG_HOME", ".config")?.join(&name), xdg_base("XDG_DATA_HOME", ".local/share")?.join(&name)))
}

/// Linux only: the launcher's "Files kept" row, or `--xdg`, keeps the settings in
/// `$XDG_CONFIG_HOME/<game>-rust` and the data in `$XDG_DATA_HOME/<game>-rust`, for an
/// AppImage kept in a shared folder such as an AppImage manager's. Our `settings.ini` in
/// that settings folder is what keeps the choice for later starts. Called once at the
/// start, before anything is written.
pub(crate) fn choose_folders(game: &Game, arguments: &[String]) {
    let asked = arguments.iter().any(|argument| argument.eq_ignore_ascii_case("--xdg"));
    let Some((config, _)) = xdg_paths(game) else { return };
    let chosen = [settings_file(), OLD_SETTINGS_FILE.to_string()]
        .iter()
        .any(|name| std::fs::read_to_string(config.join(name)).is_ok_and(|text| text.starts_with(SETTINGS_HEADER)));
    if asked || chosen {
        set_xdg(game, true);
    }
}

/// Switches between the XDG folders and the program's. The XDG ones are made, and a
/// `settings.ini` with only the header marks the choice until the settings are saved there.
/// Switching back removes that `settings.ini` and the folder if it's then empty; the data
/// folder, with any unpacked discs, is left alone.
fn set_xdg(game: &Game, on: bool) {
    let Some((config, data)) = xdg_paths(game) else { return };
    let marker = config.join(settings_file());
    if on {
        let made = std::fs::create_dir_all(&config).is_ok() && std::fs::create_dir_all(&data).is_ok();
        if made && (marker.exists() || std::fs::write(&marker, SETTINGS_HEADER).is_ok()) {
            *XDG.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((config, data));
        } else {
            note(&format!("couldn't make {} and {}: files stay beside the program", config.display(), data.display()));
        }
    } else {
        *XDG.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        for marker in [marker, config.join(OLD_SETTINGS_FILE)] {
            if std::fs::read_to_string(&marker).is_ok_and(|text| text.starts_with(SETTINGS_HEADER)) {
                let _ = std::fs::remove_file(&marker);
            }
        }
        let _ = std::fs::remove_dir(&config);
    }
}

/// Whether the XDG folders are in use.
pub(crate) fn xdg_on() -> bool {
    xdg().is_some()
}

/// Where the port's own files go: `recomp.log` and unpacked or copied discs. Beside the
/// program, or the XDG data folder.
pub(crate) fn files_folder() -> Option<std::path::PathBuf> {
    match xdg() {
        Some((_, data)) => Some(data),
        None => program_folder(),
    }
}

/// Where the settings go: beside the program (or in the XDG settings folder),
/// unless a game's own file of that name is there.
fn settings_beside_program() -> Option<std::path::PathBuf> {
    let folder = match xdg() {
        Some((config, _)) => config,
        None => program_folder()?,
    };
    let path = folder.join(settings_file());
    let ours = std::fs::read_to_string(&path).map_or(!path.exists(), |text| text.starts_with(SETTINGS_HEADER));
    ours.then_some(path)
}

/// The saved settings beside the program (or in the XDG settings folder): the program's own
/// file, else the `settings.ini` of earlier builds when it's the launcher's and this game's.
fn read_beside_program(game: &Game) -> Option<String> {
    let path = settings_beside_program()?;
    std::fs::read_to_string(&path).ok().or_else(|| {
        let old = std::fs::read_to_string(path.with_file_name(OLD_SETTINGS_FILE)).ok()?;
        // Every port's launcher wrote that name with that first line. The XDG folder is
        // this game's own; beside the program, the game folder it names tells whose it is.
        let ours = |folder: &str| xdg_on() || folder_status(game, folder).1;
        (old.starts_with(SETTINGS_HEADER) && names_folder(&old, ours)).then_some(old)
    })
}

/// Whether saved settings name a game folder that `ours` takes.
fn names_folder(settings: &str, ours: impl Fn(&str) -> bool) -> bool {
    let folder = settings.lines().filter_map(|line| line.split_once('=')).find(|(key, _)| key.trim() == "folder");
    folder.is_some_and(|(_, value)| !value.trim().is_empty() && ours(value.trim()))
}

/// SDL's settings folder for the game, used when the program's folder can't be written, and
/// where earlier builds kept their settings.
fn settings_path(game: &Game) -> Option<std::path::PathBuf> {
    settings_path_for(game.title)
}

fn settings_path_for(title: &str) -> Option<std::path::PathBuf> {
    unsafe {
        let library = sys::open_sdl();
        if library.is_null() {
            return None;
        }
        let pref_path: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_char = symbol(library, "SDL_GetPrefPath");
        // The title was "Extreme Assault Rust" until 2026-11-20; the folder keeps that name so
        // settings saved there are still found.
        let _ = title;
        let (owner, title) = (CString::new(SETTINGS_OWNER).unwrap(), CString::new("Extreme Assault Rust").unwrap());
        let folder = pref_path(owner.as_ptr(), title.as_ptr());
        if folder.is_null() {
            return None;
        }
        Some(std::path::PathBuf::from(CStr::from_ptr(folder).to_string_lossy().into_owned()).join(USER_SETTINGS_FILE))
    }
}

/// The folder `settings_path` is in, for `<program>.log` when the program's folder is read-only.
pub(crate) fn settings_folder(game: &Game) -> Option<std::path::PathBuf> {
    Some(settings_path(game)?.parent()?.to_path_buf())
}

/// `text` (a settings file) with `KEY=VALUE` in place of that key's line, or
/// added at the end.
fn with_setting(text: &str, key: &str, value: &str) -> String {
    let line = format!("{key}={value}");
    let mut found = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|old| if old.split_once('=').is_some_and(|(name, _)| name.trim() == key) { found = true; line.clone() } else { old.to_string() })
        .collect();
    if !found {
        lines.push(line);
    }
    lines.join("\n") + "\n"
}

/// Keeps a choice made in the game for the next start: in the settings file
/// the launcher reads, beside the program or in SDL's settings folder,
/// wherever the last start's settings are.
pub(crate) fn save_setting(title: &str, key: &str, value: &str) {
    let beside = settings_beside_program().filter(|path| path.exists());
    let Some(path) = beside.or_else(|| settings_path_for(title)) else { return };
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| SETTINGS_HEADER.to_string());
    let _ = std::fs::write(&path, with_setting(&text, key, value));
}

/// Fills in what the last run chose, where the command line didn't say.
fn load(game: &Game, settings: &mut Settings, arguments_gave_folder: bool) {
    let arguments_gave_renderer = std::env::args().any(|argument| argument.starts_with("--renderer="));
    let arguments_gave_language = std::env::args().any(|argument| argument.starts_with("--language="));
    let arguments_gave_vsync = std::env::args().any(|argument| argument.starts_with("--vsync="));
    let beside = read_beside_program(game);
    let Some(text) = beside.or_else(|| settings_path(game).and_then(|path| std::fs::read_to_string(path).ok())) else { return };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        match key.trim() {
            "folder" if !arguments_gave_folder && !value.trim().is_empty() => settings.folder = value.trim().to_string(),
            "scale" => settings.scale = value.trim().parse().unwrap_or(settings.scale).clamp(FIRST_SCALE, LAST_SCALE),
            "fullscreen" => settings.fullscreen = value.trim() == "1",
            "vsync" if !arguments_gave_vsync => settings.vsync = value.trim() != "0",
            "skip_launcher" => settings.skip_launcher = value.trim() == "1",
            name if hotkeys::read_setting(name, value) => {}
            "renderer" if !arguments_gave_renderer => settings.renderer = loader::find_choice(game.renderers, value.trim()).unwrap_or(settings.renderer),
            "language" if !arguments_gave_language => settings.language = loader::find_choice(game.languages, value.trim()).unwrap_or(settings.language),
            name => {
                if let Some(index) = game.switches.iter().position(|(switch, _, _)| *switch == name) {
                    settings.switches[index] = value.trim() == "1";
                }
                let file = name.strip_prefix("mod.").unwrap_or_default();
                let named_on_command_line = std::env::args().any(|argument| {
                    argument.strip_prefix("--mod-off=").or_else(|| argument.strip_prefix("--mod-on=")).is_some_and(|named| named.eq_ignore_ascii_case(file))
                });
                if let Some(index) = game.mods.iter().position(|(mod_file, ..)| *mod_file == file) {
                    if !named_on_command_line {
                        settings.mods[index] = value.trim() == "1";
                    }
                }
            }
        }
    }
}

fn save(game: &Game, settings: &Settings) {
    let mut text = format!("{SETTINGS_HEADER}folder={}\nscale={}\nfullscreen={}\nvsync={}\n", absolute(&settings.folder), settings.scale, settings.fullscreen as u8, settings.vsync as u8);
    if let Some((_, label)) = game.renderers.get(settings.renderer) {
        text.push_str(&format!("renderer={label}\n"));
    }
    if let Some((_, label)) = game.languages.get(settings.language) {
        text.push_str(&format!("language={label}\n"));
    }
    for ((name, _, _), on) in game.switches.iter().zip(&settings.switches) {
        text.push_str(&format!("{name}={}\n", *on as u8));
    }
    for ((file, ..), on) in game.mods.iter().zip(&settings.mods) {
        text.push_str(&format!("mod.{file}={}\n", *on as u8));
    }
    text.push_str(&format!("skip_launcher={}\n", settings.skip_launcher as u8));
    text.push_str(&hotkeys::setting_lines());
    // The "Files kept" row moves the settings, and later logs and unpacked discs; this run's
    // log stays where it was opened.
    if settings.xdg != xdg_on() {
        note(&format!("files kept {}", if settings.xdg { "in the XDG folders" } else { "beside the program" }));
        set_xdg(game, settings.xdg);
    }
    // A folder such as Program Files can refuse the write.
    let written = settings_beside_program().is_some_and(|path| std::fs::write(path, &text).is_ok());
    if !written {
        if let Some(path) = settings_path(game) {
            let _ = std::fs::write(path, text);
        }
    }
}

const FOLDER_TOP: f32 = 34.0;
const FOLDER_HEIGHT: f32 = 46.0;
const ROWS_TOP: f32 = 86.0;
const ROW_HEIGHT: f32 = 18.0;
const ROW_GAP: f32 = 2.0;
/// Where the rows must end, above the two hint lines.
const ROWS_BOTTOM: f32 = HEIGHT - 30.0;

/// The rows of the first page, or of the advanced one. That page holds what
/// the defaults get right for nearly everyone: the switches and mods marked
/// `launcher-advanced`, and where files are kept. The first page offers it
/// only if it has rows.
fn rows(game: &Game, advanced: bool, folder: &str) -> Vec<Row> {
    let mut more = Vec::new();
    let mods = |on_advanced: bool| (0..game.mods.len()).filter(move |index| game.mods[*index].3 == on_advanced).map(Row::Mod);
    let switches = |on_advanced: bool| (0..game.switches.len()).filter(move |index| switch_label(game, *index).1 == on_advanced).map(Row::Switch);
    more.extend(switches(true));
    more.extend(mods(true));
    if XDG_OFFERED {
        more.push(Row::Files);
    }
    if advanced {
        more.push(Row::Back);
        return more;
    }
    let mut rows = vec![Row::Folder, Row::File];
    if patch_wanted(game, folder) {
        rows.push(Row::Patch);
    }
    rows.extend([Row::Scale, Row::Display]);
    // The renderer is on the first page (user, 2026-11-15: "put the renderer
    // option back on the first page of the launcher").
    if game.renderers.len() > 1 {
        rows.push(Row::Renderer);
    }
    if game.languages.len() > 1 {
        rows.push(Row::Language);
    }
    rows.extend(switches(false));
    rows.extend(mods(false));
    // Hotkeys sit on the first page, just above Advanced (user, 2026-11-26).
    rows.extend([Row::SkipLauncher, Row::Hotkeys]);
    if !more.is_empty() {
        rows.push(Row::Advanced);
    }
    rows.extend([Row::Start, Row::Quit]);
    rows
}

/// Whether the chosen game is Extreme Assault's German disc without its 3dfx
/// patch: an unpacked folder, or a disc image whose version says so.
fn patch_wanted(game: &Game, folder: &str) -> bool {
    // Rows are drawn every frame, and this reads the program: kept for the folder.
    let mut known = PATCH_WANTED.lock().unwrap();
    if let Some((for_folder, wanted)) = known.as_ref() {
        if for_folder == folder {
            return *wanted;
        }
    }
    let wanted = if disc::is_image(std::path::Path::new(folder)) {
        match loader::unpacked_copy(game, std::path::Path::new(folder)) {
            Some(copy) => super::rtpatch::wanted(&copy.to_string_lossy()),
            None => loader::version_in(game, folder).is_some_and(|name| name.starts_with("German CD")),
        }
    } else {
        super::rtpatch::wanted(folder)
    };
    *known = Some((folder.to_string(), wanted));
    wanted
}

/// The patch row's texts, which share its one line (a test checks they fit).
const PATCH_LABEL: &str = "Add the 3dfx patch";
const PATCH_ACTION: &str = "Choose file...";

/// `patch_wanted`'s last answer, and the folder it was for.
static PATCH_WANTED: Mutex<Option<(String, bool)>> = Mutex::new(None);

/// Adds the German 3dfx patch from `patch` (`PATCH.EXE`'s bytes) to the chosen
/// game, unpacking a disc image first, and returns what to show. An image
/// stays the chosen game.
fn add_patch(sdl: &Sdl, game: &Game, chosen: &str, patch: &[u8]) -> (String, bool) {
    let folder = if disc::is_image(std::path::Path::new(chosen)) {
        match unpack_image(sdl, game, chosen) {
            Ok(unpacked) => unpacked,
            Err(problem) => return (problem, false),
        }
    } else {
        chosen.to_string()
    };
    let added = super::rtpatch::apply_to(&folder, patch);
    *PATCH_WANTED.lock().unwrap() = None;
    match added {
        Ok(_) => {
            let status = folder_status(game, &folder);
            if status.1 { ("3dfx patch added: Glide ready".to_string(), true) } else { status }
        }
        Err(problem) => (format!("Patch: {problem}"), false),
    }
}

/// A switch's label, and whether its row is on the advanced page: a label
/// that starts `advanced:` in `recompSwitches`, such as Extreme Assault's
/// `forbid16bitcolor`, which modern machines don't need.
fn switch_label(game: &Game, index: usize) -> (&'static str, bool) {
    let label = game.switches[index].2;
    match label.strip_prefix("advanced:") {
        Some(rest) => (rest.trim(), true),
        None => (label, false),
    }
}

/// A row's top and height on the screen. Rows get shorter when there are too
/// many to fit at the usual height, down to a little more than the font. The
/// first page's first row is the folder's, which is taller and set apart.
fn place(index: usize, count: usize, advanced: bool) -> (f32, f32) {
    let folder = usize::from(!advanced);
    if index < folder {
        return (FOLDER_TOP, FOLDER_HEIGHT);
    }
    let pitch = ((ROWS_BOTTOM - ROWS_TOP) / (count - folder).max(1) as f32).min(ROW_HEIGHT + ROW_GAP);
    let gap = (pitch * ROW_GAP / (ROW_HEIGHT + ROW_GAP)).max(1.0);
    (ROWS_TOP + (index - folder) as f32 * pitch, pitch - gap)
}

fn draw(sdl: &Sdl, game: &Game, settings: &Settings, status: &(String, bool), warning: &Option<[String; 2]>, selected: usize, advanced: bool) {
    unsafe {
        sdl.color(BACKGROUND);
        (sdl.clear)(sdl.renderer);
    }
    draw_frame(sdl);
    // The line reads `TITLE - RUST - version` in every port.
    let title = game.title.to_uppercase();
    let rest = format!(" - RUST - {}", game.version);
    let left = (WIDTH - (title.len() + rest.len()) as f32 * CHARACTER) / 2.0;
    sdl.write(left, 12.0, &title, VALUE);
    sdl.write(left + title.len() as f32 * CHARACTER, 12.0, &rest, DIM);
    let all = rows(game, advanced, &settings.folder);
    if advanced {
        let left = MARGIN + 4.0;
        sdl.write(left, FOLDER_TOP + 4.0, "Advanced settings", TEXT);
        sdl.write(left, FOLDER_TOP + 17.0, "The defaults suit most machines.", DIM);
        sdl.write(left, FOLDER_TOP + 30.0, "Change them if the game runs badly.", DIM);
    }
    for (index, row) in all.iter().enumerate() {
        let (top, height) = place(index, all.len(), advanced);
        let area = [MARGIN, top, WIDTH - 2.0 * MARGIN, height];
        sdl.rect(area, if index == selected { SELECTED } else { PANEL }, true);
        if index == selected {
            sdl.rect(area, BORDER, false);
            // A red marker on the selected row's left edge.
            sdl.rect([MARGIN, top, 2.0, height], ACCENT, true);
        }
        let line = top + (height - CHARACTER) / 2.0;
        let left = MARGIN + 4.0;
        match row {
            Row::Folder => {
                sdl.write(left, top + 4.0, "Game files", TEXT);
                sdl.write_right(top + 4.0, "Choose folder...", DIM);
                let [first, second] = path_lines(&absolute(&settings.folder));
                sdl.write_small(left, top + 15.0, &first, VALUE);
                sdl.write_small(left, top + 23.0, &second, VALUE);
                sdl.write_whole(left, top + 34.0, &status.0, if status.1 { GOOD } else { BAD });
            }
            Row::File => sdl.write(left, line, "Choose a disc image or game file", TEXT),
            Row::Patch => {
                sdl.write(left, line, PATCH_LABEL, TEXT);
                sdl.write_right(line, PATCH_ACTION, DIM);
            }
            Row::SkipLauncher if !status.1 => {
                // Offered only once the game folder checks out.
                sdl.write(left, line, "Skip launcher next time", DIM);
                sdl.write_right(line, "Off", DIM);
            }
            Row::Scale | Row::Display | Row::Renderer | Row::Language | Row::Switch(_) | Row::Mod(_) | Row::Files | Row::SkipLauncher => {
                let label = match row {
                    Row::Files => "Files kept",
                    Row::SkipLauncher => "Skip launcher next time",
                    Row::Scale => "3D resolution",
                    Row::Display => "Display",
                    Row::Renderer => "Renderer",
                    Row::Language => "Text language",
                    Row::Switch(switch) => switch_label(game, *switch).0,
                    Row::Mod(index) => game.mods[*index].1,
                    _ => "",
                };
                if *row == Row::Scale && fixed_resolution(game, settings) {
                    // Greyed out, with no arrows: there's nothing to choose.
                    sdl.write(left, line, label, DIM);
                    sdl.write_right(line, "640 x 480", DIM);
                } else {
                    sdl.write(left, line, label, TEXT);
                    sdl.write_right(line, &value_text(game, *row, settings).unwrap_or_default(), VALUE);
                }
            }
            Row::Start => {
                let label = "Start game";
                let colour = if status.1 { GOOD } else { DIM };
                sdl.write((WIDTH - label.len() as f32 * CHARACTER) / 2.0, line, label, colour);
            }
            Row::Advanced | Row::Hotkeys | Row::Back | Row::Quit => {
                let label = match row {
                    Row::Advanced => "Advanced settings...",
                    Row::Hotkeys => "Hotkeys...",
                    Row::Back => "Back",
                    _ => "Quit",
                };
                sdl.write((WIDTH - label.len() as f32 * CHARACTER) / 2.0, line, label, TEXT);
            }
        }
    }
    // A warning takes the place of the two hint lines, which are the least needed.
    let lines = match warning {
        Some([first, second]) => [(first.as_str(), VALUE), (second.as_str(), VALUE)],
        None if all.get(selected) == Some(&Row::Patch) => {
            // The port never downloads it: the player does, from here.
            [("Pick or drop xa_r110.zip, from", DIM), (super::rtpatch::DOWNLOAD, VALUE)]
        }
        None => {
            let hint = if fixed_resolution(game, settings) {
                "Software draws 3D at 640 x 480"
            } else {
                "Drop a disc image or folder here"
            };
            let keys = if advanced { "Arrows/d-pad, Enter/A, Esc to go back" } else if !status.1 { message::PROBLEM_HINT } else { "Arrows/d-pad, Enter/A, Esc to quit" };
            [(hint, DIM), (keys, DIM)]
        }
    };
    for (index, (text, colour)) in lines.iter().enumerate() {
        sdl.write((WIDTH - text.len() as f32 * CHARACTER) / 2.0, HEIGHT - 26.0 + index as f32 * 12.0, text, *colour);
    }
    if !TAKING_PICTURE.load(std::sync::atomic::Ordering::Relaxed) {
        unsafe { (sdl.present)(sdl.renderer) };
    }
}

/// Set while `snapshot` draws, so the drawing stays in the renderer to be read.
static TAKING_PICTURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The `launcher:NAME` script step, for the README's picture of the launcher
/// (`release/launcher.png`): with a display (`./port recomp NAME "display
/// launcher:launcher"`), the launcher is drawn once and saved as NAME.png
/// beside the run's other pictures, and the scripted run goes on without it.
pub fn snapshot(game: &Game, settings: &Settings) {
    let Ok(script) = std::env::var("RECOMP_SCRIPT") else { return };
    let Some(name) = script.split_whitespace().find_map(|step| step.strip_prefix("launcher:")) else { return };
    let Some(sdl) = Sdl::open(game) else {
        println!("no window for the launcher's picture");
        return;
    };
    let all = rows(game, false, &settings.folder);
    let start = all.iter().position(|row| *row == Row::Start).unwrap_or(0);
    TAKING_PICTURE.store(true, std::sync::atomic::Ordering::Relaxed);
    draw(&sdl, game, settings, &folder_status(game, &settings.folder), &None, start, false);
    save_picture(&sdl, name);
    if let Some(text) = problem_text(game, &settings.folder) {
        println!("launcher message: {text}");
        message::draw(&sdl, game, "Game files", &message::lines(&text), 0, message::BACK, None);
        save_picture(&sdl, &format!("{name}-message"));
    }
    TAKING_PICTURE.store(false, std::sync::atomic::Ordering::Relaxed);
    hotkeys_picture(&sdl, game, name);
    sdl.close();
}

/// Saves what's drawn as NAME.png beside the run's other pictures.
fn save_picture(sdl: &Sdl, name: &str) {
    const PIXELFORMAT_RGB24: u32 = 0x1710_1803;
    unsafe {
        let read = (sdl.read_pixels)(sdl.renderer, std::ptr::null());
        let rgb = if read.is_null() { read } else { (sdl.convert_surface)(read, PIXELFORMAT_RGB24) };
        if !rgb.is_null() {
            let base = rgb as *const u8;
            let (width, height, pitch) = (*(base.add(8) as *const i32), *(base.add(12) as *const i32), *(base.add(16) as *const i32));
            let pixels = *(base.add(24) as *const *const u8);
            let mut rows = Vec::with_capacity((width * height * 3) as usize);
            for y in 0..height {
                rows.extend_from_slice(std::slice::from_raw_parts(pixels.add((y * pitch) as usize), (width * 3) as usize));
            }
            let out = std::env::var("RECOMP_OUT").unwrap_or_else(|_| ".".to_string());
            crate::host::script::write_png(&format!("{out}/{name}.png"), width as u32, height as u32, &rows);
            println!("launcher saved as {name}.png");
            (sdl.destroy_surface)(rgb);
        }
        if !read.is_null() {
            (sdl.destroy_surface)(read);
        }
    }
}

/// Whether the chosen renderer draws 3D at 640x480 whatever the resolution row says. Only Glide
/// is drawn by the runtime, at any size. The chosen resolution is kept for when Glide is chosen
/// again.
fn fixed_resolution(game: &Game, settings: &Settings) -> bool {
    game.renderers.get(settings.renderer).is_some_and(|(_, label)| label.eq_ignore_ascii_case("Software"))
}

/// The value a setting row shows on its right, between its arrows.
fn value_text(game: &Game, row: Row, settings: &Settings) -> Option<String> {
    let value = match row {
        Row::Scale if fixed_resolution(game, settings) => return None,
        Row::Scale => format!("{} x {}", 640 * settings.scale, 480 * settings.scale),
        Row::Display => (if settings.fullscreen { "Fullscreen" } else { "Window" }).to_string(),
        Row::Renderer => game.renderers.get(settings.renderer)?.1.to_string(),
        Row::Language => game.languages.get(settings.language)?.1.to_string(),
        Row::Switch(switch) => (if settings.switches[switch] { "On" } else { "Off" }).to_string(),
        Row::Mod(index) => (if settings.mods[index] { "On" } else { "Off" }).to_string(),
        Row::Files => (if settings.xdg { "Home (XDG)" } else { "Beside program" }).to_string(),
        Row::SkipLauncher => (if settings.skip_launcher { "On" } else { "Off" }).to_string(),
        _ => return None,
    };
    Some(format!("< {value} >"))
}

/// The step a click at `x` on a row means: down on its `<`, up on its `>`, and
/// otherwise what Enter does.
fn click_step(game: &Game, row: Row, settings: &Settings, x: f32) -> i32 {
    let right = WIDTH - MARGIN - 4.0;
    let Some(text) = value_text(game, row, settings) else { return 0 };
    let left = right - text.len() as f32 * CHARACTER;
    // A little wider than the arrow itself, which is one character.
    if (left - CHARACTER..left + 1.5 * CHARACTER).contains(&x) {
        -1
    } else if (right - 1.5 * CHARACTER..right + CHARACTER).contains(&x) {
        1
    } else {
        0
    }
}

/// Changes a setting by one step, or does what a button row does. Returns the
/// outcome when the launcher is done.
fn change(sdl: &Sdl, game: &Game, row: Row, step: i32, settings: &mut Settings, ready: bool) -> Option<bool> {
    note(&format!("pressed {row:?}, step {step}"));
    match row {
        Row::Folder => {
            let start = dialog_start(&settings.folder);
            unsafe { (sdl.pick_folder)(folder_picked, std::ptr::null_mut(), sdl.window, start.as_ptr(), false) };
        }
        // A file: the disc image, or any file of a game that's in a folder. The
        // patch row's file is told apart by what it holds, so it shares this.
        Row::File | Row::Patch => {
            let start = dialog_start(&settings.folder);
            unsafe { (sdl.pick_file)(folder_picked, std::ptr::null_mut(), sdl.window, std::ptr::null(), 0, start.as_ptr(), false) };
        }
        Row::Scale if fixed_resolution(game, settings) => {}
        Row::Scale => {
            let next = settings.scale as i32 + if step == 0 { 1 } else { step };
            settings.scale = if next > LAST_SCALE as i32 { FIRST_SCALE } else if next < FIRST_SCALE as i32 { LAST_SCALE } else { next as u32 };
        }
        Row::Display => settings.fullscreen = !settings.fullscreen,
        Row::Renderer => {
            // Past any the folder can't run, such as Glide on the German disc.
            let count = game.renderers.len() as i32;
            let step = if step == 0 { 1 } else { step };
            let mut next = settings.renderer as i32;
            for _ in 0..count {
                next = (next + step).rem_euclid(count);
                if loader::renderer_available(game, &settings.folder, next as usize) {
                    break;
                }
            }
            settings.renderer = next as usize;
            loader::choose_renderer(game, settings.renderer);
        }
        Row::Language => {
            let count = game.languages.len() as i32;
            settings.language = (settings.language as i32 + if step == 0 { 1 } else { step }).rem_euclid(count) as usize;
        }
        Row::Switch(index) => settings.switches[index] = !settings.switches[index],
        Row::Mod(index) => settings.mods[index] = !settings.mods[index],
        Row::Files => settings.xdg = !settings.xdg,
        Row::SkipLauncher if ready => settings.skip_launcher = !settings.skip_launcher,
        Row::Hotkeys if step == 0 => hotkey_page(sdl, game),
        Row::Start if step == 0 && ready => return Some(true),
        Row::Quit if step == 0 => return Some(false),
        _ => {}
    }
    None
}

/// The hotkey page's texts, each short enough for its line at full size
/// (`hotkey_texts_fit_the_screen`).
const HOTKEYS_ABOUT: [&str; 2] = ["The keys this port adds.", "Move one that clashes with the game."];
const HOTKEY_WAITING: &str = "Press a key or button";
const HOTKEY_WAITING_HINT: &str = "Press a key or button, Esc/B: cancel";
const HOTKEY_HINT: &str = "Enter: change  Del/X: none  Esc: back";

/// The "Hotkeys..." page: one row per key the port adds, then "Reset to defaults" and
/// "Back". Enter or a click on a row waits for the next key, which becomes that hotkey's;
/// Escape cancels the wait, or leaves the page. The keys are saved with the other settings
/// when the game starts.
fn hotkey_page(sdl: &Sdl, game: &Game) {
    let count = hotkeys::HOTKEYS.len() + 2;
    let (reset, back) = (count - 2, count - 1);
    let mut selected = 0;
    let mut waiting = false;
    let mut event = Event([0; 128]);
    loop {
        while unsafe { (sdl.poll)(&mut event) } {
            unsafe { (sdl.convert)(sdl.renderer, &mut event) };
            let kind = event.u32_at(0);
            if waiting {
                if kind == EVENT_KEY_DOWN {
                    let key = event.u32_at(28);
                    if key != KEY_ESCAPE {
                        hotkeys::set(selected, key);
                        note(&format!("hotkey {} set to {}", hotkeys::HOTKEYS[selected].name, hotkeys::display_name(key)));
                    }
                    waiting = false;
                } else if kind == EVENT_GAMEPAD_BUTTON_DOWN {
                    // B cancels, as it leaves every page; any other button becomes the hotkey.
                    let button = event.0[20];
                    if button != BUTTON_EAST {
                        hotkeys::set(selected, hotkeys::pad(button));
                        eprintln!("launcher: hotkey {} set to {}", hotkeys::HOTKEYS[selected].name, hotkeys::display_name(hotkeys::pad(button)));
                    }
                    waiting = false;
                } else if kind == EVENT_QUIT {
                    return;
                }
                continue;
            }
            // Delete, Backspace or X turns the chosen hotkey off: no key triggers it.
            let clear = match kind {
                EVENT_KEY_DOWN => matches!(event.u32_at(28), KEY_DELETE | KEY_BACKSPACE),
                EVENT_GAMEPAD_BUTTON_DOWN => event.0[20] == BUTTON_WEST,
                _ => false,
            };
            if clear && selected < reset {
                hotkeys::set(selected, hotkeys::NONE);
                note(&format!("hotkey {} turned off", hotkeys::HOTKEYS[selected].name));
                continue;
            }
            // (movement, press, leave)
            let action = match kind {
                EVENT_QUIT => return,
                EVENT_KEY_DOWN => match event.u32_at(28) {
                    KEY_UP => Some((-1, false, false)),
                    KEY_DOWN => Some((1, false, false)),
                    KEY_RETURN | KEY_SPACE => Some((0, true, false)),
                    KEY_ESCAPE => Some((0, false, true)),
                    _ => None,
                },
                EVENT_GAMEPAD_BUTTON_DOWN => match event.0[20] {
                    BUTTON_UP => Some((-1, false, false)),
                    BUTTON_DOWN => Some((1, false, false)),
                    BUTTON_SOUTH => Some((0, true, false)),
                    BUTTON_EAST | BUTTON_START => Some((0, false, true)),
                    _ => None,
                },
                EVENT_MOUSE_MOTION | EVENT_MOUSE_BUTTON_DOWN => {
                    let (x, y) = (event.f32_at(28), event.f32_at(32));
                    let hit = (0..count).find(|index| {
                        let (top, height) = place(*index, count, true);
                        (MARGIN..WIDTH - MARGIN).contains(&x) && (top..top + height).contains(&y)
                    });
                    hit.and_then(|index| {
                        selected = index;
                        (kind == EVENT_MOUSE_BUTTON_DOWN).then_some((0, true, false))
                    })
                }
                _ => None,
            };
            let Some((movement, press, leave)) = action else { continue };
            if leave || (press && selected == back) {
                return;
            }
            if movement != 0 {
                selected = (selected as i32 + movement).rem_euclid(count as i32) as usize;
            } else if press && selected == reset {
                hotkeys::reset();
                note("hotkeys reset");
            } else if press {
                waiting = true;
            }
        }
        draw_hotkeys(sdl, game, selected, waiting);
        unsafe { (sdl.present)(sdl.renderer) };
        unsafe { (sdl.delay)(FRAME_MILLISECONDS) };
    }
}

fn draw_hotkeys(sdl: &Sdl, game: &Game, selected: usize, waiting: bool) {
    let count = hotkeys::HOTKEYS.len() + 2;
    let reset = count - 2;
    unsafe {
        sdl.color(BACKGROUND);
        (sdl.clear)(sdl.renderer);
    }
    draw_frame(sdl);
    let title = game.title.to_uppercase();
    let rest = format!(" - RUST - {}", game.version);
    let left = (WIDTH - (title.len() + rest.len()) as f32 * CHARACTER) / 2.0;
    sdl.write(left, 12.0, &title, VALUE);
    sdl.write(left + title.len() as f32 * CHARACTER, 12.0, &rest, DIM);
    let left = MARGIN + 4.0;
    sdl.write(left, FOLDER_TOP + 4.0, "Hotkeys", TEXT);
    sdl.write(left, FOLDER_TOP + 17.0, HOTKEYS_ABOUT[0], DIM);
    sdl.write(left, FOLDER_TOP + 30.0, HOTKEYS_ABOUT[1], DIM);
    let keys = hotkeys::all();
    for index in 0..count {
        let (top, height) = place(index, count, true);
        let area = [MARGIN, top, WIDTH - 2.0 * MARGIN, height];
        sdl.rect(area, if index == selected { SELECTED } else { PANEL }, true);
        if index == selected {
            sdl.rect(area, BORDER, false);
            sdl.rect([MARGIN, top, 2.0, height], ACCENT, true);
        }
        let line = top + (height - CHARACTER) / 2.0;
        if index < reset {
            sdl.write(left, line, hotkeys::HOTKEYS[index].label, TEXT);
            let value = if waiting && index == selected { HOTKEY_WAITING.to_string() } else { hotkeys::display_name(keys[index]) };
            sdl.write_right(line, &value, VALUE);
        } else {
            let label = if index == reset { "Reset to defaults" } else { "Back" };
            sdl.write((WIDTH - label.len() as f32 * CHARACTER) / 2.0, line, label, TEXT);
        }
    }
    let hint = if waiting { HOTKEY_WAITING_HINT } else { HOTKEY_HINT };
    sdl.write((WIDTH - hint.len() as f32 * CHARACTER) / 2.0, HEIGHT - 20.0, hint, DIM);
}

/// The hotkey page waiting for a key, saved as NAME-hotkeys.png: its longest texts.
fn hotkeys_picture(sdl: &Sdl, game: &Game, name: &str) {
    TAKING_PICTURE.store(true, std::sync::atomic::Ordering::Relaxed);
    draw_hotkeys(sdl, game, 0, true);
    save_picture(sdl, &format!("{name}-hotkeys"));
    TAKING_PICTURE.store(false, std::sync::atomic::Ordering::Relaxed);
}

pub fn show(game: &Game, mut settings: Settings) -> Outcome {
    let gave_folder = std::env::args().skip(1).any(|argument| !argument.starts_with("--"));
    load(game, &mut settings, gave_folder);
    settings.renderer = loader::usable_renderer(game, &settings.folder, settings.renderer);
    loader::choose_renderer(game, settings.renderer);
    note_settings(game, &settings);
    note("opening the window");
    let Some(sdl) = Sdl::open(game) else {
        note(&format!("no window: {}", sdl_error()));
        return Outcome::Unavailable(settings);
    };
    note("window open, checking the game");
    let mut advanced = false;
    let mut all = rows(game, advanced, &settings.folder);
    let start_row = all.iter().position(|row| *row == Row::Start).unwrap_or(0);
    let mut status = folder_status(game, &settings.folder);
    note(&status.0);
    let mut warning = folder_warning(&settings.folder);
    // Why starting or patching failed, with the row's line for it, until other files are
    // picked.
    let mut failure: Option<(&str, String)> = None;
    // Start is ready to press, unless the folder needs choosing first.
    let mut selected = if status.1 { start_row } else { 0 };
    let mut event = Event([0; 128]);
    let finished = loop {
        let mut result = None;
        let mut show_problem = false;
        while unsafe { (sdl.poll)(&mut event) } {
            unsafe { (sdl.convert)(sdl.renderer, &mut event) };
            let action = match event.u32_at(0) {
                EVENT_QUIT => Some((None, 0, true)),
                EVENT_KEY_DOWN => match event.u32_at(28) {
                    KEY_UP => Some((Some(-1), 0, false)),
                    KEY_DOWN => Some((Some(1), 0, false)),
                    KEY_LEFT => Some((None, -1, false)),
                    KEY_RIGHT => Some((None, 1, false)),
                    KEY_RETURN | KEY_SPACE => Some((None, 0, false)),
                    KEY_ESCAPE => Some((None, 0, true)),
                    _ => None,
                },
                EVENT_GAMEPAD_ADDED => {
                    unsafe { (sdl.open_gamepad)(event.u32_at(16)) };
                    None
                }
                EVENT_GAMEPAD_BUTTON_DOWN => match event.0[20] {
                    BUTTON_UP => Some((Some(-1), 0, false)),
                    BUTTON_DOWN => Some((Some(1), 0, false)),
                    BUTTON_LEFT => Some((None, -1, false)),
                    BUTTON_RIGHT => Some((None, 1, false)),
                    BUTTON_SOUTH => Some((None, 0, false)),
                    BUTTON_START => {
                        advanced = false;
                        all = rows(game, advanced, &settings.folder);
                        selected = all.iter().position(|row| *row == Row::Start).unwrap_or(start_row);
                        Some((None, 0, false))
                    }
                    BUTTON_EAST => Some((None, 0, true)),
                    _ => None,
                },
                kind @ (EVENT_MOUSE_MOTION | EVENT_MOUSE_BUTTON_DOWN) => {
                    let (x, y) = (event.f32_at(28), event.f32_at(32));
                    let hit = (0..all.len()).find(|index| {
                        let (top, height) = place(*index, all.len(), advanced);
                        (MARGIN..WIDTH - MARGIN).contains(&x) && (top..top + height).contains(&y)
                    });
                    match hit {
                        Some(index) => {
                            selected = index;
                            (kind == EVENT_MOUSE_BUTTON_DOWN).then(|| (None, click_step(game, all[index], &settings, x), false))
                        }
                        None => None,
                    }
                }
                EVENT_DROP_FILE => {
                    take_drop(&event);
                    None
                }
                _ => None,
            };
            let Some((movement, step, quit)) = action else { continue };
            // Escape and B leave the advanced page before they leave the
            // launcher, and closing the window always quits.
            let closing = event.u32_at(0) == EVENT_QUIT;
            let leave = advanced && ((quit && !closing) || (step == 0 && movement.is_none() && all[selected] == Row::Back));
            let enter = !advanced && !quit && step == 0 && movement.is_none() && all[selected] == Row::Advanced;
            if leave || enter {
                advanced = enter;
                all = rows(game, advanced, &settings.folder);
                selected = if enter { 0 } else { all.iter().position(|row| *row == Row::Advanced).unwrap_or(0) };
                continue;
            }
            if quit {
                result = Some(false);
                break;
            }
            if let Some(movement) = movement {
                selected = (selected as i32 + movement).rem_euclid(all.len() as i32) as usize;
                continue;
            }
            let row = all[selected];
            // Start with files that can't be used says why.
            if row == Row::Start && step == 0 && !status.1 {
                show_problem = true;
                break;
            }
            let done = change(&sdl, game, row, step, &mut settings, status.1);
            // Where files are kept holds from the moment it's picked, not only from the
            // start: unpacking, copying and patching write there, and an unpacked disc is
            // looked for there. Saving takes it up.
            if row == Row::Files {
                save(game, &settings);
                // The folders couldn't be made: the row says what's so.
                settings.xdg = xdg_on();
                *PATCH_WANTED.lock().unwrap() = None;
                settings.renderer = loader::usable_renderer(game, &settings.folder, settings.renderer);
                loader::choose_renderer(game, settings.renderer);
                status = folder_status(game, &settings.folder);
                note(&status.0);
                failure = None;
                all = rows(game, advanced, &settings.folder);
                selected = all.iter().position(|row| *row == Row::Files).unwrap_or(0);
            }
            if let Some(done) = done {
                result = Some(done);
                break;
            }
            // Renderers that are programs of their own are versions of their own too.
            if all[selected] == Row::Renderer {
                status = folder_status(game, &settings.folder);
            }
        }
        if let Some(picked) = PICKED.lock().unwrap().take() {
            // The German 3dfx patch, picked or dropped, goes into the chosen game, and
            // Glide becomes the renderer. Anything else is a game to choose.
            note(&format!("picked {picked:?}"));
            let patch = super::rtpatch::patch_program(std::path::Path::new(&picked));
            failure = None;
            if let Some(patch) = patch {
                note("adding the 3dfx patch");
                status = add_patch(&sdl, game, &settings.folder, &patch);
                if !status.1 {
                    failure = Some((PATCH_FAILED, std::mem::replace(&mut status.0, PATCH_FAILED.to_string())));
                    note(failure.as_ref().map_or("", |(_, problem)| problem));
                }
                settings.renderer = 0;
            } else {
                status = choose_game(game, &mut settings, &picked);
            }
            note(&status.0);
            show_problem = !status.1;
            settings.renderer = loader::usable_renderer(game, &settings.folder, settings.renderer);
            loader::choose_renderer(game, settings.renderer);
            warning = folder_warning(&settings.folder);
            // The folder's row is on the first page.
            advanced = false;
            all = rows(game, advanced, &settings.folder);
            selected = if status.1 { all.iter().position(|row| *row == Row::Start).unwrap_or(0) } else { 0 };
        }
        // If unpacking a disc image fails the launcher stays, with the reason
        // where the folder's state is shown.
        if result == Some(true) {
            note("preparing the start");
            if let Err(problem) = prepare_start(game, &settings, &mut unpack_progress(&sdl, game)) {
                note(&problem);
                let title = if disc::is_image(std::path::Path::new(&settings.folder)) { message::UNPACK_FAILED } else { message::COPY_FAILED };
                status = (title.to_string(), false);
                failure = Some((title, problem));
                show_problem = true;
                selected = 0;
                result = None;
            }
        }
        if show_problem && result.is_none() {
            let told = match &failure {
                Some((title, problem)) => Some((*title, problem.clone())),
                None => problem_text(game, &settings.folder).map(|problem| ("Game files", problem)),
            };
            if let Some((title, text)) = told {
                if message::show(&sdl, game, title, &text) {
                    result = Some(false);
                }
            }
        }
        if let Some(done) = result {
            break done;
        }
        draw(&sdl, game, &settings, &status, &warning, selected, advanced);
        unsafe { (sdl.delay)(FRAME_MILLISECONDS) };
    };
    note(if finished { "closing to start the game" } else { "closing, the player quit" });
    note_settings(game, &settings);
    sdl.close();
    if finished {
        save(game, &settings);
        Outcome::Start(settings)
    } else {
        Outcome::Quit
    }
}

// Stands in for the program's folder, for each test's thread.
#[cfg(test)]
thread_local! {
    static TEST_PROGRAM_FOLDER: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
mod image_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_texts_fit_the_screen() {
        // A line centred, or from the left margin, stays inside the frame.
        for line in HOTKEYS_ABOUT.into_iter().chain([HOTKEY_WAITING_HINT, HOTKEY_HINT]) {
            assert!(line.len() as f32 * CHARACTER <= WIDTH - 2.0 * MARGIN, "{line:?}");
        }
        // A hotkey's name shares its row with the wait for its key.
        for hotkey in hotkeys::HOTKEYS.iter() {
            assert!(hotkey.label.len() + 1 + HOTKEY_WAITING.len() <= LONGEST_TEXT, "{}", hotkey.label);
        }
    }

    #[test]
    fn patch_texts_fit() {
        // The row's label and action, with a space between, and the hint line's address,
        // which has the whole width (user, 2026-11-20: the first label ran into the action).
        assert!(PATCH_LABEL.len() + 1 + PATCH_ACTION.len() <= LONGEST_TEXT);
        assert!(super::super::rtpatch::DOWNLOAD.len() as f32 * CHARACTER <= WIDTH);
    }

    #[test]
    fn window_fits_the_screen() {
        // 1024x768 with a taskbar: 640x480.
        assert_eq!(window_scale(Some((1024, 728))), 2);
        // With no taskbar, 960x720 and its title bar just fit.
        assert_eq!(window_scale(Some((1024, 768))), 3);
        assert_eq!(window_scale(Some((1920, 1040))), 4);
        assert_eq!(window_scale(Some((3840, 2100))), 4);
        assert_eq!(window_scale(Some((800, 560))), 2);
        assert_eq!(window_scale(Some((640, 400))), 1);
        assert_eq!(window_scale(None), FALLBACK_WINDOW_SCALE);
        assert_eq!(window_scale(Some((0, 0))), FALLBACK_WINDOW_SCALE);
    }
}
