//! What the controller, flight sticks, throttles and pedals do. The shared crate
//! `recomp-input` follows them and knows which control is given to what; this file has the game's
//! functions (`FUNCTIONS`, the rows of the launcher's *Controls* tab) and what
//! each one does in the game.
//!
//! The four ways to move go to the game port's four axes (`Pad::port_axes`).
//! Everything else presses what `INIT.CFG` has for that function: one of the
//! game port's buttons, or a key. In the menus the controller's buttons always do
//! the same (`gamepad::press_button`).

use super::gamepad;
use crate::cpu::Cpu;
use crate::sys;
use recomp_input::bindings::Takes;
use recomp_input::devices::is_joystick_event;
use recomp_input::{axis_name, calibrate, Measure, Ranges, Stage};
use recomp_input::{Bindings, Capture, Change, Control, Description, Device, Direction, Function, Input, Joysticks, Kind, Preset, Role};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const fn axis(name: &'static str, label: &'static str, prompt: &'static str, with_lever: Option<Preset>, without_lever: Option<Preset>, on_gamepad: Option<Preset>) -> Function {
    Function { name, label, takes: Takes::Axis, prompt, with_lever, without_lever, on_gamepad }
}

const fn press(name: &'static str, label: &'static str, with_lever: Option<Preset>, without_lever: Option<Preset>, on_gamepad: Option<Preset>) -> Function {
    Function { name, label, takes: Takes::Press, prompt: "Press a button, trigger or hat", with_lever, without_lever, on_gamepad }
}

const fn button(number: u8) -> Option<Preset> {
    Preset::on(Role::Button(number))
}

const fn pad(number: u8) -> Option<Preset> {
    Preset::on(Role::PadButton(number))
}

const fn hat(direction: Direction) -> Option<Preset> {
    Preset::on(Role::Hat(direction))
}

pub const FORWARD: usize = 0;
pub const TURN: usize = 1;
pub const STRAFE: usize = 2;
pub const STRAFE_LEFT: usize = 3;
pub const STRAFE_RIGHT: usize = 4;
pub const HEIGHT: usize = 5;
pub const CLIMB: usize = 6;
pub const SINK: usize = 7;
pub const FIRE: usize = 8;
pub const TARGET: usize = 10;
pub const LOOK_LEFT: usize = 16;
pub const LOOK_RIGHT: usize = 17;
pub const LOOK_UP: usize = 18;
pub const LOOK_DOWN: usize = 19;
pub const MENU: usize = 24;
pub const YES: usize = 25;
pub const NEXT_MISSION: usize = 26;

/// What the game can do. The stick flies forward and back (user, 2026-12-31),
/// and a throttle's lever climbs and sinks, forward to climb. The disc's own file
/// for a Thrustmaster stick and throttle (`JOYSTICK/TQS&FLCS`) has the two the
/// other way round. Without a lever, the hat climbs and sinks. The
/// controller's are the layout it had before it could be changed.
pub const FUNCTIONS: &[Function] = &[
    axis("forward", "Forward and back", "Move it forward or back, and hold it", Preset::reversed(Role::StickY), Preset::reversed(Role::StickY), Preset::reversed(Role::PadAxis(1))),
    axis("turn", "Turn", "Push or twist it left or right, and hold it", Preset::on(Role::StickX), Preset::on(Role::StickX), Preset::on(Role::PadAxis(2))),
    axis("strafe", "Strafe", "Push or twist it left or right, and hold it", Preset::on(Role::Twist), Preset::on(Role::Twist), Preset::on(Role::PadAxis(0))),
    press("strafe_left", "Strafe left", None, None, None),
    press("strafe_right", "Strafe right", None, None, None),
    axis("height", "Height", "Move it forward or back, and hold it", Preset::reversed(Role::Lever), None, None),
    press("climb", "Climb", None, hat(Direction::Up), Preset::on(Role::PadTrigger(1))),
    press("sink", "Sink", None, hat(Direction::Down), Preset::on(Role::PadTrigger(0))),
    press("fire", "Fire", button(0), button(0), pad(gamepad::BUTTON_SOUTH)),
    press("rocket", "Rocket", button(1), button(1), pad(gamepad::BUTTON_WEST)),
    press("target", "Select target", button(2), button(2), pad(gamepad::BUTTON_EAST)),
    press("target_2", "Select target, key 2", None, None, None),
    press("weapon", "Change weapon", button(3), button(3), pad(gamepad::BUTTON_NORTH)),
    press("smart_bomb", "Smart bomb", button(4), button(4), pad(gamepad::BUTTON_LEFT_SHOULDER)),
    press("freeze_bomb", "Freeze bomb", button(5), button(5), pad(gamepad::BUTTON_RIGHT_SHOULDER)),
    press("radar_zoom", "Radar zoom", button(6), button(6), None),
    press("look_left", "Look left", hat(Direction::Left), hat(Direction::Left), pad(gamepad::BUTTON_DPAD_LEFT)),
    press("look_right", "Look right", hat(Direction::Right), hat(Direction::Right), pad(gamepad::BUTTON_DPAD_RIGHT)),
    press("look_up", "Look up", hat(Direction::Up), None, pad(gamepad::BUTTON_DPAD_UP)),
    press("look_down", "Look down", hat(Direction::Down), None, pad(gamepad::BUTTON_DPAD_DOWN)),
    press("look_back", "Look back", None, None, None),
    press("outside", "Outside view", button(7), button(7), None),
    press("cockpit", "Cockpit on and off", None, None, None),
    press("displays", "Displays on and off", None, None, None),
    press("menu", "Menu (Escape)", button(8), button(8), pad(gamepad::BUTTON_START)),
    press("yes", "Answer yes", button(9), button(9), pad(gamepad::BUTTON_BACK)),
    press("next_mission", "Next mission (F12)", button(10), button(10), None),
];

/// The function's line in `INIT.CFG`, for those that have one, and what the port
/// writes or the disc has there, for when the line can't be read.
fn game_binding(index: usize) -> Option<(&'static str, &'static str)> {
    Some(match FUNCTIONS[index].name {
        "fire" => ("SHOOT", "JY1BTA"),
        "rocket" => ("ROCKET", "JY2BTA"),
        "target" => ("SELECTENEMY1", "JY1BTB"),
        "target_2" => ("SELECTENEMY2", "TAB"),
        "weapon" => ("CHANGEWEAPON", "JY2BTB"),
        "smart_bomb" => ("SMARTBOMB", "SPACE"),
        "freeze_bomb" => ("FREEZEBOMB", "t"),
        "radar_zoom" => ("RADARZOOM", "r"),
        "look_back" => ("VIEWBACK", "2"),
        "outside" => ("INTERNEXTERN", "0"),
        "cockpit" => ("VIRTUALCOCKPIT", "9"),
        "displays" => ("HUD", "3"),
        _ => return None,
    })
}

/// What pressing a function's button does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Press {
    /// As this button of a controller: in the menus it clicks or is an arrow, too.
    Pad(u8),
    /// A key of the keyboard, by its scan code (0x80 more for an extended key).
    Key(usize),
    /// A key pressed and let go: Y, or J in the German game.
    Yes,
    /// Nothing by itself: an axis reads it (`axes`), or nothing is known for it.
    Nothing,
}

/// The game's names for keys in `INIT.CFG`, from the table in its program
/// (`TAB` to `MSBUTR`); any other key is its character. A letter stands where
/// the game's language has it: Y and Z change places in the German one.
fn press_named(name: &str, german: bool) -> Option<Press> {
    const LETTERS: [(&str, usize); 3] = [("qwertyuiop", 0x10), ("asdfghjkl", 0x1e), ("zxcvbnm", 0x2c)];
    let key = match name {
        "JY1BTA" => return Some(Press::Pad(gamepad::BUTTON_SOUTH)),
        "JY1BTB" => return Some(Press::Pad(gamepad::BUTTON_EAST)),
        "JY2BTA" => return Some(Press::Pad(gamepad::BUTTON_WEST)),
        "JY2BTB" => return Some(Press::Pad(gamepad::BUTTON_NORTH)),
        "TAB" => 0x0f,
        "BS" => 0x0e,
        "RETURN" => 0x1c,
        "SPACE" => 0x39,
        "LSHIFT" => 0x2a,
        "RSHIFT" => 0x36,
        "STRG" => 0x1d,
        "ALT" => 0x38,
        "HOME" => 0xc7,
        "UP" => 0xc8,
        "PGUP" => 0xc9,
        "LEFT" => 0xcb,
        "RIGHT" => 0xcd,
        "END" => 0xcf,
        "DOWN" => 0xd0,
        "PGDN" => 0xd1,
        "INS" => 0xd2,
        "DEL" => 0xd3,
        "0" => 0x0b,
        "," => 0x33,
        "." => 0x34,
        _ => {
            let mut characters = name.chars();
            let (letter, None) = (characters.next()?.to_ascii_lowercase(), characters.next()) else { return None };
            let letter = match letter {
                'y' if german => 'z',
                'z' if german => 'y',
                other => other,
            };
            if let Some(digit) = letter.to_digit(10) {
                return Some(Press::Key(digit as usize + 1));
            }
            LETTERS.iter().find_map(|(row, first)| Some(first + row.find(letter)?))?
        }
    };
    Some(Press::Key(key))
}

/// What each function's button does in the game, from `INIT.CFG` as the game
/// reads it at its start (`loader::settle_controls`).
static PRESSES: Mutex<Vec<Press>> = Mutex::new(Vec::new());

fn presses_from(config: &str, german: bool) -> Vec<Press> {
    (0..FUNCTIONS.len())
        .map(|index| match index {
            LOOK_LEFT => Press::Pad(gamepad::BUTTON_DPAD_LEFT),
            LOOK_RIGHT => Press::Pad(gamepad::BUTTON_DPAD_RIGHT),
            LOOK_UP => Press::Pad(gamepad::BUTTON_DPAD_UP),
            LOOK_DOWN => Press::Pad(gamepad::BUTTON_DPAD_DOWN),
            MENU => Press::Pad(gamepad::BUTTON_START),
            YES => Press::Yes,
            NEXT_MISSION => Press::Key(gamepad::SCAN_F12),
            _ => {
                let Some((line, usual)) = game_binding(index) else { return Press::Nothing };
                let named = config.lines().find_map(|text| {
                    let (name, value) = text.split_once('=')?;
                    name.trim().eq_ignore_ascii_case(line).then(|| value.trim().strip_prefix("KEY@"))?
                });
                named.and_then(|name| press_named(name, german)).or_else(|| press_named(usual, german)).unwrap_or(Press::Nothing)
            }
        })
        .collect()
}

pub fn read_game_bindings(config: &str, german: bool) {
    *PRESSES.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = presses_from(config, german);
}

/// The two things that can be set up, each with choices of its own; both work
/// at once.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Which {
    #[default]
    Controller,
    Joystick,
}

impl Which {
    pub const ALL: [Which; 2] = [Which::Controller, Which::Joystick];

    pub fn label(self) -> &'static str {
        match self {
            Which::Controller => "Controller",
            Which::Joystick => "Joystick",
        }
    }
}

/// The player's choices, for the launcher and the game.
static BINDINGS: Mutex<Option<[Bindings; 2]>> = Mutex::new(None);
const SETTINGS: [&str; 2] = ["controller.", "joystick."];

pub fn with_bindings<T>(which: Which, work: impl FnOnce(&mut Bindings) -> T) -> T {
    let mut bindings = BINDINGS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    work(&mut bindings.get_or_insert_with(|| SETTINGS.map(|setting| Bindings::new(setting, FUNCTIONS)))[which as usize])
}

/// What the player had measured of the joysticks (the launcher's *Calibrate*
/// row), by `Device::key`, for the launcher and the game.
static MEASURED: Mutex<BTreeMap<String, Ranges>> = Mutex::new(BTreeMap::new());
const CALIBRATION: &str = "calibration.";

fn with_measured<T>(work: impl FnOnce(&mut BTreeMap<String, Ranges>) -> T) -> T {
    work(&mut MEASURED.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

/// Gives the joysticks what was measured of them.
fn give_measured(joysticks: &mut Joysticks) {
    with_measured(|measured| joysticks.calibrate(|key| measured.get(key).cloned().unwrap_or_default()));
}

/// Whether a `settings.ini` line is one of `setting_lines`.
pub fn is_setting(line: &str) -> bool {
    SETTINGS.iter().chain([&CALIBRATION]).any(|setting| line.trim_start().starts_with(setting))
}

/// Reads one `settings.ini` line's key and value; true when it was a control's.
pub fn read_setting(name: &str, value: &str) -> bool {
    if let Some(device) = name.strip_prefix(CALIBRATION) {
        with_measured(|measured| measured.insert(device.to_string(), calibrate::from_saved(value)));
        return true;
    }
    Which::ALL.into_iter().any(|which| with_bindings(which, |bindings| bindings.read_setting(name, value)))
}

pub fn setting_lines() -> String {
    let controls = Which::ALL.into_iter().map(|which| with_bindings(which, |bindings| bindings.setting_lines()));
    let line = |(device, ranges): (&String, &Ranges)| Some(calibrate::saved(ranges)).filter(|saved| !saved.is_empty()).map(|saved| format!("{CALIBRATION}{device}={saved}\n"));
    controls.chain([with_measured(|measured| measured.iter().filter_map(line).collect())]).collect()
}

/// The joysticks of SDL, once its gamepad part has been started.
pub fn open_all() -> Joysticks {
    unsafe {
        let library = sys::open_sdl();
        if library.is_null() { Joysticks::default() } else { Joysticks::open(library, sys::symbol) }
    }
}

/// Whether SDL knows a gamepad now.
fn gamepad_there() -> bool {
    unsafe {
        let library = sys::open_sdl();
        if library.is_null() {
            return false;
        }
        let has_gamepad: unsafe extern "C" fn() -> bool = super::video::symbol(library, "SDL_HasGamepad");
        has_gamepad()
    }
}

/// Whether one of these joysticks flies the game: one of a known kind, or any
/// other that the player gave something to.
pub fn any_flies(joysticks: &Joysticks) -> bool {
    let known = joysticks.devices().iter().any(|device| device.kind != Kind::Other);
    known || with_bindings(Which::Joystick, |bindings| bindings.inputs(joysticks)).iter().flatten().any(|input| joysticks.device_of(input).is_some())
}

/// The controller or the joysticks as the game runs.
#[derive(Default)]
struct Source {
    devices: Joysticks,
    /// What each function is on, worked out when a joystick comes or goes and
    /// when the player changes something. Empty until then.
    inputs: Vec<Option<Input>>,
    /// What each function's button pressed, while it's held.
    held: Vec<Option<Press>>,
}

impl Source {
    /// A function's value now: -1 to 1 for an axis, 0 to 1 for a button.
    fn value(&self, index: usize) -> f32 {
        self.inputs.get(index).and_then(|input| input.as_ref()).map_or(0.0, |input| self.devices.value(input))
    }

    /// The game port's four axes: turning, forward and back, strafing and height.
    /// The game flies forward, strafes right and climbs on a low count, so those
    /// three are turned round.
    fn axes(&self) -> [f32; 4] {
        let strafe = self.value(STRAFE) + self.value(STRAFE_RIGHT) - self.value(STRAFE_LEFT);
        let height = self.value(HEIGHT) + self.value(CLIMB) - self.value(SINK);
        [self.value(TURN), -self.value(FORWARD), -strafe, -height]
    }
}

pub struct State {
    controller: Source,
    joystick: Source,
    /// The controller's buttons that went down outside a mission, by SDL's
    /// number: there they click and are arrows, whatever they do in one, and
    /// that is what letting go ends.
    menu_buttons: u32,
}

impl Default for State {
    fn default() -> State {
        State { controller: Source { devices: Joysticks::gamepad(), ..Source::default() }, joystick: Source::default(), menu_buttons: 0 }
    }
}

impl State {
    fn source(&self, which: Which) -> &Source {
        match which {
            Which::Controller => &self.controller,
            Which::Joystick => &self.joystick,
        }
    }

    fn source_mut(&mut self, which: Which) -> &mut Source {
        match which {
            Which::Controller => &mut self.controller,
            Which::Joystick => &mut self.joystick,
        }
    }
}

/// Opens the joysticks as the game's window opens. Not in scripted runs, whose
/// steps make their own: one on the desk mustn't fly a test.
pub fn start(cpu: &mut Cpu) {
    if crate::runlog::automated() {
        return;
    }
    cpu.host.joystick.joystick.devices = open_all();
    for device in cpu.host.joystick.joystick.devices.devices() {
        println!("{}", described(device));
    }
    settle(cpu, Which::Joystick);
}

/// A device in the log.
fn described(device: &Device) -> String {
    format!("joystick: {:?} ({:?}, {} axes, {} buttons{}, {})", device.name, device.kind, device.axis_count(), device.button_count(), if device.has_hat() { ", hat" } else { "" }, device.key)
}

/// Whether SDL's device is a joystick here, and so none of the gamepads.
pub fn owns(cpu: &Cpu, id: u32) -> bool {
    cpu.host.joystick.joystick.devices.owns(id)
}

pub fn is_event(kind: u32) -> bool {
    is_joystick_event(kind)
}

/// Follows one of SDL's joystick events.
pub fn handle(cpu: &mut Cpu, event: &[u8; 128]) {
    match cpu.host.joystick.joystick.devices.event(event) {
        None => return,
        Some(Change::Added(index)) => {
            println!("{}", described(&cpu.host.joystick.joystick.devices.devices()[index]));
            settle(cpu, Which::Joystick);
            crate::loader::controller_connected(cpu);
        }
        Some(Change::Removed) => {
            println!("joystick: one was taken away");
            settle(cpu, Which::Joystick);
        }
        Some(_) => {}
    }
    update(cpu, Which::Joystick);
}

/// Goes on with time alone: an axis whose sensor jumps is followed a little
/// later, and may have said nothing more by then.
pub fn tick(cpu: &mut Cpu) {
    if cpu.host.joystick.joystick.devices.settling() {
        update(cpu, Which::Joystick);
    }
}

/// An axis or a trigger of the controller moved, numbered as SDL does.
pub fn controller_axis(cpu: &mut Cpu, axis: u8, value: f32) {
    cpu.host.joystick.controller.devices.move_gamepad_axis(axis, value);
    update(cpu, Which::Controller);
}

/// A button of the controller went down or up. In a mission it does what the
/// player gave it; elsewhere it always does the same, so that the menus can be
/// used whatever was chosen.
pub fn controller_button(cpu: &mut Cpu, button: u8, down: bool) {
    let bit = 1 << (button & 31);
    let in_menus = !gamepad::flying(cpu);
    let state = &mut cpu.host.joystick;
    state.controller.devices.press_gamepad_button(button, down);
    if down && in_menus {
        state.menu_buttons |= bit;
        crate::loader::button_pressed(cpu);
        gamepad::press_button(cpu, button, true);
    } else if !down && state.menu_buttons & bit != 0 {
        state.menu_buttons &= !bit;
        gamepad::press_button(cpu, button, false);
    }
    update(cpu, Which::Controller);
}

/// The controller was taken away: nothing stays held.
pub fn controller_removed(cpu: &mut Cpu) {
    cpu.host.pad.sticks = [[0.0; 2]; 2];
    cpu.host.joystick.controller.devices.let_go();
    release_menu_buttons(cpu);
    update(cpu, Which::Controller);
}

fn release_menu_buttons(cpu: &mut Cpu) {
    let held = std::mem::take(&mut cpu.host.joystick.menu_buttons);
    for button in (0..32).filter(|button| held >> button & 1 != 0) {
        gamepad::press_button(cpu, button, false);
    }
}

/// Works out again what every function is on.
fn settle(cpu: &mut Cpu, which: Which) {
    let source = cpu.host.joystick.source_mut(which);
    if which == Which::Joystick {
        give_measured(&mut source.devices);
    }
    source.inputs = with_bindings(which, |bindings| bindings.inputs(&source.devices));
    source.held.resize(FUNCTIONS.len(), None);
}

/// A button is down past the first, and up again below the second, so that a
/// trigger half pulled doesn't fire over and over.
const PRESSED: f32 = 0.5;
const LET_GO: f32 = 0.3;

/// Hands on what the controller or the joysticks read now: the axes, the
/// pointer, and every button that went down or up.
fn update(cpu: &mut Cpu, which: Which) {
    if cpu.host.joystick.source(which).inputs.is_empty() {
        settle(cpu, which);
    }
    let (controller, joystick) = (cpu.host.joystick.controller.axes(), cpu.host.joystick.joystick.axes());
    cpu.host.pad.port_axes = [0, 1, 2, 3].map(|axis| (controller[axis].clamp(-1.0, 1.0) + joystick[axis].clamp(-1.0, 1.0)).clamp(-1.0, 1.0));
    cpu.host.pad.joystick_pointer = cpu.host.joystick.joystick.devices.stick();
    for index in (0..FUNCTIONS.len()).filter(|index| FUNCTIONS[*index].takes == Takes::Press) {
        let source = cpu.host.joystick.source(which);
        let (value, held) = (source.value(index), source.held[index]);
        match held {
            None if value > PRESSED && may_press(cpu, which, index) => {
                let press = press_now(cpu, which, index);
                cpu.host.joystick.source_mut(which).held[index] = Some(press);
                apply(cpu, press, true);
            }
            Some(press) if value < LET_GO => {
                cpu.host.joystick.source_mut(which).held[index] = None;
                apply(cpu, press, false);
            }
            _ => {}
        }
    }
}

/// Whether a function's button that is down counts as pressed now. The
/// controller's do nothing of their own in the menus, nor do those that went
/// down there and are still held in the mission (`controller_button`).
fn may_press(cpu: &Cpu, which: Which, index: usize) -> bool {
    let state = &cpu.host.joystick;
    which == Which::Joystick
        || gamepad::flying(cpu)
            && !matches!(state.controller.inputs[index], Some(Input { control: Control::Button(button), .. }) if state.menu_buttons >> (button & 31) & 1 != 0)
}

/// What a function's button does as it goes down.
fn press_now(cpu: &Cpu, which: Which, index: usize) -> Press {
    let flying = gamepad::flying(cpu);
    if which == Which::Controller && index == YES {
        // Held for a second it's F12 too, wherever it was put.
        return Press::Pad(gamepad::BUTTON_BACK);
    }
    match index {
        // In the menus a joystick's trigger clicks and its hat is the arrow
        // keys, whatever they do in a mission.
        FIRE if !flying => Press::Pad(gamepad::BUTTON_SOUTH),
        TARGET if !flying => Press::Pad(gamepad::BUTTON_EAST),
        CLIMB if !flying => Press::Pad(gamepad::BUTTON_DPAD_UP),
        SINK if !flying => Press::Pad(gamepad::BUTTON_DPAD_DOWN),
        STRAFE_LEFT if !flying => Press::Pad(gamepad::BUTTON_DPAD_LEFT),
        STRAFE_RIGHT if !flying => Press::Pad(gamepad::BUTTON_DPAD_RIGHT),
        _ => {
            let presses = PRESSES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            // Without `INIT.CFG` read, as in tests, the usual bindings.
            presses.get(index).copied().unwrap_or_else(|| presses_from("", false)[index])
        }
    }
}

fn apply(cpu: &mut Cpu, press: Press, down: bool) {
    if down {
        crate::loader::button_pressed(cpu);
    }
    match press {
        Press::Pad(button) => gamepad::press_button(cpu, button, down),
        Press::Key(code) => super::pc::key(cpu, code, down),
        Press::Yes if down => gamepad::tap_yes(cpu),
        Press::Yes | Press::Nothing => {}
    }
}

/// Hands the controller and the joysticks to the window that changes what they
/// do. The game sees everything let go meanwhile.
pub fn begin_change(cpu: &mut Cpu) -> Shown {
    release_menu_buttons(cpu);
    for which in Which::ALL {
        let held = std::mem::take(&mut cpu.host.joystick.source_mut(which).held);
        for press in held.into_iter().flatten() {
            apply(cpu, press, false);
        }
    }
    cpu.host.pad.port_axes = [0.0; 4];
    cpu.host.pad.joystick_pointer = [0.0; 2];
    let joysticks = std::mem::take(&mut cpu.host.joystick.joystick.devices);
    let controller = std::mem::take(&mut cpu.host.joystick.controller.devices);
    Shown::of(joysticks, controller, gamepad_there())
}

/// Takes them back, with what was chosen. A button still held, such as the one
/// that closed the window, does nothing until it's let go.
pub fn end_change(cpu: &mut Cpu, shown: Shown) {
    for (axis, value) in (0..4).filter_map(|axis| Some((axis, shown.controller.devices().first()?.axis(axis as u8).unwrap_or(0.0)))) {
        cpu.host.pad.sticks[axis / 2][axis % 2] = value;
    }
    cpu.host.joystick.joystick.devices = shown.joysticks;
    cpu.host.joystick.controller.devices = shown.controller;
    for which in Which::ALL {
        settle(cpu, which);
        let source = cpu.host.joystick.source_mut(which);
        for index in 0..FUNCTIONS.len() {
            source.held[index] = (source.value(index) >= LET_GO).then_some(Press::Nothing);
        }
    }
    for which in Which::ALL {
        update(cpu, which);
    }
}

/// A script's `joy-add:KIND,AXES,BUTTONS,HATS`: a made-up joystick, the first with id 1.
pub fn script_add(cpu: &mut Cpu, value: &str) {
    let mut parts = value.split(',');
    let kind = match parts.next() {
        Some("throttle") => Kind::Throttle,
        Some("pedals") => Kind::Pedals,
        Some("other") => Kind::Other,
        _ => Kind::Stick,
    };
    let mut count = || parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    let (axes, buttons, hats) = (count(), count(), count());
    let devices = &mut cpu.host.joystick.joystick.devices;
    let id = devices.devices().len() as u32 + 1;
    let index = devices.add(example(id, kind, axes, buttons, hats));
    println!("{}", described(&devices.devices()[index]));
    settle(cpu, Which::Joystick);
    update(cpu, Which::Joystick);
}

fn example(id: u32, kind: Kind, axes: usize, buttons: usize, hats: usize) -> Description {
    Description { id, guid: format!("test-{kind:?}").to_lowercase(), name: format!("Test {kind:?}"), kind, axes, buttons, hats }
}

/// A script's `joy-axis:ID,NUMBER,VALUE`, `joy-button:ID,NUMBER,DOWN` and
/// `joy-hat:ID,NUMBER,BITS` (1 up, 2 right, 4 down, 8 left), numbered from 0.
/// They go through the same code as a real joystick's.
pub fn script_move(cpu: &mut Cpu, step: &str, value: &str) {
    use recomp_input::devices::{made_up_event, EVENT_AXIS, EVENT_BUTTON_DOWN, EVENT_BUTTON_UP, EVENT_HAT};
    let mut parts = value.split(',');
    let id = parts.next().and_then(|part| part.parse().ok()).unwrap_or(1);
    let number = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
    let amount: f32 = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0.0);
    let kind = match step {
        "joy-axis" => EVENT_AXIS,
        "joy-hat" => EVENT_HAT,
        _ if amount != 0.0 => EVENT_BUTTON_DOWN,
        _ => EVENT_BUTTON_UP,
    };
    println!("{step} {value}");
    handle(cpu, &made_up_event(kind, id, number, amount));
}

/// A script's `bind:NAME=INPUT`, a line as `settings.ini` has it with `_` for
/// each space, such as `bind:joystick.turn=test-stick:_axis_3`: changes a
/// control as the window in the game does, while it runs.
pub fn script_bind(cpu: &mut Cpu, line: &str) {
    let line = line.replace(":_", ": ");
    let Some((name, value)) = line.split_once('=') else { return };
    let shown = begin_change(cpu);
    // Only the input has spaces: a function's name has `_` of its own.
    let known = read_setting(name, &value.replace('_', " "));
    end_change(cpu, shown);
    println!("bind {line}{}", if known { "" } else { ": no such control" });
}

/// The footer's word for a control on a joystick that isn't there.
pub const NOT_CONNECTED: &str = "The joystick for this isn't connected";
pub const NO_JOYSTICK: &str = "No joystick found";
/// The *Calibrate* row's lines under the footer: before, while the axes are
/// moved, and after the player let go.
pub const CALIBRATE_HINTS: [[&str; 2]; 3] = [
    ["If it doesn't reach its ends, or moves by itself", "Enter: measure its axes   Del: undo"],
    ["Move each axis to both ends, hold each 1 second", "Then Enter or trigger   Esc: cancel"],
    ["Now let go of it and don't touch it", "Esc: cancel"],
];
const NO_CONTROLLER: &str = "No controller found";
/// How long a row waits for its control. Every button of a controller can be
/// the answer, so none is left to give up with.
const WAIT: Duration = Duration::from_secs(5);

/// The controller's axes and triggers as the player knows them.
const PAD_AXES: [&str; 4] = ["left stick x", "left stick y", "right stick x", "right stick y"];
const PAD_TRIGGERS: [&str; 2] = ["LT", "RT"];

/// The controller and the joysticks as the launcher and the game's window show
/// them, one at a time, and the wait for a control.
#[derive(Default)]
pub struct Shown {
    pub which: Which,
    joysticks: Joysticks,
    controller: Joysticks,
    controller_there: bool,
    capture: Option<Wait>,
    measure: Option<Measure>,
}

/// A row's wait for its control.
struct Wait {
    /// The function's place in `FUNCTIONS`.
    index: usize,
    capture: Capture,
    since: Instant,
}

impl Shown {
    fn of(mut joysticks: Joysticks, controller: Joysticks, controller_there: bool) -> Shown {
        give_measured(&mut joysticks);
        // The one that needs setting up more often first.
        let which = if joysticks.devices().is_empty() { Which::Controller } else { Which::Joystick };
        Shown { which, joysticks, controller, controller_there, capture: None, measure: None }
    }

    /// For the launcher, once SDL's gamepad part has been started.
    pub fn open() -> Shown {
        Shown::of(open_all(), Joysticks::gamepad(), gamepad_there())
    }

    /// For the README's picture and tests: a controller, and a stick with a
    /// twist, a lever and a hat.
    pub fn example() -> Shown {
        let mut joysticks = Joysticks::default();
        joysticks.add(Description { name: "Flight stick".to_string(), ..example(1, Kind::Stick, 4, 16, 1) });
        Shown { which: Which::Controller, ..Shown::of(joysticks, Joysticks::gamepad(), true) }
    }

    fn devices(&self) -> &Joysticks {
        match self.which {
            Which::Controller => &self.controller,
            Which::Joystick => &self.joysticks,
        }
    }

    pub fn owns_joystick(&self, id: u32) -> bool {
        self.joysticks.owns(id)
    }

    /// Shows the other of the two.
    pub fn switch(&mut self) {
        self.capture = None;
        self.which = if self.which == Which::Controller { Which::Joystick } else { Which::Controller };
    }

    /// What a function is on.
    pub fn input(&self, index: usize) -> Option<Input> {
        with_bindings(self.which, |bindings| bindings.inputs(self.devices())).swap_remove(index)
    }

    /// The function's control, for its row.
    pub fn text(&self, index: usize) -> String {
        let Some(input) = self.input(index) else { return "None".to_string() };
        let name = match input.control {
            Control::Axis(axis) if self.which == Which::Joystick => self.joysticks.device_of(&input).map_or_else(|| input.control.name(), |device| axis_name(device, axis)),
            _ if self.which == Which::Joystick => input.control.name(),
            Control::Axis(axis) => PAD_AXES.get(axis as usize).map_or_else(|| input.control.name(), |name| name.to_string()),
            Control::Trigger(trigger) => PAD_TRIGGERS.get(trigger as usize).map_or_else(|| input.control.name(), |name| name.to_string()),
            Control::Button(button) => super::hotkeys::pad_button_name(button).map_or_else(|| input.control.name(), |name| name.to_string()),
            Control::Hat(..) => input.control.name(),
        };
        // Which end of an axis is forward, right or up: SDL's lower one or its upper one.
        let end = match input.control {
            Control::Axis(_) if input.reversed => " -",
            Control::Axis(_) => " +",
            _ => "",
        };
        format!("{name}{end}")
    }

    /// Whether a function is on an axis, which left and right turn round.
    pub fn turns_round(&self, index: usize) -> bool {
        FUNCTIONS[index].takes == Takes::Axis && self.input(index).is_some()
    }

    /// The name of the joystick a function is on, that it isn't connected, or what is.
    pub fn device_text(&self, index: Option<usize>) -> String {
        if self.which == Which::Controller {
            return if self.controller_there { "Controls in a mission; the menus stay the same" } else { NO_CONTROLLER }.to_string();
        }
        let of_input = index.and_then(|index| self.input(index));
        match (of_input, self.joysticks.devices()) {
            (Some(input), _) => self.joysticks.device_of(&input).map_or(NOT_CONNECTED.to_string(), |device| device.name.clone()),
            (None, []) => NO_JOYSTICK.to_string(),
            (None, [one]) => one.name.clone(),
            (None, many) => format!("{} joysticks connected", many.len()),
        }
    }

    /// Starts to wait for a function's control. False without a device to take it from.
    pub fn wait_for(&mut self, index: usize) -> bool {
        let there = if self.which == Which::Controller { self.controller_there } else { !self.joysticks.devices().is_empty() };
        self.capture = there.then(|| Wait { index, capture: Capture::new(FUNCTIONS[index].takes, self.devices()), since: Instant::now() });
        there
    }

    /// Whether the wait goes on. It ends once an axis was moved, or by itself after a while.
    pub fn waiting(&mut self) -> bool {
        self.settle(Instant::now());
        self.capture.take_if(|wait| wait.since.elapsed() >= WAIT && !wait.capture.moving());
        self.capture.is_some()
    }

    /// Gives a function the axis that was moved for it, once that's clear.
    fn settle(&mut self, now: Instant) {
        let Some(wait) = &self.capture else { return };
        let Some(mut input) = wait.capture.settled(self.devices(), now) else { return };
        input.reversed = FUNCTIONS[wait.index].usually_reversed();
        // The movement too: it tells whether the right axis was taken.
        crate::runlog::line(&format!("controls: {} set to {} (moved: {})", FUNCTIONS[wait.index].name, input.saved(), wait.capture.movement()));
        let index = wait.index;
        with_bindings(self.which, |bindings| bindings.set(index, input));
        self.capture = None;
    }

    /// How far each axis is during the wait, for the window to show.
    pub fn movement(&self) -> String {
        self.capture.as_ref().map_or_else(String::new, |wait| wait.capture.movement())
    }

    pub fn give_up(&mut self) {
        self.capture = None;
        self.measure = None;
    }

    /// Starts to measure the joysticks. False when there is none.
    pub fn calibrate(&mut self) -> bool {
        self.capture = None;
        self.measure = (!self.joysticks.devices().is_empty()).then(|| self.joysticks.measure(Instant::now()));
        self.measure.is_some()
    }

    /// The player has moved every axis. Not before one was: the key that
    /// started it may still be held.
    pub fn all_moved(&mut self) {
        if let Some(measure) = self.measure.as_mut().filter(|measure| measure.progress().0 > 0) {
            measure.ends_done(Instant::now());
        }
    }

    /// Whether the measuring goes on. When it's over, what was found is taken up;
    /// an axis that wasn't moved keeps what it had.
    pub fn measuring(&mut self) -> bool {
        self.measure_at(Instant::now())
    }

    fn measure_at(&mut self, now: Instant) -> bool {
        let Some(measure) = &mut self.measure else { return false };
        measure.tick(now);
        if measure.stage() != Stage::Done {
            return true;
        }
        for (index, device) in self.joysticks.devices().iter().enumerate() {
            let found = measure.ranges(index, |axis| recomp_input::bindings::returns_to_middle(device, axis));
            crate::runlog::line(&format!("joystick: {:?} measured: {}", device.name, calibrate::saved(&found)));
            with_measured(|measured| {
                let known = measured.entry(device.key.clone()).or_default();
                known.resize(known.len().max(found.len()), None);
                for (known, found) in known.iter_mut().zip(found) {
                    *known = found.or(*known);
                }
            });
        }
        self.measure = None;
        give_measured(&mut self.joysticks);
        false
    }

    /// Forgets what was measured of the joysticks connected.
    pub fn forget_measured(&mut self) {
        for device in self.joysticks.devices() {
            with_measured(|measured| measured.remove(&device.key));
        }
        give_measured(&mut self.joysticks);
    }

    /// The *Calibrate* row's value.
    pub fn calibration_text(&self) -> String {
        match &self.measure {
            Some(measure) if measure.stage() == Stage::Ends => {
                let (moved, all) = measure.progress();
                format!("{moved} of {all} axes")
            }
            Some(_) => "Let go".to_string(),
            None if self.joysticks.devices().is_empty() => "No joystick".to_string(),
            None if self.joysticks.devices().iter().any(Device::is_calibrated) => "Done".to_string(),
            None => "Off".to_string(),
        }
    }

    /// The lines for it under the launcher's footer.
    pub fn calibration_hints(&self) -> [&'static str; 2] {
        match &self.measure {
            Some(measure) if measure.stage() == Stage::Ends => CALIBRATE_HINTS[1],
            Some(_) => CALIBRATE_HINTS[2],
            None if self.joysticks.devices().is_empty() => [NO_JOYSTICK, ""],
            None => CALIBRATE_HINTS[0],
        }
    }

    /// Follows one of SDL's events, a joystick's or a gamepad's.
    pub fn follow(&mut self, event: &[u8; 128]) -> Option<(Which, Change)> {
        const GAMEPAD_ADDED: u32 = 0x653;
        const GAMEPAD_REMOVED: u32 = 0x654;
        let word = |at: usize| u32::from_le_bytes([event[at], event[at + 1], event[at + 2], event[at + 3]]);
        match word(0) {
            kind if is_event(kind) => {
                let change = self.joysticks.event(event)?;
                match (change, &mut self.measure) {
                    (Change::Added(_) | Change::Removed, measure) => {
                        // The devices' places have changed.
                        *measure = None;
                        give_measured(&mut self.joysticks);
                    }
                    (_, Some(measure)) => self.joysticks.measure_change(measure, change, Instant::now()),
                    _ => {}
                }
                Some((Which::Joystick, change))
            }
            GAMEPAD_ADDED => {
                self.controller_there |= !self.joysticks.owns(word(16));
                None
            }
            GAMEPAD_REMOVED => {
                self.controller.let_go();
                self.controller_there = gamepad_there();
                None
            }
            _ => self.controller.gamepad_event(event).map(|change| (Which::Controller, change)),
        }
    }

    /// Follows an event, and gives a function the button that answers its wait. An
    /// axis is taken a moment later (`waiting`).
    pub fn answer(&mut self, index: usize, event: &[u8; 128]) -> Option<Input> {
        let (from, change) = self.follow(event)?;
        if from != self.which {
            return None;
        }
        let devices = if self.which == Which::Controller { &self.controller } else { &self.joysticks };
        let input = self.capture.as_mut()?.capture.answer(change, devices)?;
        with_bindings(self.which, |bindings| bindings.set(index, input.clone()));
        self.capture = None;
        Some(input)
    }

    /// Turns a function's axis round.
    pub fn reverse(&mut self, index: usize) -> bool {
        with_bindings(self.which, |bindings| bindings.reverse(index, self.devices()))
    }

    pub fn clear(&mut self, index: usize) {
        with_bindings(self.which, |bindings| bindings.clear(index));
    }

    /// Puts the controller's or the joystick's functions back to their defaults.
    pub fn reset(&mut self) {
        with_bindings(self.which, |bindings| bindings.reset());
    }
}

/// What a joystick does in the port's own windows: its first hat is the arrow
/// keys, its first button Enter and its second one Escape. As one of SDL's
/// gamepad buttons, which do the same.
pub fn as_gamepad_button(event: &[u8; 128]) -> Option<u8> {
    use recomp_input::devices::{EVENT_BUTTON_DOWN, EVENT_HAT};
    match (u32::from_le_bytes([event[0], event[1], event[2], event[3]]), event[20], event[21]) {
        (EVENT_BUTTON_DOWN, 0, _) => Some(gamepad::BUTTON_SOUTH),
        (EVENT_BUTTON_DOWN, 1, _) => Some(gamepad::BUTTON_EAST),
        (EVENT_HAT, 0, 1) => Some(gamepad::BUTTON_DPAD_UP),
        (EVENT_HAT, 0, 2) => Some(gamepad::BUTTON_DPAD_RIGHT),
        (EVENT_HAT, 0, 4) => Some(gamepad::BUTTON_DPAD_DOWN),
        (EVENT_HAT, 0, 8) => Some(gamepad::BUTTON_DPAD_LEFT),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cpu::test_cpu;
    use recomp_input::devices::{made_up_event, EVENT_AXIS, EVENT_BUTTON_DOWN, EVENT_REMOVED};

    /// The bindings are one for the whole program, so tests that use them take
    /// turns, and each starts and ends with the defaults.
    static TURNS: Mutex<()> = Mutex::new(());

    pub(crate) struct Turn(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

    impl Drop for Turn {
        fn drop(&mut self) {
            reset_all();
        }
    }

    fn reset_all() {
        for which in Which::ALL {
            with_bindings(which, |bindings| bindings.reset());
        }
        with_measured(BTreeMap::clear);
        read_game_bindings("", false);
    }

    pub(crate) fn take_turn() -> Turn {
        let turn = Turn(TURNS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
        reset_all();
        turn
    }

    fn dos_cpu(flying: bool) -> Cpu {
        let mut cpu = test_cpu();
        cpu.host.timers.dos = true;
        if flying {
            gamepad::game_port_write(&mut cpu);
        }
        cpu
    }

    /// A DOS program with a made-up joystick, in a mission or in its menus.
    fn cpu_with(joystick: &str, flying: bool) -> Cpu {
        let mut cpu = dos_cpu(flying);
        script_add(&mut cpu, joystick);
        cpu
    }

    fn index_of(name: &str) -> usize {
        FUNCTIONS.iter().position(|function| function.name == name).unwrap()
    }

    fn bind(which: Which, index: usize, control: Control) {
        let device = if which == Which::Controller { "gamepad" } else { "test-stick" }.to_string();
        with_bindings(which, |bindings| bindings.set(index, Input { device, control, reversed: false }));
    }

    #[test]
    fn the_names_of_the_functions_match_their_numbers() {
        let named = [
            (FORWARD, "forward"), (TURN, "turn"), (STRAFE, "strafe"), (STRAFE_LEFT, "strafe_left"), (STRAFE_RIGHT, "strafe_right"), (HEIGHT, "height"), (CLIMB, "climb"), (SINK, "sink"), (FIRE, "fire"), (TARGET, "target"),
            (LOOK_LEFT, "look_left"), (LOOK_RIGHT, "look_right"), (LOOK_UP, "look_up"), (LOOK_DOWN, "look_down"), (MENU, "menu"), (YES, "yes"), (NEXT_MISSION, "next_mission"),
        ];
        for (index, name) in named {
            assert_eq!(index_of(name), index, "{name}");
        }
        // Each one does something: it moves, has a key of its own, or a line in `INIT.CFG`.
        for (index, press) in presses_from("", false).into_iter().enumerate() {
            assert!(press != Press::Nothing || index <= SINK, "{}", FUNCTIONS[index].name);
        }
    }

    #[test]
    fn a_stick_with_a_throttle_flies_on_the_game_ports_axes() {
        let _turn = take_turn();
        let mut cpu = cpu_with("stick,4,16,1", true);
        assert_eq!(cpu.host.pad.port_axes, [0.0; 4], "nothing moved yet");
        // The stick pushed away flies forward: a low count.
        script_move(&mut cpu, "joy-axis", "1,1,-1");
        assert_eq!(cpu.host.pad.port_axes, [0.0, -1.0, 0.0, 0.0]);
        script_move(&mut cpu, "joy-axis", "1,1,0");
        // To the right turns right, twisted right strafes right, the lever pushed away climbs.
        script_move(&mut cpu, "joy-axis", "1,0,1");
        script_move(&mut cpu, "joy-axis", "1,2,1");
        script_move(&mut cpu, "joy-axis", "1,3,-1");
        assert_eq!(cpu.host.pad.port_axes, [1.0, 0.0, -1.0, -1.0]);
    }

    #[test]
    fn a_calibrated_stick_flies_at_full_speed() {
        let _turn = take_turn();
        let mut cpu = cpu_with("stick,4,16,1", true);
        // It reaches two thirds of its range, as an old one does.
        script_move(&mut cpu, "joy-axis", "1,0,0.62");
        assert!(cpu.host.pad.port_axes[0] < 0.63);
        script_bind(&mut cpu, "calibration.test-stick=axis_1:_-0.61_-0.02_0.62,_axis_3:_-0.58_0_0.57_jumps");
        assert_eq!(cpu.host.pad.port_axes[0], 1.0);
        script_move(&mut cpu, "joy-axis", "1,0,-0.02");
        assert_eq!(cpu.host.pad.port_axes[0], 0.0);
        // The twist jumps, which doesn't strafe; held, it does a moment later, with no event.
        script_move(&mut cpu, "joy-axis", "1,2,0");
        script_move(&mut cpu, "joy-axis", "1,2,-0.95");
        assert_eq!(cpu.host.pad.port_axes[2], 0.0);
        std::thread::sleep(Duration::from_millis(150));
        tick(&mut cpu);
        assert_eq!(cpu.host.pad.port_axes[2], 1.0);
        // Kept with the controls, and read back.
        let lines = setting_lines();
        assert!(lines.contains("calibration.test-stick=axis 1: -0.610 -0.020 0.620, axis 3: -0.580 0.000 0.570 jumps\n"), "{lines}");
        assert!(lines.lines().all(is_setting), "{lines}");
    }

    #[test]
    fn a_joystick_is_measured_in_the_launcher() {
        let _turn = take_turn();
        let mut shown = Shown::example();
        assert_eq!((shown.calibration_text(), shown.calibration_hints()), ("Off".to_string(), CALIBRATE_HINTS[0]));
        assert!(shown.calibrate());
        assert_eq!((shown.calibration_text(), shown.calibration_hints()), ("0 of 4 axes".to_string(), CALIBRATE_HINTS[1]));
        // Enter still held from the start ends nothing.
        shown.all_moved();
        assert_eq!(shown.calibration_text(), "0 of 4 axes");
        for value in [0.0, -0.61, 0.62, -0.02] {
            shown.follow(&made_up_event(EVENT_AXIS, 1, 0, value));
            std::thread::sleep(Duration::from_millis(270));
            assert!(shown.measuring());
        }
        assert_eq!(shown.calibration_text(), "1 of 4 axes");
        shown.all_moved();
        assert_eq!((shown.calibration_text(), shown.calibration_hints()), ("Let go".to_string(), CALIBRATE_HINTS[2]));
        let begin = Instant::now();
        assert!((0..400).any(|step| !shown.measure_at(begin + Duration::from_millis(10 * step))));
        assert_eq!(shown.calibration_text(), "Done");
        assert!(setting_lines().starts_with("calibration.test-stick=axis 1: -0.610 -0.020 0.620\n"), "{}", setting_lines());
        // Undone, given up, and with nothing to measure.
        shown.forget_measured();
        assert_eq!((shown.calibration_text(), setting_lines()), ("Off".to_string(), String::new()));
        assert!(shown.calibrate());
        shown.give_up();
        assert!(!shown.measuring());
        let mut none = Shown::default();
        assert!(!none.calibrate());
        assert_eq!((none.calibration_text(), none.calibration_hints()[0]), ("No joystick".to_string(), NO_JOYSTICK));
    }

    #[test]
    fn the_controller_flies_as_it_did_before_it_could_be_changed() {
        let _turn = take_turn();
        let mut cpu = dos_cpu(true);
        // Left stick forward and right, right stick to the left, RT half and LT a little.
        for (axis, value) in [(0, 0.5), (1, -1.0), (2, -0.25), (3, 0.9), (4, 0.25), (5, 0.75)] {
            gamepad::set_axis(&mut cpu, axis, value);
        }
        assert_eq!(cpu.host.pad.port_axes, [-0.25, -1.0, -0.5, -0.5]);
        // In a mission A, B, X and Y are the game port's buttons, LB and RB the bombs' keys.
        for (button, bits) in [(0, 0xe0), (1, 0xd0), (2, 0xb0), (3, 0x70)] {
            gamepad::set_button(&mut cpu, button, true);
            assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, bits, "button {button}");
            gamepad::set_button(&mut cpu, button, false);
            assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xf0);
        }
        assert!(!cpu.host.pc.has_keys());
        gamepad::set_button(&mut cpu, 9, true);
        assert!(cpu.host.pc.has_keys());
    }

    #[test]
    fn a_changed_controller_does_the_new_thing_in_a_mission_and_the_old_in_the_menus() {
        let _turn = take_turn();
        // Fire on RT, so A does nothing in a mission any more, and climbing loses RT.
        bind(Which::Controller, FIRE, Control::Trigger(1));
        let mut cpu = dos_cpu(true);
        gamepad::set_axis(&mut cpu, 5, 1.0);
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xe0);
        assert_eq!(cpu.host.pad.port_axes[3], 0.0);
        // A little less still holds it, and only near the start it's let go.
        gamepad::set_axis(&mut cpu, 5, 0.4);
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xe0);
        gamepad::set_axis(&mut cpu, 5, 0.1);
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xf0);
        gamepad::set_button(&mut cpu, 0, true);
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xf0);
        gamepad::set_button(&mut cpu, 0, false);
        // In the menus A still clicks.
        let mut cpu = dos_cpu(false);
        gamepad::set_button(&mut cpu, 0, true);
        assert_eq!(cpu.host.pad.held, 1);
        gamepad::set_button(&mut cpu, 0, false);
        assert_eq!(cpu.host.pad.held, 0);
    }

    /// The list says "Smart bomb: LB", so LB drops it on whatever key the game has it.
    #[test]
    fn a_button_left_alone_does_what_the_list_says() {
        let _turn = take_turn();
        read_game_bindings("SMARTBOMB=KEY@b\r\nSHOOT=KEY@JY1BTB\r\n", false);
        let mut cpu = dos_cpu(true);
        gamepad::set_button(&mut cpu, gamepad::BUTTON_SOUTH, true);
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xd0, "A fires, which the game has on the second button");
        let bomb = index_of("smart_bomb");
        assert_eq!(press_now(&cpu, Which::Controller, bomb), Press::Key(0x30));
    }

    #[test]
    fn a_button_held_from_the_menus_into_a_mission_is_let_go_there() {
        let _turn = take_turn();
        let mut cpu = dos_cpu(false);
        gamepad::set_button(&mut cpu, 0, true);
        gamepad::game_port_write(&mut cpu);
        // Something else moves meanwhile: still the one press.
        gamepad::set_axis(&mut cpu, 0, 0.5);
        assert!(cpu.host.joystick.controller.held.iter().all(Option::is_none));
        gamepad::set_button(&mut cpu, 0, false);
        assert_eq!((cpu.host.pad.held, gamepad::game_port_read(&mut cpu) & 0xf0), (0, 0xf0));
    }

    #[test]
    fn a_controller_taken_away_lets_everything_go() {
        let _turn = take_turn();
        let mut cpu = dos_cpu(true);
        gamepad::set_axis(&mut cpu, 1, -1.0);
        gamepad::set_button(&mut cpu, 0, true);
        controller_removed(&mut cpu);
        assert_eq!((cpu.host.pad.port_axes, cpu.host.pad.held), ([0.0; 4], 0));
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xf0);
    }

    #[test]
    fn a_plain_sticks_hat_climbs_and_sinks() {
        let _turn = take_turn();
        let mut cpu = cpu_with("stick,2,4,1", true);
        script_move(&mut cpu, "joy-axis", "1,1,-1");
        script_move(&mut cpu, "joy-hat", "1,0,1");
        assert_eq!(cpu.host.pad.port_axes, [0.0, -1.0, 0.0, -1.0]);
        script_move(&mut cpu, "joy-hat", "1,0,4");
        assert_eq!(cpu.host.pad.port_axes[3], 1.0);
        script_move(&mut cpu, "joy-hat", "1,0,0");
        assert_eq!(cpu.host.pad.port_axes[3], 0.0);
        // In a mission the hat moves the helicopter only, and presses no arrow key.
        assert!(!cpu.host.pc.has_keys());
    }

    /// The user, 2026-12-31: "i would also like to be able to map strafe to the hat joystick".
    #[test]
    fn the_hat_strafes_once_it_is_given_that() {
        let _turn = take_turn();
        for (index, direction) in [(STRAFE_LEFT, Direction::Left), (STRAFE_RIGHT, Direction::Right)] {
            bind(Which::Joystick, index, Control::Hat(0, direction));
        }
        let mut cpu = cpu_with("stick,4,16,1", true);
        // SDL's hat: 2 is right, 8 left, 9 left and up. Right is a low count, as on the twist.
        for (position, strafe) in [("1,0,2", -1.0), ("1,0,8", 1.0), ("1,0,9", 1.0), ("1,0,0", 0.0)] {
            script_move(&mut cpu, "joy-hat", position);
            assert_eq!(cpu.host.pad.port_axes, [0.0, 0.0, strafe, 0.0], "{position}");
        }
        // The twist still strafes, and the view stays where it was.
        script_move(&mut cpu, "joy-axis", "1,2,1");
        assert_eq!(cpu.host.pad.port_axes[2], -1.0);
        script_move(&mut cpu, "joy-hat", "1,0,2");
        assert_eq!(press_now(&cpu, Which::Joystick, STRAFE_RIGHT), Press::Nothing);
        assert_eq!(setting_lines(), "joystick.strafe_left=test-stick: hat 1 left\njoystick.strafe_right=test-stick: hat 1 right\n");
        // In the menus the hat is still the arrow keys.
        let cpu = cpu_with("stick,4,16,1", false);
        assert_eq!(press_now(&cpu, Which::Joystick, STRAFE_LEFT), Press::Pad(gamepad::BUTTON_DPAD_LEFT));
        assert_eq!(press_now(&cpu, Which::Joystick, STRAFE_RIGHT), Press::Pad(gamepad::BUTTON_DPAD_RIGHT));
    }

    #[test]
    fn a_joystick_and_a_controller_add_up() {
        let _turn = take_turn();
        let mut cpu = cpu_with("stick,4,16,1", true);
        script_move(&mut cpu, "joy-axis", "1,0,1");
        gamepad::set_axis(&mut cpu, 2, 0.5);
        assert_eq!(cpu.host.pad.port_axes[0], 1.0);
        gamepad::set_axis(&mut cpu, 2, -0.5);
        assert_eq!(cpu.host.pad.port_axes[0], 0.5);
    }

    #[test]
    fn the_trigger_clicks_in_the_menus_and_a_joystick_taken_away_lets_go() {
        let _turn = take_turn();
        let mut cpu = cpu_with("stick,4,16,1", false);
        script_move(&mut cpu, "joy-button", "1,0,1");
        assert_eq!(cpu.host.pad.held, 1, "the left mouse button");
        script_move(&mut cpu, "joy-axis", "1,0,1");
        assert_eq!(cpu.host.pad.joystick_pointer, [1.0, 0.0]);
        handle(&mut cpu, &made_up_event(EVENT_REMOVED, 1, 0, 0.0));
        assert_eq!(cpu.host.pad.held, 0);
        assert_eq!(cpu.host.pad.joystick_pointer, [0.0, 0.0]);
        assert_eq!(cpu.host.pad.port_axes, [0.0; 4]);
    }

    #[test]
    fn a_change_in_the_running_game_counts_at_once() {
        let _turn = take_turn();
        let mut cpu = cpu_with("stick,4,16,1", true);
        script_move(&mut cpu, "joy-axis", "1,0,1");
        script_move(&mut cpu, "joy-button", "1,0,1");
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xe0);
        // While the window is open the game sees nothing held.
        let shown = begin_change(&mut cpu);
        assert_eq!((cpu.host.pad.port_axes, gamepad::game_port_read(&mut cpu) & 0xf0), ([0.0; 4], 0xf0));
        assert_eq!(shown.which, Which::Joystick);
        end_change(&mut cpu, shown);
        // The stick is still to the right, but the trigger has to be let go before it fires again.
        assert_eq!((cpu.host.pad.port_axes[0], gamepad::game_port_read(&mut cpu) & 0xf0), (1.0, 0xf0));
        script_move(&mut cpu, "joy-button", "1,0,0");
        script_move(&mut cpu, "joy-button", "1,0,1");
        assert_eq!(gamepad::game_port_read(&mut cpu) & 0xf0, 0xe0);
        // Strafing on the stick's x instead: the same tilt strafes now, and turns no more.
        script_bind(&mut cpu, "joystick.strafe=test-stick:_axis_1");
        assert_eq!(cpu.host.pad.port_axes, [0.0, 0.0, -1.0, 0.0]);
        script_bind(&mut cpu, "controller.smart_bomb=gamepad:_button_8");
        assert!(setting_lines().contains("controller.smart_bomb=gamepad: button 8\n"));
    }

    #[test]
    fn buttons_press_what_the_games_file_has() {
        let own = "SHOOT=KEY@SPACE\r\nROCKET=KEY@JY1BTB\r\nRADARZOOM=KEY@y\r\nHUD=KEY@0\r\nFREEZEBOMB=KEY@nonsense\r\nSMARTBOMB=MOUSE@x\r\n";
        let presses = presses_from(own, false);
        assert_eq!(presses[FIRE], Press::Key(0x39));
        assert_eq!(presses[index_of("rocket")], Press::Pad(gamepad::BUTTON_EAST));
        assert_eq!(presses[index_of("radar_zoom")], Press::Key(0x15));
        assert_eq!(presses[index_of("displays")], Press::Key(0x0b));
        // Not in the file, or not to be read: as the disc has it.
        assert_eq!(presses[index_of("freeze_bomb")], Press::Key(0x14));
        assert_eq!(presses[index_of("smart_bomb")], Press::Key(0x39));
        assert_eq!(presses[index_of("weapon")], Press::Pad(gamepad::BUTTON_NORTH));
        assert_eq!(presses[index_of("cockpit")], Press::Key(0x0a));
        // Y is where a German keyboard has it.
        assert_eq!(presses_from(own, true)[index_of("radar_zoom")], Press::Key(0x2c));
        assert_eq!(press_named("2", false), Some(Press::Key(0x03)));
        assert_eq!(press_named("a", false), Some(Press::Key(0x1e)));
        assert_eq!(press_named("", false), None);
    }

    #[test]
    fn a_row_waits_for_a_control_and_shows_it() {
        let _turn = take_turn();
        let mut shown = Shown::default();
        shown.switch();
        assert!(!shown.wait_for(TURN), "no joystick");
        assert_eq!((shown.text(TURN), shown.device_text(Some(TURN))), ("None".into(), NO_JOYSTICK.into()));
        let mut shown = Shown::example();
        shown.switch();
        assert_eq!((shown.text(TURN), shown.text(FORWARD), shown.text(FIRE)), ("stick x (axis 1) +".into(), "stick y (axis 2) -".into(), "button 1".into()));
        assert_eq!(shown.device_text(Some(TURN)), "Flight stick");
        assert!(shown.wait_for(TURN) && shown.waiting());
        assert_eq!(shown.answer(TURN, &made_up_event(EVENT_BUTTON_DOWN, 1, 3, 1.0)), None);
        assert_eq!(shown.answer(TURN, &made_up_event(EVENT_AXIS, 1, 2, 0.0)), None);
        assert_eq!(shown.answer(TURN, &made_up_event(EVENT_AXIS, 1, 2, -0.9)), None);
        assert!(shown.waiting(), "the movement is still watched");
        assert_eq!(shown.movement(), "axis 3 -0.90");
        // Twisted to the left, and still right is right.
        shown.settle(Instant::now() + WAIT);
        assert!(!shown.waiting());
        assert_eq!((shown.text(TURN), shown.text(STRAFE)), ("twist (axis 3) +".into(), "None".into()));
        assert_eq!(setting_lines(), "joystick.turn=test-stick: axis 3\n");
        // The choice stays when that joystick isn't there.
        let mut away = Shown::default();
        away.switch();
        assert_eq!((away.text(TURN), away.device_text(Some(TURN))), ("axis 3 +".into(), NOT_CONNECTED.into()));
    }

    #[test]
    fn a_controllers_row_takes_any_of_its_buttons() {
        let _turn = take_turn();
        // SDL's gamepad events: the same fields as a joystick's, other numbers.
        let pad = |kind: u32, number, value| {
            let mut event = made_up_event(if kind == 0x650 { EVENT_AXIS } else { EVENT_BUTTON_DOWN }, 9, number, value);
            event[..4].copy_from_slice(&kind.to_le_bytes());
            event
        };
        let mut shown = Shown::example();
        let texts = [FORWARD, TURN, STRAFE, HEIGHT, CLIMB, SINK, FIRE, LOOK_UP, MENU].map(|index| shown.text(index));
        assert_eq!(texts, ["left stick y -", "right stick x +", "left stick x +", "None", "RT", "LT", "A", "D-pad up", "Start"]);
        // B, which means "back" everywhere else, and a joystick's button, which isn't meant.
        assert!(shown.wait_for(FIRE));
        assert_eq!(shown.answer(FIRE, &made_up_event(EVENT_BUTTON_DOWN, 1, 3, 1.0)), None);
        assert!(shown.answer(FIRE, &pad(0x651, 1, 1.0)).is_some());
        assert_eq!((shown.text(FIRE), shown.text(TARGET)), ("B".into(), "None".into()));
        assert!(shown.wait_for(FIRE));
        assert!(shown.answer(FIRE, &pad(0x650, 5, 1.0)).is_some());
        assert_eq!((shown.text(FIRE), shown.text(CLIMB)), ("RT".into(), "None".into()));
        shown.reset();
        assert_eq!(setting_lines(), "");
        // The wait can be given up, and ends by itself.
        assert!(shown.wait_for(FIRE));
        shown.give_up();
        assert!(!shown.waiting());
        assert!(shown.wait_for(FIRE));
        shown.capture.as_mut().unwrap().since = Instant::now() - WAIT;
        assert!(!shown.waiting());
    }

    #[test]
    fn a_joystick_moves_through_the_ports_windows() {
        use recomp_input::devices::{EVENT_BUTTON_UP, EVENT_HAT};
        let pressed = |kind, number, value| as_gamepad_button(&made_up_event(kind, 1, number, value));
        assert_eq!(pressed(EVENT_BUTTON_DOWN, 0, 1.0), Some(gamepad::BUTTON_SOUTH));
        assert_eq!(pressed(EVENT_BUTTON_DOWN, 1, 1.0), Some(gamepad::BUTTON_EAST));
        assert_eq!(pressed(EVENT_HAT, 0, 1.0), Some(gamepad::BUTTON_DPAD_UP));
        assert_eq!(pressed(EVENT_HAT, 0, 4.0), Some(gamepad::BUTTON_DPAD_DOWN));
        for (kind, number, value) in [(EVENT_BUTTON_UP, 0, 0.0), (EVENT_BUTTON_DOWN, 5, 1.0), (EVENT_HAT, 0, 0.0), (EVENT_AXIS, 0, 1.0)] {
            assert_eq!(pressed(kind, number, value), None);
        }
    }
}
