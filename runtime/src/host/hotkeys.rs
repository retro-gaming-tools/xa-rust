//! The keys the port adds over the game (frame counter, fullscreen and the like), which the
//! player can move in the launcher's "Hotkeys..." page when one clashes with a key the game
//! uses. The choices are kept in `settings.ini` as `hotkey.NAME=KEY`.
//!
//! Every runtime copy has this file. Only `HOTKEYS`, `MOVED` and the index constants differ:
//! they list the keys that port's runtime handles. The rest is the same everywhere.

use std::sync::Mutex;

/// A key of the port's, by the name it's saved under and the label the launcher shows.
pub struct Hotkey {
    pub name: &'static str,
    pub label: &'static str,
    /// An SDL keycode.
    pub default: u32,
    /// Whether the game gets the key as well, for a key the game binds itself (such as a
    /// quick load that a mod also counts).
    pub to_game: bool,
}

const KEY_F1: u32 = 0x4000_003a;
const fn f(number: u32) -> u32 {
    KEY_F1 + number - 1
}

pub const ANTI_ALIASING: usize = 0;
pub const VSYNC: usize = 1;
pub const STATS: usize = 2;
pub const FULLSCREEN: usize = 3;
/// The window that changes what the controller and joysticks do (`video::setup`).
pub const CONTROLS: usize = 4;
const KEY_HOME: u32 = 0x4000_004a;

// In the order of their default keys, which is the order of the launcher's rows (user,
// 2026-12-11: "order the rows in hotkeys by key"; `hotkeys_are_listed_in_key_order`).
pub const HOTKEYS: &[Hotkey] = &[
    // Not F6 and F7 as in other ports: the game changes its viewing range and ground details
    // with them. The manual (p. 24) has nothing on F3, and F9 only in network games.
    Hotkey { name: "anti_aliasing", label: "Anti-aliasing", default: f(3), to_game: false },
    Hotkey { name: "vsync", label: "VSync", default: f(9), to_game: false },
    Hotkey { name: "stats", label: "Frame counter", default: f(10), to_game: false },
    Hotkey { name: "fullscreen", label: "Fullscreen", default: f(11), to_game: false },
    // Every F key is taken, by the game or by the port. The game can bind Home, but its own
    // controls don't.
    Hotkey { name: "controls", label: "Controls", default: KEY_HOME, to_game: false },
];

/// Defaults of earlier versions that covered a key of the game. Every start saves all keys,
/// so an old `settings.ini` holds them without the player having chosen them: they count as
/// not set, and the hotkey gets its new default.
const MOVED: &[(usize, u32)] = &[(ANTI_ALIASING, f(6)), (VSYNC, f(7))];

/// Marks a key in `settings.ini` that is in `MOVED` but was chosen since. An earlier version
/// doesn't know the mark and takes its own default, which is that same key.
const CHOSEN_MARK: &str = "chosen:";

/// The key a line of `settings.ini` gives a hotkey; `None` leaves it as it is.
fn key_from_setting(index: usize, value: &str) -> Option<u32> {
    if let Some(chosen) = value.strip_prefix(CHOSEN_MARK) {
        return from_name(chosen);
    }
    from_name(value).filter(|key| !MOVED.contains(&(index, *key)))
}

/// What `settings.ini` keeps for a hotkey's key.
fn setting_value(index: usize, key: u32) -> String {
    let mark = if MOVED.contains(&(index, key)) { CHOSEN_MARK } else { "" };
    format!("{mark}{}", saved_name(key))
}

/// The keys chosen, one per hotkey; empty until something is loaded or chosen.
static CHOSEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The keys now, one per hotkey.
pub fn all() -> Vec<u32> {
    let chosen = CHOSEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if chosen.len() == HOTKEYS.len() { chosen.clone() } else { HOTKEYS.iter().map(|hotkey| hotkey.default).collect() }
}

fn store(keys: Vec<u32>) {
    *CHOSEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = keys;
}

/// The key for a hotkey now.
pub fn key(index: usize) -> u32 {
    all()[index]
}

/// A hotkey with no key: the player turned it off, and no key triggers it.
pub const NONE: u32 = 0;

/// A controller button as a hotkey's key: this bit plus SDL's gamepad button number. SDL
/// keycodes never set it (their own flag is 0x4000_0000), so keys and buttons share one list.
const PAD: u32 = 0x8000_0000;

/// A controller button (SDL's gamepad button number) as a hotkey's key.
pub const fn pad(button: u8) -> u32 {
    PAD | button as u32
}

/// Names of SDL's gamepad buttons, saved and shown (Xbox names).
const PAD_NAMES: &[&str] = &[
    "A", "B", "X", "Y", "Back", "Guide", "Start", "LS", "RS", "LB", "RB", "D-pad up", "D-pad down", "D-pad left", "D-pad right", "Misc",
    "Paddle 1", "Paddle 2", "Paddle 3", "Paddle 4", "Touchpad",
];

/// The name of one of SDL's gamepad buttons.
pub fn pad_button_name(button: u8) -> Option<&'static str> {
    PAD_NAMES.get(button as usize).copied()
}

fn pad_name(key: u32) -> Option<&'static str> {
    if key & PAD == 0 {
        return None;
    }
    PAD_NAMES.get((key & !PAD) as usize).copied()
}

/// The hotkey a key stands for, if any.
pub fn action(key: u32) -> Option<usize> {
    if key == NONE {
        return None; // SDL's unknown key, never a turned-off hotkey.
    }
    all().iter().position(|chosen| *chosen == key)
}

/// Whether a key is the frame counter's or the fullscreen key, which work in the port's own
/// windows too.
pub fn is_window_key(key: u32) -> bool {
    matches!(action(key), Some(STATS | FULLSCREEN))
}

/// Gives a hotkey a key, or `NONE` to turn it off. A hotkey that had that key takes this
/// one's old key, so no two share.
pub fn set(index: usize, key: u32) {
    let mut keys = all();
    if let Some(other) = keys.iter().position(|chosen| *chosen == key && key != NONE) {
        keys[other] = keys[index];
    }
    keys[index] = key;
    store(keys);
}

pub fn reset() {
    store(HOTKEYS.iter().map(|hotkey| hotkey.default).collect());
}

/// Reads one `settings.ini` line's key and value; true when it was a hotkey's.
pub fn read_setting(name: &str, value: &str) -> bool {
    let Some(name) = name.strip_prefix("hotkey.") else { return false };
    if let Some(index) = HOTKEYS.iter().position(|hotkey| hotkey.name == name) {
        if let Some(key) = key_from_setting(index, value.trim()) {
            set(index, key);
        }
    }
    true
}

/// The lines `settings.ini` keeps, one per hotkey.
pub fn setting_lines() -> String {
    HOTKEYS.iter().zip(all()).enumerate().map(|(index, (hotkey, key))| format!("hotkey.{}={}\n", hotkey.name, setting_value(index, key))).collect()
}

/// A key's name as saved: `none`, `pad:LB` for a controller button, `F10`, a letter or digit,
/// or the SDL keycode in hex.
fn saved_name(key: u32) -> String {
    if let Some(name) = pad_name(key) {
        return format!("pad:{name}");
    }
    match key {
        NONE => "none".to_string(),
        _ if (KEY_F1..KEY_F1 + 12).contains(&key) => format!("F{}", key - KEY_F1 + 1),
        _ if char::from_u32(key).is_some_and(|c| c.is_ascii_alphanumeric()) => (key as u8 as char).to_ascii_uppercase().to_string(),
        _ => format!("0x{key:x}"),
    }
}

fn from_name(text: &str) -> Option<u32> {
    if text.eq_ignore_ascii_case("none") || text.is_empty() {
        return Some(NONE);
    }
    if let Some(name) = text.strip_prefix("pad:") {
        return PAD_NAMES.iter().position(|known| known.eq_ignore_ascii_case(name)).map(|button| pad(button as u8));
    }
    if let Some(number) = text.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
        return Some(f(number));
    }
    if let Some(hex) = text.strip_prefix("0x") {
        return u32::from_str_radix(hex, 16).ok().filter(|key| *key != 0);
    }
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase() as u32),
        _ => None,
    }
}

/// A key's name for the launcher: SDL's, when it has one, else the saved name.
pub fn display_name(key: u32) -> String {
    if key == NONE {
        return "None".to_string();
    }
    if let Some(name) = pad_name(key) {
        return format!("Pad {name}");
    }
    let saved = saved_name(key);
    if !saved.starts_with("0x") {
        return saved;
    }
    unsafe {
        let library = crate::sys::open_sdl();
        if library.is_null() {
            return saved;
        }
        let name: unsafe extern "C" fn(u32) -> *const std::ffi::c_char = crate::host::video::symbol(library, "SDL_GetKeyName");
        let text = name(key);
        if text.is_null() {
            return saved;
        }
        let text = std::ffi::CStr::from_ptr(text).to_string_lossy().into_owned();
        if text.is_empty() { saved } else { text }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vsync_has_its_own_key() {
        assert_eq!((HOTKEYS[VSYNC].name, HOTKEYS[VSYNC].default), ("vsync", f(9)));
        assert_eq!(HOTKEYS.iter().filter(|hotkey| hotkey.default == f(9)).count(), 1);
    }

    #[test]
    fn anti_aliasing_has_its_own_key() {
        assert_eq!((HOTKEYS[ANTI_ALIASING].name, HOTKEYS[ANTI_ALIASING].default), ("anti_aliasing", f(3)));
        assert_eq!(HOTKEYS.iter().filter(|hotkey| hotkey.default == f(3)).count(), 1);
    }

    #[test]
    fn no_default_covers_a_key_of_the_game() {
        // The manual's list, p. 24, without the keys of network games.
        for number in [1, 2, 4, 5, 6, 7, 8, 12] {
            assert!(HOTKEYS.iter().all(|hotkey| hotkey.default != f(number)), "F{number}");
        }
    }

    #[test]
    fn an_old_default_in_the_settings_gives_way_to_the_new_one() {
        assert_eq!(key_from_setting(ANTI_ALIASING, "F6"), None);
        assert_eq!(key_from_setting(VSYNC, "F7"), None);
        // Keys the player chose stay, also those two when chosen since.
        assert_eq!(key_from_setting(VSYNC, "F6"), Some(f(6)));
        assert_eq!(key_from_setting(VSYNC, "none"), Some(NONE));
        assert_eq!(setting_value(VSYNC, f(7)), "chosen:F7");
        assert_eq!(key_from_setting(VSYNC, "chosen:F7"), Some(f(7)));
        assert_eq!(setting_value(VSYNC, f(9)), "F9");
        // An earlier version can't read the mark, and falls back to its default, F7.
        assert_eq!(from_name("chosen:F7"), None);
    }

    #[test]
    fn hotkeys_are_listed_in_key_order() {
        // The launcher's rows follow the table (user, 2026-12-11).
        let keys: Vec<u32> = HOTKEYS.iter().map(|hotkey| hotkey.default).collect();
        assert!(keys.windows(2).all(|pair| pair[0] < pair[1]), "{keys:?}");
    }

    #[test]
    fn names_read_back() {
        for key in [f(1), f(9), f(12), 'q' as u32, '7' as u32, 0x4000_0049] {
            assert_eq!(from_name(&saved_name(key)), Some(key));
        }
        assert_eq!(from_name("f10"), Some(f(10)));
        assert_eq!(from_name("F13"), None);
        assert_eq!(from_name("0x0"), None);
        assert_eq!(from_name("none"), Some(NONE));
        assert_eq!(from_name(""), Some(NONE));
        assert_eq!(saved_name(NONE), "none");
        for button in [0, 4, 9, 14, 20] {
            assert_eq!(from_name(&saved_name(pad(button))), Some(pad(button)));
        }
        assert_eq!(saved_name(pad(9)), "pad:LB");
        assert_eq!(from_name("pad:d-pad UP"), Some(pad(11)));
        assert_eq!(from_name("pad:Z"), None);
        assert_eq!(display_name(pad(4)), "Pad Back");
    }

    #[test]
    fn a_controller_button_is_a_hotkey() {
        reset();
        set(FULLSCREEN, pad(4));
        assert_eq!(action(pad(4)), Some(FULLSCREEN));
        assert_eq!(action(f(11)), None);
        assert!(setting_lines().contains("hotkey.fullscreen=pad:Back\n"));
        reset();
        assert!(read_setting("hotkey.stats", "pad:RS"));
        assert_eq!(action(pad(8)), Some(STATS));
        reset();
    }

    #[test]
    fn a_hotkey_can_be_turned_off() {
        reset();
        set(FULLSCREEN, NONE);
        set(STATS, NONE);
        // Both off: neither takes the other's key, and no key triggers them.
        assert_eq!((key(FULLSCREEN), key(STATS)), (NONE, NONE));
        assert_eq!(action(f(11)), None);
        assert_eq!(action(NONE), None);
        assert!(setting_lines().contains("hotkey.fullscreen=none\n"));
        assert!(read_setting("hotkey.fullscreen", "F11"));
        assert_eq!(action(f(11)), Some(FULLSCREEN));
        reset();
    }

    #[test]
    fn keys_never_share_and_save() {
        reset();
        // Giving the frame counter the fullscreen key swaps the two.
        set(STATS, f(11));
        assert_eq!((key(STATS), key(FULLSCREEN)), (f(11), f(10)));
        assert_eq!(action(f(10)), Some(FULLSCREEN));
        assert!(setting_lines().contains("hotkey.stats=F11\n"));
        assert!(read_setting("hotkey.stats", "F10"));
        assert!(!read_setting("scale", "2"));
        assert_eq!((key(STATS), key(FULLSCREEN)), (f(10), f(11)));
        reset();
    }
}
