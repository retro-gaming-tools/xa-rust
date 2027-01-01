//! A controller, working as a mouse. Strategy games like these have too many
//! buttons on screen to map to a controller's, so the left stick moves the
//! pointer, the right stick moves it slowly for small targets, and buttons or
//! triggers click. The game only ever sees mouse messages and keys.
//!
//! For a DOS program it's also a joystick on the PC's game port: two sticks
//! of two axes and four buttons, as a 4-button joystick of the time was. The
//! left stick is the first stick, the right stick the second, and A, B, X
//! and Y are the buttons. A program times each axis by counting its reads of
//! the port after writing to it, and the runtime answers each count as a
//! real stick would, so the program's own calibration works.

use crate::cpu::Cpu;
use std::time::Instant;

const WM_KEYDOWN: u32 = 0x100;
const WM_KEYUP: u32 = 0x101;
const WM_MOUSEMOVE: u32 = 0x200;
const WM_LBUTTONDOWN: u32 = 0x201;
const WM_LBUTTONUP: u32 = 0x202;
const WM_RBUTTONDOWN: u32 = 0x204;
const WM_RBUTTONUP: u32 = 0x205;
const MK_LBUTTON: u32 = 1;
const MK_RBUTTON: u32 = 2;

/// The game port's answer, in reads after a write: a centred stick's, and
/// how far a full tilt moves it either way. Reads run far faster than on a
/// PC of the time, so these are a period stick's counts, not its time.
const PORT_CENTRE: f32 = 500.0;
const PORT_SPAN: f32 = 400.0;
/// SDL's west and north buttons (X and Y on an Xbox pad).
pub const BUTTON_WEST: u8 = 2;
pub const BUTTON_NORTH: u8 = 3;
pub const AXIS_LEFT_TRIGGER: u8 = 4;
pub const AXIS_RIGHT_TRIGGER: u8 = 5;
const TRIGGER_PRESS: f32 = 0.5;
const TRIGGER_RELEASE: f32 = 0.3;
pub const BUTTON_SOUTH: u8 = 0;
pub const BUTTON_EAST: u8 = 1;
pub const BUTTON_START: u8 = 6;
pub const BUTTON_BACK: u8 = 4;
pub const BUTTON_LEFT_SHOULDER: u8 = 9;
pub const BUTTON_RIGHT_SHOULDER: u8 = 10;
/// Set 1 scan codes of Y and J (J is in the same place on a German keyboard).
const SCAN_Y: usize = 0x15;
const SCAN_J: usize = 0x24;
/// Scan codes of the digit keys the game looks around with (`VIEWLEFT=4`,
/// `VIEWRIGHT=6`, `VIEWUP=7`, `VIEWDOWN=1`, `VIEWFRONT=8` in `INIT.CFG`).
const SCAN_VIEW_DOWN: usize = 0x02;
const SCAN_VIEW_LEFT: usize = 0x05;
const SCAN_VIEW_RIGHT: usize = 0x07;
const SCAN_VIEW_UP: usize = 0x08;
const SCAN_VIEW_FRONT: usize = 0x09;
/// The bombs no joystick button reaches (`SMARTBOMB=SPACE`, `FREEZEBOMB=t`),
/// and F12, which ends a won mission ("PRESS F12 FOR NEXT MISSION").
const SCAN_SPACE: usize = 0x39;
const SCAN_T: usize = 0x14;
pub const SCAN_F12: usize = 0x58;
/// How long Back is held before it's F12, so a tap still answers "yes".
const BACK_HOLD_F12: f32 = 1.0;
/// How long a tapped key stays down, a few of the game's frames.
const TAP_MS: u64 = 60;
/// Whether the game asks in German ("J/N"), from its `LANGUAGE=` setting.
pub static GERMAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const BUTTON_DPAD_UP: u8 = 11;
pub const BUTTON_DPAD_DOWN: u8 = 12;
pub const BUTTON_DPAD_LEFT: u8 = 13;
pub const BUTTON_DPAD_RIGHT: u8 = 14;
const KEY_ESCAPE: u32 = 0x1b;
const KEY_LEFT: u32 = 0x25;
const KEY_UP: u32 = 0x26;
const KEY_RIGHT: u32 = 0x27;
const KEY_DOWN: u32 = 0x28;

const SCREEN_RIGHT: i32 = 639;
const SCREEN_BOTTOM: i32 = 479;
/// Worn sticks don't quite centre, so small readings count as none.
const DEAD_ZONE: f32 = 0.18;
/// Pixels a second at full tilt, for the left stick and the right stick.
const SPEEDS: [f32; 2] = [420.0, 90.0];
/// Longer gaps are a stall, which shouldn't throw the pointer across the screen.
const LONGEST_STEP: f32 = 0.1;

pub struct Pad {
    /// Each stick's x and y, from -1 to 1.
    pub sticks: [[f32; 2]; 2],
    /// Whether the left and right triggers are pressed.
    triggers: [bool; 2],
    last: Instant,
    /// Fractions of a pixel carried over, so slow movement still moves.
    leftover: [f32; 2],
    /// Mouse buttons the controller holds, as `MK_LBUTTON` and `MK_RBUTTON`.
    pub held: u32,
    /// The game port's buttons held: bit 0 is the first stick's first
    /// button, then its second, then the second stick's two.
    port_buttons: u32,
    /// Reads of the game port since the program last wrote to it.
    port_reads: u32,
    /// The game port's four axes, from -1 to 1: what the controller and the
    /// joysticks give the functions on them. And the main joystick's x and y,
    /// for the pointer (both from `joystick`).
    pub port_axes: [f32; 4],
    pub joystick_pointer: [f32; 2],
    /// When Back went down, while it's held, and whether that hold already
    /// sent F12.
    back_since: Option<Instant>,
    back_sent_f12: bool,
    /// A tapped key and when to let it go (`tap`).
    tapped: Option<(usize, Instant)>,
    /// The view key the D-pad holds in a mission, if any.
    view: Option<usize>,
    /// When the program last started timing the game port. Extreme Assault
    /// polls it every frame in a mission, and not in its menus.
    port_polled: Option<Instant>,
}

impl Default for Pad {
    fn default() -> Pad {
        Pad { sticks: [[0.0; 2]; 2], triggers: [false; 2], last: Instant::now(), leftover: [0.0; 2], held: 0, port_buttons: 0, port_reads: 0, port_axes: [0.0; 4], joystick_pointer: [0.0; 2], back_since: None, back_sent_f12: false, tapped: None, view: None, port_polled: None }
    }
}

/// Whether a controller or a joystick is connected as the game starts, which settles the port's layout of the
/// controls (`loader::settle_controls`). `--controller=on` or `off` says so instead. A scripted
/// run counts as having one, since its steps move the controller's sticks and buttons.
pub fn connected(arguments: &[String]) -> bool {
    match arguments.iter().find_map(|argument| argument.strip_prefix("--controller=")) {
        Some(word) if word.eq_ignore_ascii_case("on") => return true,
        Some(word) if word.eq_ignore_ascii_case("off") => return false,
        _ => {}
    }
    if crate::runlog::automated() {
        return true;
    }
    let found = unsafe { found_by_sdl() };
    println!("controller or joystick at the start: {}", if found { "yes" } else { "no" });
    found
}

/// Asks SDL, for up to `LOOK_FOR` when there is none, as Windows can name them a moment late.
unsafe fn found_by_sdl() -> bool {
    use super::video::symbol;
    const INIT_GAMEPAD: u32 = 0x2000;
    const LOOK_FOR: std::time::Duration = std::time::Duration::from_millis(300);
    let library = crate::sys::open_sdl();
    if library.is_null() {
        return false;
    }
    let init: unsafe extern "C" fn(u32) -> bool = symbol(library, "SDL_Init");
    let update: unsafe extern "C" fn() = symbol(library, "SDL_UpdateGamepads");
    let has_gamepad: unsafe extern "C" fn() -> bool = symbol(library, "SDL_HasGamepad");
    if !init(INIT_GAMEPAD) {
        return false;
    }
    let since = Instant::now();
    loop {
        update();
        if has_gamepad() || super::joystick::any_flies(&super::joystick::open_all()) {
            return true;
        }
        if since.elapsed() >= LOOK_FOR {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// A program's calibration for these counts, as `min@centre@max`.
pub fn port_calibration() -> String {
    format!("{}@{}@{}", (PORT_CENTRE - PORT_SPAN) as u32, PORT_CENTRE as u32, (PORT_CENTRE + PORT_SPAN) as u32)
}

/// A write to the game port starts timing the axes again.
pub fn game_port_write(cpu: &mut Cpu) {
    cpu.host.pad.port_reads = 0;
    cpu.host.pad.port_polled = Some(Instant::now());
}

/// A read of the game port: bits 0 to 3 stay set while each axis is still
/// timing, the first stick's x and y and then the second's, and bits 4 to 7
/// are its buttons, clear while held.
pub fn game_port_read(cpu: &mut Cpu) -> u32 {
    let pad = &mut cpu.host.pad;
    let reads = pad.port_reads as f32;
    pad.port_reads = pad.port_reads.saturating_add(1);
    let mut value = !(pad.port_buttons << 4) & 0xf0;
    for (bit, position) in pad.port_axes.into_iter().enumerate() {
        let count = PORT_CENTRE + position * PORT_SPAN;
        if reads < count {
            value |= 1 << bit;
        }
    }
    value
}

/// Past the dead zone, a squared curve gives fine control near the centre.
fn curve(value: f32) -> f32 {
    let beyond = ((value.abs() - DEAD_ZONE) / (1.0 - DEAD_ZONE)).clamp(0.0, 1.0);
    value.signum() * beyond * beyond
}

/// Records an axis, numbered as SDL does: left x and y, right x and y, then the
/// left and right triggers.
pub fn set_axis(cpu: &mut Cpu, axis: u8, value: f32) {
    if axis <= 3 {
        cpu.host.pad.sticks[(axis / 2) as usize][(axis % 2) as usize] = value;
    }
    if cpu.host.timers.dos {
        // What it does in a mission is the player's choice.
        super::joystick::controller_axis(cpu, axis, value);
        return;
    }
    match axis {
        AXIS_LEFT_TRIGGER => set_trigger(cpu, 0, BUTTON_EAST, value),
        AXIS_RIGHT_TRIGGER => set_trigger(cpu, 1, BUTTON_SOUTH, value),
        _ => {}
    }
}

/// Whether the program polls the joystick port, which Extreme Assault does
/// every frame in a mission and not in its menus.
pub(crate) fn flying(cpu: &Cpu) -> bool {
    cpu.host.pad.port_polled.is_some_and(|polled| polled.elapsed().as_secs_f32() < 0.5)
}

/// In a mission the D-pad picks the cockpit view: held left, right, up or
/// down it holds that view's key (the game's own keys 4, 6, 7 and 1), and
/// let go it taps 8, the view ahead (user, 2026-11-29: "move viewing around
/// to d-pad"). Returns false when it isn't a view, so menus keep the arrows.
fn dpad_view(cpu: &mut Cpu, button: u8, down: bool) -> bool {
    let key = match button {
        BUTTON_DPAD_UP => SCAN_VIEW_UP,
        BUTTON_DPAD_DOWN => SCAN_VIEW_DOWN,
        BUTTON_DPAD_LEFT => SCAN_VIEW_LEFT,
        BUTTON_DPAD_RIGHT => SCAN_VIEW_RIGHT,
        _ => return false,
    };
    let current = cpu.host.pad.view;
    if down {
        if !flying(cpu) {
            return false;
        }
        if let Some(held) = current {
            super::pc::key(cpu, held, false);
        }
        super::pc::key(cpu, key, true);
        cpu.host.pad.view = Some(key);
        return true;
    }
    if current != Some(key) {
        // Not the view held: an arrow from the menus, or an older press.
        return current.is_some() || flying(cpu);
    }
    super::pc::key(cpu, key, false);
    cpu.host.pad.view = None;
    if flying(cpu) {
        // Held a moment, so the game's once-a-frame look sees it (`advance`).
        tap(cpu, SCAN_VIEW_FRONT);
    }
    true
}

/// Answers "yes" to one of the game's questions: Y, or J in the German game.
pub(crate) fn tap_yes(cpu: &mut Cpu) {
    tap(cpu, if GERMAN.load(std::sync::atomic::Ordering::Relaxed) { SCAN_J } else { SCAN_Y });
}

/// Presses a key and lets it go a few frames later (`advance`): the game
/// looks at its key table once a frame, and a press and release one
/// interrupt apart (about a millisecond) fall between two looks.
fn tap(cpu: &mut Cpu, key: usize) {
    if let Some((held, _)) = cpu.host.pad.tapped.take() {
        super::pc::key(cpu, held, false);
    }
    super::pc::key(cpu, key, true);
    cpu.host.pad.tapped = Some((key, Instant::now() + std::time::Duration::from_millis(TAP_MS)));
}

/// Back held for a second is F12, which ends a won mission, alone and held
/// until Back is let go, as from the keyboard (user, 2026-11-29: holding
/// Back didn't end the mission while it also held Y, and only while the
/// game polled the joystick).
fn hold_back(cpu: &mut Cpu) {
    let pad = &mut cpu.host.pad;
    let held_long = pad.back_since.is_some_and(|since| since.elapsed().as_secs_f32() >= BACK_HOLD_F12);
    if held_long && !pad.back_sent_f12 {
        pad.back_sent_f12 = true;
        println!("controller: Back held, F12");
        super::pc::key(cpu, SCAN_F12, true);
    }
}

/// A trigger is a button with two thresholds, so a finger resting near one
/// doesn't click over and over.
fn set_trigger(cpu: &mut Cpu, index: usize, button: u8, value: f32) {
    let held = cpu.host.pad.triggers[index];
    let down = value >= if held { TRIGGER_RELEASE } else { TRIGGER_PRESS };
    if down != held {
        cpu.host.pad.triggers[index] = down;
        set_button(cpu, button, down);
    }
}

/// How far the sticks move the pointer in `elapsed` seconds, in pixels, x
/// and y: the left stick fast, the right one for fine aiming. Also the
/// port's message box (`video::dialog`) moves its drawn pointer by it.
pub(crate) fn pointer_motion(sticks: [[f32; 2]; 2], elapsed: f32) -> [f32; 2] {
    let elapsed = elapsed.min(LONGEST_STEP);
    [0, 1].map(|axis| (0..2).map(|stick| curve(sticks[stick][axis]) * SPEEDS[stick] * elapsed).sum())
}

/// Moves the pointer for the time since the last call.
pub fn advance(cpu: &mut Cpu) {
    if cpu.host.timers.dos {
        hold_back(cpu);
        if let Some((key, until)) = cpu.host.pad.tapped {
            if Instant::now() >= until {
                cpu.host.pad.tapped = None;
                super::pc::key(cpu, key, false);
            }
        }
    }
    let pad = &mut cpu.host.pad;
    let now = Instant::now();
    let elapsed = (now - pad.last).as_secs_f32().min(LONGEST_STEP);
    pad.last = now;
    let mut whole = [0i32; 2];
    // A joystick moves it as the left stick does.
    let mut sticks = pad.sticks;
    for axis in 0..2 {
        sticks[0][axis] = (sticks[0][axis] + pad.joystick_pointer[axis]).clamp(-1.0, 1.0);
    }
    let wanted = pointer_motion(sticks, elapsed);
    for axis in 0..2 {
        let total = pad.leftover[axis] + wanted[axis];
        whole[axis] = total.trunc() as i32;
        pad.leftover[axis] = total.fract();
    }
    if whole == [0, 0] {
        return;
    }
    let held = pad.held;
    let (x, y) = cpu.host.pointer;
    let (wanted_x, wanted_y) = (x as i32 + whole[0], y as i32 + whole[1]);
    let x = wanted_x.clamp(0, SCREEN_RIGHT) as u32;
    let y = wanted_y.clamp(0, SCREEN_BOTTOM) as u32;
    if cpu.host.timers.dos {
        // A DOS program keeps its own pointer, which may have started
        // elsewhere: it gets all the movement, as from a real mouse, and
        // stops at its own edges (as `video::handle_event` does for the mouse).
        super::dos::push_past_edge(cpu, wanted_x - x as i32, wanted_y - y as i32);
    }
    cpu.host.pointer = (x, y);
    cpu.host.post((WM_MOUSEMOVE, held, x | (y << 16)));
}

/// Handles a controller button going down or up. For a DOS program what it does
/// in a mission is the player's choice, and elsewhere the button's own job.
pub fn set_button(cpu: &mut Cpu, button: u8, down: bool) {
    if cpu.host.timers.dos {
        super::joystick::controller_button(cpu, button, down);
    } else {
        press_button(cpu, button, down);
    }
}

/// A button's own job: a click, an arrow or Escape, and in a mission the game
/// port's button, a view or a bomb.
pub(crate) fn press_button(cpu: &mut Cpu, button: u8, down: bool) {
    let dos = cpu.host.timers.dos;
    if dos {
        match button {
            // The bombs no joystick button reaches: LB the smart bomb, RB the
            // freeze bomb (user, 2026-11-29: "add weapons to rb and lb").
            BUTTON_LEFT_SHOULDER => {
                super::pc::key(cpu, SCAN_SPACE, down);
                return;
            }
            BUTTON_RIGHT_SHOULDER => {
                super::pc::key(cpu, SCAN_T, down);
                return;
            }
            // Back answers "yes" to the game's questions, such as whether to
            // quit (Start is Escape, which asks it, and B or Start again says
            // no): Y in the English game, J in the German one. Neither key
            // is bound in flight. It's tapped when Back is let go within a
            // second; held longer, Back is F12 instead (`hold_back`).
            BUTTON_BACK => {
                if !down && cpu.host.pad.back_sent_f12 {
                    super::pc::key(cpu, SCAN_F12, false);
                } else if !down && cpu.host.pad.back_since.is_some() {
                    tap_yes(cpu);
                }
                let pad = &mut cpu.host.pad;
                pad.back_since = if down { Some(Instant::now()) } else { None };
                pad.back_sent_f12 = false;
                return;
            }
            _ if dpad_view(cpu, button, down) => return,
            _ => {}
        }
    }
    // Back (Select, View) opens the game's menu, where Windows had a menu bar.
    if button == BUTTON_BACK {
        if !down {
            cpu.host.menu_wanted = true;
        }
        return;
    }
    if dos {
        // The game port's buttons; A and B click as well, below.
        let bit = match button {
            BUTTON_SOUTH => 1,
            BUTTON_EAST => 2,
            BUTTON_WEST => 4,
            BUTTON_NORTH => 8,
            _ => 0,
        };
        let pad = &mut cpu.host.pad;
        pad.port_buttons = if down { pad.port_buttons | bit } else { pad.port_buttons & !bit };
    }
    let (x, y) = cpu.host.pointer;
    let position = x | (y << 16);
    let mouse = |pressed, released, flag| (if down { pressed } else { released }, flag);
    let click = match button {
        BUTTON_SOUTH => Some(mouse(WM_LBUTTONDOWN, WM_LBUTTONUP, MK_LBUTTON)),
        BUTTON_EAST => Some(mouse(WM_RBUTTONDOWN, WM_RBUTTONUP, MK_RBUTTON)),
        _ => None,
    };
    if let Some((message, flag)) = click {
        let pad = &mut cpu.host.pad;
        pad.held = if down { pad.held | flag } else { pad.held & !flag };
        let held = pad.held;
        cpu.host.post((message, held, position));
        if dos {
            // A DOS program's mouse handler hears it, as from the mouse.
            super::dos::mouse_button_state(cpu, held);
        }
        return;
    }
    let key = match button {
        BUTTON_START => KEY_ESCAPE,
        BUTTON_DPAD_UP => KEY_UP,
        BUTTON_DPAD_DOWN => KEY_DOWN,
        BUTTON_DPAD_LEFT => KEY_LEFT,
        BUTTON_DPAD_RIGHT => KEY_RIGHT,
        _ => return,
    };
    if dos {
        // A DOS program reads scan codes from its keyboard interrupt.
        if let Some(code) = super::dinput::code_of_virtual_key(key) {
            super::pc::key(cpu, code, down);
        }
        return;
    }
    cpu.host.post((if down { WM_KEYDOWN } else { WM_KEYUP }, key, 0));
}
