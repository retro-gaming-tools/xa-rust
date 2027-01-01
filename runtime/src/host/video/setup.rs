//! The window over the running game that changes what the controller and the
//! joysticks do (user, 2026-12-25: "i would like to have such a windows for
//! both controller and joystick"). A hotkey opens it; the game waits meanwhile.
//!
//! The same list as on the launcher's *Controls* tab, all of it at once: the
//! first row switches between the two devices, the second puts the shown
//! device's back to their defaults, and then comes one row for each function. What a change means
//! is `host::joystick`'s (`Shown`). Like the menu in `menu`, it runs its own
//! loop.

use super::*;
use crate::host::{hotkeys, joystick};
use joystick::{Shown, FUNCTIONS};

const GLYPH: f32 = 8.0;
const TITLE: &str = "CONTROLS";
const TITLE_SCALE: f32 = 2.0;
const TITLE_TOP: f32 = 10.0;
const ROWS_TOP: f32 = 36.0;
const ROW: f32 = 13.0;
const HINT: f32 = 12.0;
const PANEL: [f32; 4] = [100.0, 8.0, 440.0, 464.0];
const HINTS: [&str; 2] = ["Enter/A: set    Left/Right: turn round", "Del/X: none     Esc/B: back to the game"];
const WAITING: &str = "Waiting...";
const GIVE_UP: &str = "Esc, or wait 5 seconds: cancel";

const KEY_RETURN: u32 = 13;
const KEY_ESCAPE: u32 = 27;
const KEY_SPACE: u32 = 32;
const KEY_BACKSPACE: u32 = 8;
const KEY_DELETE: u32 = 127;
const KEY_RIGHT: u32 = 0x4000_004f;
const KEY_LEFT: u32 = 0x4000_0050;
const KEY_DOWN: u32 = 0x4000_0051;
const KEY_UP: u32 = 0x4000_0052;
const KEY_KEYPAD_ENTER: u32 = 0x4000_0058;
const MOUSE_LEFT: u8 = 1;
const MOUSE_RIGHT: u8 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Row {
    Device,
    Function(usize),
    Reset,
}

/// Every row, from the top.
fn rows() -> Vec<Row> {
    [Row::Device, Row::Reset].into_iter().chain((0..FUNCTIONS.len()).map(Row::Function)).collect()
}

fn row_rect(index: usize) -> [f32; 4] {
    [PANEL[0] + 4.0, PANEL[1] + ROWS_TOP + index as f32 * ROW, PANEL[2] - 8.0, ROW]
}

fn row_at(x: f32, y: f32) -> Option<usize> {
    (0..rows().len()).find(|index| {
        let [left, top, width, height] = row_rect(*index);
        (left..left + width).contains(&x) && (top..top + height).contains(&y)
    })
}

/// What a key, a button or a click asks for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Press {
    Move(i32),
    /// Left or right.
    Side,
    Pick,
    Clear,
    Back,
}

fn press_of_key(key: u32) -> Option<Press> {
    Some(match key {
        KEY_UP => Press::Move(-1),
        KEY_DOWN => Press::Move(1),
        KEY_LEFT | KEY_RIGHT => Press::Side,
        KEY_RETURN | KEY_KEYPAD_ENTER | KEY_SPACE => Press::Pick,
        KEY_DELETE | KEY_BACKSPACE => Press::Clear,
        KEY_ESCAPE => Press::Back,
        _ => return None,
    })
}

fn press_of_button(button: u8) -> Option<Press> {
    Some(match button {
        gamepad::BUTTON_DPAD_UP => Press::Move(-1),
        gamepad::BUTTON_DPAD_DOWN => Press::Move(1),
        gamepad::BUTTON_DPAD_LEFT | gamepad::BUTTON_DPAD_RIGHT => Press::Side,
        gamepad::BUTTON_SOUTH => Press::Pick,
        gamepad::BUTTON_WEST => Press::Clear,
        gamepad::BUTTON_EAST | gamepad::BUTTON_START => Press::Back,
        _ => return None,
    })
}

/// The window's state, apart from the drawing.
struct Setup {
    shown: Shown,
    rows: Vec<Row>,
    selected: usize,
    done: bool,
}

impl Setup {
    fn new(shown: Shown) -> Setup {
        Setup { shown, rows: rows(), selected: 0, done: false }
    }

    fn press(&mut self, press: Press) {
        match (press, self.rows[self.selected]) {
            (Press::Move(step), _) => self.selected = (self.selected as i32 + step).rem_euclid(self.rows.len() as i32) as usize,
            (Press::Back, _) => self.done = true,
            (Press::Side | Press::Pick, Row::Device) => self.shown.switch(),
            (Press::Side, Row::Function(index)) => {
                self.shown.reverse(index);
            }
            (Press::Pick, Row::Function(index)) => {
                self.shown.wait_for(index);
            }
            (Press::Clear, Row::Function(index)) => self.shown.clear(index),
            (Press::Pick, Row::Reset) => self.shown.reset(),
            _ => {}
        }
    }

    /// Follows one of SDL's events. While a row waits, only its control and
    /// Escape count: every button may be the answer.
    fn event(&mut self, event: &Event) {
        let kind = event.u32_at(0);
        let (key, button) = (event.u32_at(28), event.0[20]);
        if self.shown.waiting() {
            if let Row::Function(index) = self.rows[self.selected] {
                if let Some(input) = self.shown.answer(index, &event.0) {
                    println!("controls: {} set to {}", FUNCTIONS[index].name, input.saved());
                }
            }
            if kind == EVENT_KEY_DOWN && key == KEY_ESCAPE {
                self.shown.give_up();
            }
            return;
        }
        let joystick = joystick::is_event(kind) && self.shown.owns_joystick(event.u32_at(16));
        self.shown.follow(&event.0);
        let opened_by = |pressed| hotkeys::action(pressed) == Some(hotkeys::CONTROLS);
        let press = match kind {
            EVENT_KEY_DOWN if event.0[37] == 0 && opened_by(key) => Some(Press::Back),
            EVENT_KEY_DOWN => press_of_key(key),
            EVENT_GAMEPAD_BUTTON_DOWN if opened_by(hotkeys::pad(button)) => Some(Press::Back),
            EVENT_GAMEPAD_BUTTON_DOWN => press_of_button(button),
            _ if joystick => joystick::as_gamepad_button(&event.0).and_then(press_of_button),
            EVENT_MOUSE_MOTION => {
                self.selected = row_at(event.f32_at(28), event.f32_at(32)).unwrap_or(self.selected);
                None
            }
            EVENT_MOUSE_BUTTON_DOWN if event.0[24] == MOUSE_RIGHT => Some(Press::Back),
            EVENT_MOUSE_BUTTON_DOWN if event.0[24] == MOUSE_LEFT => row_at(event.f32_at(28), event.f32_at(32)).map(|row| {
                self.selected = row;
                Press::Pick
            }),
            _ => None,
        };
        if let Some(press) = press {
            self.press(press);
        }
    }

    /// A row's label and what stands at its right.
    fn texts(&mut self, index: usize) -> (&'static str, String) {
        let waiting = index == self.selected && self.shown.waiting();
        match self.rows[index] {
            Row::Device => ("Device", format!("< {} >", self.shown.which.label())),
            Row::Function(function) if waiting => (FUNCTIONS[function].label, WAITING.to_string()),
            Row::Function(function) if self.shown.turns_round(function) => (FUNCTIONS[function].label, format!("< {} >", self.shown.text(function))),
            Row::Function(function) => (FUNCTIONS[function].label, self.shown.text(function)),
            Row::Reset => ("Reset to defaults", String::new()),
        }
    }

    /// The lines under the rows.
    fn hints(&mut self) -> [String; 3] {
        let function = match self.rows[self.selected] {
            Row::Function(function) => Some(function),
            _ => None,
        };
        match function.filter(|_| self.shown.waiting()) {
            Some(function) => [FUNCTIONS[function].prompt.to_string(), GIVE_UP.to_string(), self.shown.movement()],
            None => [self.shown.device_text(function), HINTS[0].to_string(), HINTS[1].to_string()],
        }
    }
}

/// The debug font has only ASCII, and a line holds only so much of a joystick's name.
fn printable(text: &str) -> CString {
    let longest = ((PANEL[2] - 20.0) / GLYPH) as usize;
    CString::new(text.chars().take(longest).map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' }).collect::<String>()).unwrap()
}

impl Video {
    fn draw_setup(&self, setup: &mut Setup) {
        unsafe {
            let r = self.renderer;
            if self.gl.is_some() {
                self.clear_overlay();
            } else {
                (self.set_color)(r, 0, 0, 0, 255);
                (self.render_clear)(r);
                (self.render_texture)(r, self.texture, std::ptr::null(), std::ptr::null());
            }
            (self.set_blend)(r, BLEND_ALPHA);
            (self.set_color)(r, 0, 0, 0, 110);
            let whole = [0.0, 0.0, WIDTH as f32, HEIGHT as f32];
            (self.fill_rect)(r, whole.as_ptr());
            (self.set_color)(r, 20, 24, 32, 235);
            (self.fill_rect)(r, PANEL.as_ptr());
            let [x, y, w, h] = PANEL;
            (self.set_color)(r, 150, 160, 180, 255);
            for (x1, y1, x2, y2) in [(x, y, x + w - 1.0, y), (x, y + h - 1.0, x + w - 1.0, y + h - 1.0), (x, y, x, y + h - 1.0), (x + w - 1.0, y, x + w - 1.0, y + h - 1.0)] {
                (self.draw_line)(r, x1, y1, x2, y2);
            }
            (self.set_color)(r, 255, 220, 120, 255);
            (self.set_scale)(r, TITLE_SCALE, TITLE_SCALE);
            let title_left = x + (w - TITLE.len() as f32 * GLYPH * TITLE_SCALE) / 2.0;
            (self.debug_text)(r, title_left / TITLE_SCALE, (y + TITLE_TOP) / TITLE_SCALE, printable(TITLE).as_ptr());
            (self.set_scale)(r, 1.0, 1.0);
            for index in 0..setup.rows.len() {
                let rect = row_rect(index);
                let text_y = rect[1] + ((ROW - GLYPH) / 2.0).floor();
                if index == setup.selected {
                    (self.set_color)(r, 230, 180, 70, 255);
                    (self.fill_rect)(r, rect.as_ptr());
                    (self.set_color)(r, 20, 20, 20, 255);
                } else {
                    (self.set_color)(r, 230, 230, 230, 255);
                }
                let (label, right) = setup.texts(index);
                let (label, right) = (printable(label), printable(&right));
                (self.debug_text)(r, rect[0] + 6.0, text_y, label.as_ptr());
                (self.debug_text)(r, rect[0] + rect[2] - 6.0 - right.as_bytes().len() as f32 * GLYPH, text_y, right.as_ptr());
            }
            let below = row_rect(setup.rows.len())[1] + 6.0;
            for (line, text) in setup.hints().iter().enumerate() {
                if line == 0 {
                    (self.set_color)(r, 255, 220, 120, 255);
                } else {
                    (self.set_color)(r, 150, 160, 180, 255);
                }
                (self.debug_text)(r, x + 10.0, below + line as f32 * HINT, printable(text).as_ptr());
            }
            (self.set_blend)(r, BLEND_NONE);
            if self.gl.is_none() {
                (self.render_present)(r);
            }
        }
    }
}

/// Shows the window until the player closes it, and keeps what was changed. A
/// scripted run with a display shows it once, for a picture.
pub(super) fn run(cpu: &mut Cpu) {
    if cpu.host.script.scripted {
        show_once(cpu);
        return;
    }
    let Some(mut video) = cpu.host.video.take() else { return };
    let mut setup = Setup::new(joystick::begin_change(cpu));
    unsafe {
        // The game draws its own pointer and hides the system's.
        (video.set_relative)(video.window, false);
        (video.show_cursor)();
    }
    video.relative = false;
    let (mut keys, mut mouse): (Vec<u32>, u32) = (Vec::new(), 0);
    // Releases of what was held when it opened, for the game.
    let mut later: Vec<Event> = Vec::new();
    while !setup.done {
        let mut event = Event([0; 128]);
        while !setup.done && unsafe { (video.poll_event)(&mut event) } {
            video.convert(&mut event);
            let key = event.u32_at(28);
            let button = 1u32 << (event.0[24] & 31);
            match event.u32_at(0) {
                EVENT_QUIT => std::process::exit(0),
                EVENT_GAMEPAD_ADDED if !setup.shown.owns_joystick(event.u32_at(16)) => unsafe {
                    (video.open_gamepad)(event.u32_at(16));
                },
                EVENT_KEY_DOWN if hotkeys::is_window_key(key) => {
                    cpu.host.video = Some(video);
                    handle_event(cpu, &event);
                    video = cpu.host.video.take().unwrap();
                    continue;
                }
                EVENT_KEY_DOWN if !keys.contains(&key) => keys.push(key),
                EVENT_KEY_UP => match keys.iter().position(|held| *held == key) {
                    Some(at) => {
                        keys.swap_remove(at);
                    }
                    None => later.push(Event(event.0)),
                },
                EVENT_MOUSE_BUTTON_DOWN => mouse |= button,
                EVENT_MOUSE_BUTTON_UP if mouse & button == 0 => later.push(Event(event.0)),
                EVENT_MOUSE_BUTTON_UP => mouse &= !button,
                _ => {}
            }
            setup.event(&event);
        }
        video.draw_setup(&mut setup);
        video.present_gl(Picture::Last, true);
        if !video.vsync {
            std::thread::sleep(REFRESH);
        }
        crate::host::audio::pump(cpu);
    }
    unsafe { (video.hide_cursor)() };
    if video.captured {
        // Hold the mouse in the window again, as before.
        unsafe { (video.set_relative)(video.window, true) };
        video.relative = true;
        video.remainder = (0.0, 0.0);
    }
    // The game's frame goes back on screen at its next swap or flip.
    video.shown_frame = None;
    cpu.host.video = Some(video);
    joystick::end_change(cpu, setup.shown);
    crate::host::launcher::save_controls(cpu.host.title);
    for event in &later {
        handle_event(cpu, event);
    }
}

fn show_once(cpu: &mut Cpu) {
    if cpu.host.video.is_none() {
        println!("controls: no window to show them in");
        return;
    }
    let mut setup = Setup::new(joystick::begin_change(cpu));
    if let Some(video) = cpu.host.video.as_mut() {
        video.draw_setup(&mut setup);
        video.present_gl(Picture::Last, true);
        video.shown_frame = None;
        if let Some((width, height, pixels)) = video.window_picture() {
            let name = format!("controls-{}.png", setup.shown.which.label().to_lowercase());
            let path = format!("{}/{name}", cpu.host.script.output);
            crate::host::script::write_png(&path, width, height, &pixels);
            println!("controls saved as {name}");
        }
    }
    joystick::end_change(cpu, setup.shown);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::joystick::Which;
    use recomp_input::devices::{made_up_event, EVENT_BUTTON_DOWN, EVENT_HAT};

    fn key(code: u32) -> Event {
        let mut event = Event([0; 128]);
        event.0[..4].copy_from_slice(&EVENT_KEY_DOWN.to_le_bytes());
        event.0[28..32].copy_from_slice(&code.to_le_bytes());
        event
    }

    fn pad(button: u8) -> Event {
        let mut event = Event([0; 128]);
        event.0[..4].copy_from_slice(&EVENT_GAMEPAD_BUTTON_DOWN.to_le_bytes());
        event.0[20] = button;
        event
    }

    fn select(setup: &mut Setup, function: usize) {
        setup.selected = setup.rows.iter().position(|row| *row == Row::Function(function)).unwrap();
    }

    #[test]
    fn everything_fits_the_window() {
        let rows = rows();
        assert_eq!(rows.len(), FUNCTIONS.len() + 2);
        let hints_end = row_rect(rows.len())[1] + 6.0 + 3.0 * HINT;
        assert!(hints_end <= PANEL[1] + PANEL[3], "{hints_end}");
        assert!(PANEL[1] + PANEL[3] <= HEIGHT as f32);
        let longest = ((PANEL[2] - 20.0) / GLYPH) as usize;
        for function in FUNCTIONS {
            assert!(function.label.len() + 1 + "< throttle (axis 4) + >".len() <= longest && function.prompt.len() <= longest, "{}", function.label);
        }
        assert!(HINTS.iter().chain([&GIVE_UP]).all(|line| line.len() <= longest));
        // Each row is found where it's drawn.
        for index in 0..rows.len() {
            let [left, top, width, height] = row_rect(index);
            assert_eq!(row_at(left + width / 2.0, top + height / 2.0), Some(index));
        }
        assert_eq!(row_at(5.0, 100.0), None);
    }

    #[test]
    fn a_controller_button_is_set_with_the_controller_alone() {
        let _turn = joystick::tests::take_turn();
        let mut setup = Setup::new(Shown::example());
        select(&mut setup, joystick::FIRE);
        setup.event(&pad(gamepad::BUTTON_SOUTH));
        assert!(setup.shown.waiting());
        assert_eq!(setup.texts(setup.selected).1, WAITING);
        // B is the answer here, and doesn't close the window.
        setup.event(&pad(gamepad::BUTTON_EAST));
        assert!(!setup.done && !setup.shown.waiting());
        assert_eq!(setup.texts(setup.selected).1, "B");
        setup.event(&pad(gamepad::BUTTON_WEST));
        assert_eq!(setup.texts(setup.selected).1, "None");
        setup.selected = setup.rows.iter().position(|row| *row == Row::Reset).unwrap();
        setup.event(&pad(gamepad::BUTTON_SOUTH));
        select(&mut setup, joystick::FIRE);
        assert_eq!(setup.texts(setup.selected).1, "A");
        setup.event(&pad(gamepad::BUTTON_EAST));
        assert!(setup.done);
    }

    #[test]
    fn a_joystick_and_the_keyboard_work_it_too() {
        let _turn = joystick::tests::take_turn();
        let mut setup = Setup::new(Shown::example());
        // The hat to the right on the first row shows the other device.
        setup.event(&Event(made_up_event(EVENT_HAT, 1, 0, 2.0)));
        assert_eq!(setup.shown.which, Which::Joystick);
        setup.event(&key(KEY_DOWN));
        assert_eq!(setup.rows[setup.selected], Row::Reset);
        setup.event(&key(KEY_DOWN));
        assert_eq!(setup.rows[setup.selected], Row::Function(joystick::FORWARD));
        setup.event(&key(KEY_LEFT));
        assert_eq!(setup.texts(setup.selected).1, "< stick y (axis 2) + >");
        // Escape gives up the wait first, then closes.
        select(&mut setup, joystick::FIRE);
        setup.event(&key(KEY_RETURN));
        setup.event(&key(KEY_ESCAPE));
        assert!(!setup.done && !setup.shown.waiting());
        setup.event(&Event(made_up_event(EVENT_BUTTON_DOWN, 1, 1, 1.0)));
        assert!(setup.done);
        // And the key that opened it closes it.
        let mut setup = Setup::new(Shown::example());
        setup.event(&key(hotkeys::HOTKEYS[hotkeys::CONTROLS].default));
        assert!(setup.done);
    }
}
