//! The joysticks: opened as they come, and what each axis, button and hat
//! reads now.

use crate::calibrate::{Measure, Range, Ranges, Recent};
use std::ffi::{c_char, c_int, c_void, CStr};
use std::time::Instant;

pub type Pointer = *mut c_void;
/// The runtime's way to find a function in the SDL library (`sys::symbol`).
pub type Symbol = fn(Pointer, &str) -> Pointer;

/// SDL's joystick events. Their fields: the device's id at 16, the axis,
/// button or hat at 20, then a hat's position or a button's state at 21, and an
/// axis's value (16 bits, signed) at 24.
pub const EVENT_AXIS: u32 = 0x600;
pub const EVENT_HAT: u32 = 0x602;
pub const EVENT_BUTTON_DOWN: u32 = 0x603;
pub const EVENT_BUTTON_UP: u32 = 0x604;
pub const EVENT_ADDED: u32 = 0x605;
pub const EVENT_REMOVED: u32 = 0x606;

/// SDL's gamepad events, whose fields lie where a joystick's do.
const EVENT_GAMEPAD_AXIS: u32 = 0x650;
const EVENT_GAMEPAD_BUTTON_DOWN: u32 = 0x651;
const EVENT_GAMEPAD_BUTTON_UP: u32 = 0x652;

/// SDL's gamepad axes: the left stick's x and y, the right one's, then the triggers.
const GAMEPAD_AXES: usize = 6;
pub(crate) const FIRST_TRIGGER: u8 = 4;
const GAMEPAD_BUTTONS: usize = 26;
/// The gamepad's key, the same for every one, so a choice holds for all of them.
pub const GAMEPAD: &str = "gamepad";

/// Whether an SDL event is a joystick's, for `Joysticks::event`.
pub fn is_joystick_event(kind: u32) -> bool {
    (EVENT_AXIS..=EVENT_REMOVED).contains(&kind)
}

/// What kind of joystick a device is, which decides what it does by default.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Stick,
    Throttle,
    Pedals,
    /// A wheel, a dance mat and the like: it does nothing until the player says so.
    Other,
    /// The gamepad (`Joysticks::gamepad`).
    Gamepad,
}

/// SDL's `SDL_JoystickType` numbers that matter here.
const TYPE_UNKNOWN: u32 = 0;
const TYPE_FLIGHT_STICK: u32 = 4;
const TYPE_THROTTLE: u32 = 9;

/// The kind of a device, or `None` for a gamepad. SDL knows only some sticks
/// by their number, so the name counts as well; and it takes some flight sticks
/// for gamepads (it has a gamepad layout for them), which by name they aren't.
pub fn kind_of(sdl_type: u32, name: &str, gamepad: bool, axes: usize, buttons: usize) -> Option<Kind> {
    let name = name.to_lowercase();
    let named = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if named(&["pedal", "rudder"]) {
        return Some(Kind::Pedals);
    }
    if sdl_type == TYPE_THROTTLE || named(&["throttle", "twcs", "quadrant"]) {
        return Some(Kind::Throttle);
    }
    if sdl_type == TYPE_FLIGHT_STICK || named(&["flight", "hotas", "t.16000m", "warthog"]) {
        return Some(Kind::Stick);
    }
    if gamepad {
        return None;
    }
    Some(if sdl_type == TYPE_UNKNOWN && axes >= 2 && buttons >= 1 { Kind::Stick } else { Kind::Other })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Up,
    Right,
    Down,
    Left,
}

impl Direction {
    pub const ALL: [Direction; 4] = [Direction::Up, Direction::Right, Direction::Down, Direction::Left];

    /// SDL's bit for it in a hat's position.
    pub fn bit(self) -> u8 {
        match self {
            Direction::Up => 1,
            Direction::Right => 2,
            Direction::Down => 4,
            Direction::Left => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Direction::Up => "up",
            Direction::Right => "right",
            Direction::Down => "down",
            Direction::Left => "left",
        }
    }
}

/// One control of a device, counted from 0 as SDL does. Names count from 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Axis(u8),
    Button(u8),
    Hat(u8, Direction),
    /// A gamepad's trigger, the left one or the right one, pulled like a button.
    Trigger(u8),
}

impl Control {
    /// As the player reads it, and as it's saved: `axis 1`, `button 3`, `hat 1 up`.
    pub fn name(self) -> String {
        match self {
            Control::Axis(axis) => format!("axis {}", axis as u32 + 1),
            Control::Button(button) => format!("button {}", button as u32 + 1),
            Control::Hat(hat, direction) => format!("hat {} {}", hat as u32 + 1, direction.name()),
            Control::Trigger(trigger) => format!("trigger {}", trigger as u32 + 1),
        }
    }

    fn from_name(name: &str) -> Option<Control> {
        let mut words = name.split_whitespace();
        let (kind, number) = (words.next()?, words.next()?.parse::<u32>().ok()?.checked_sub(1)?);
        let number = u8::try_from(number).ok()?;
        let control = match kind {
            "axis" => Control::Axis(number),
            "button" => Control::Button(number),
            "trigger" => Control::Trigger(number),
            "hat" => {
                let direction = words.next()?;
                Control::Hat(number, Direction::ALL.into_iter().find(|known| known.name() == direction)?)
            }
            _ => return None,
        };
        words.next().is_none().then_some(control)
    }
}

/// A control of a certain device. For an axis, `reversed` turns it round.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Input {
    /// `Device::key`.
    pub device: String,
    pub control: Control,
    pub reversed: bool,
}

impl Input {
    /// As it's saved: `DEVICE: axis 1`, with `, reversed` for one turned round.
    pub fn saved(&self) -> String {
        format!("{}: {}{}", self.device, self.control.name(), if self.reversed { ", reversed" } else { "" })
    }

    pub fn from_saved(text: &str) -> Option<Input> {
        let (device, control) = text.split_once(':')?;
        let (control, reversed) = match control.split_once(',') {
            Some((control, word)) if word.trim() == "reversed" => (control, true),
            Some(_) => return None,
            None => (control, false),
        };
        let device = device.trim();
        (!device.is_empty()).then_some(())?;
        Some(Input { device: device.to_string(), control: Control::from_name(control)?, reversed })
    }
}

/// What a device is, before anything on it moved.
#[derive(Clone, Debug)]
pub struct Description {
    /// SDL's id of the device, new each time it's connected.
    pub id: u32,
    /// SDL's GUID, the same for every device of one model on one system.
    pub guid: String,
    pub name: String,
    pub kind: Kind,
    pub axes: usize,
    pub buttons: usize,
    pub hats: usize,
}

pub struct Device {
    pub id: u32,
    /// The GUID, with `#2` and so on for a second device of the same model.
    pub key: String,
    pub name: String,
    pub kind: Kind,
    /// What each axis reads as SDL has it, from -1 to 1; `None` until it's moved. SDL tells of
    /// an axis only once it moves, so a throttle that lies at one end as the
    /// game starts doesn't fly off with it.
    axes: Vec<Option<f32>>,
    /// Where each axis was first seen, which tells a throttle from a twist.
    rests: Vec<Option<f32>>,
    /// The last moments of each axis, for one that jumps.
    recent: Vec<Recent>,
    /// What the player had measured (`Joysticks::calibrate`), or nothing.
    ranges: Ranges,
    buttons: Vec<bool>,
    hats: Vec<u8>,
}

impl Device {
    pub fn axis_count(&self) -> usize {
        self.axes.len()
    }

    pub fn button_count(&self) -> usize {
        self.buttons.len()
    }

    pub fn has_hat(&self) -> bool {
        !self.hats.is_empty()
    }

    /// What an axis reads, by what was measured of it; `None` until it's moved.
    pub fn axis(&self, axis: u8) -> Option<f32> {
        self.axis_at(axis, Instant::now())
    }

    fn axis_at(&self, axis: u8, now: Instant) -> Option<f32> {
        let value = self.axes.get(axis as usize).copied().flatten()?;
        let Some(range) = self.range(axis) else { return Some(value) };
        let steadied = if range.jumps { self.recent[axis as usize].steadied(now, range.middle) } else { None };
        Some(range.scaled(steadied.unwrap_or(value)))
    }

    fn range(&self, axis: u8) -> Option<Range> {
        self.ranges.get(axis as usize).copied().flatten()
    }

    /// Where an axis was first seen, as SDL has it.
    pub fn rest(&self, axis: u8) -> Option<f32> {
        self.rests.get(axis as usize).copied().flatten()
    }

    /// The same as `axis` reads it.
    pub(crate) fn scaled_rest(&self, axis: u8) -> Option<f32> {
        let rest = self.rest(axis)?;
        Some(self.range(axis).map_or(rest, |range| range.scaled(rest)))
    }

    /// Whether anything was measured of it.
    pub fn is_calibrated(&self) -> bool {
        self.ranges.iter().any(Option::is_some)
    }

    /// 1 or 0 for a button or a hat's direction, -1 to 1 for an axis, 0 to 1 for a trigger.
    fn value(&self, control: Control) -> f32 {
        let on = |on: bool| if on { 1.0 } else { 0.0 };
        match control {
            Control::Axis(axis) => self.axis(axis).unwrap_or(0.0),
            Control::Trigger(trigger) => self.axis(trigger.saturating_add(FIRST_TRIGGER)).unwrap_or(0.0).max(0.0),
            Control::Button(button) => on(self.buttons.get(button as usize).copied().unwrap_or(false)),
            Control::Hat(hat, direction) => on(self.hats.get(hat as usize).is_some_and(|position| position & direction.bit() != 0)),
        }
    }
}

/// What an event changed. The number is the device's place in the list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Change {
    Added(usize),
    Removed,
    Axis(usize, u8),
    Button(usize, u8, bool),
    /// A hat's new position, as SDL's bits (`Direction::bit`).
    Hat(usize, u8, u8),
}

/// SDL's functions for joysticks.
struct Sdl {
    list: unsafe extern "C" fn(*mut c_int) -> *mut u32,
    free: unsafe extern "C" fn(Pointer),
    open: unsafe extern "C" fn(u32) -> Pointer,
    is_gamepad: unsafe extern "C" fn(u32) -> bool,
    kind: unsafe extern "C" fn(u32) -> u32,
    name: unsafe extern "C" fn(u32) -> *const c_char,
    guid: unsafe extern "C" fn(u32) -> Guid,
    axes: unsafe extern "C" fn(Pointer) -> c_int,
    buttons: unsafe extern "C" fn(Pointer) -> c_int,
    hats: unsafe extern "C" fn(Pointer) -> c_int,
    update: unsafe extern "C" fn(),
    initial: unsafe extern "C" fn(Pointer, c_int, *mut i16) -> bool,
}

/// `SDL_GUID`, which SDL returns by value.
#[repr(C)]
#[derive(Clone, Copy)]
struct Guid([u8; 16]);

unsafe fn find<T: Copy>(library: Pointer, symbol: Symbol, name: &str) -> Option<T> {
    let found = symbol(library, name);
    if found.is_null() {
        return None;
    }
    Some(std::mem::transmute_copy(&found))
}

fn part_of_whole(value: i16) -> f32 {
    (value as f32 / i16::MAX as f32).max(-1.0)
}

/// The joysticks connected now.
#[derive(Default)]
pub struct Joysticks {
    devices: Vec<Device>,
    sdl: Option<Sdl>,
}

impl Joysticks {
    /// The joysticks of SDL, whose joystick or gamepad part must have been
    /// started. Without a function it needs, there are none.
    ///
    /// # Safety
    /// `library` must be the loaded SDL3 library and `symbol` must find
    /// functions in it.
    pub unsafe fn open(library: Pointer, symbol: Symbol) -> Joysticks {
        let load = || {
            Some(Sdl {
                list: find(library, symbol, "SDL_GetJoysticks")?,
                free: find(library, symbol, "SDL_free")?,
                open: find(library, symbol, "SDL_OpenJoystick")?,
                is_gamepad: find(library, symbol, "SDL_IsGamepad")?,
                kind: find(library, symbol, "SDL_GetJoystickTypeForID")?,
                name: find(library, symbol, "SDL_GetJoystickNameForID")?,
                guid: find(library, symbol, "SDL_GetJoystickGUIDForID")?,
                axes: find(library, symbol, "SDL_GetNumJoystickAxes")?,
                buttons: find(library, symbol, "SDL_GetNumJoystickButtons")?,
                hats: find(library, symbol, "SDL_GetNumJoystickHats")?,
                update: find(library, symbol, "SDL_UpdateJoysticks")?,
                initial: find(library, symbol, "SDL_GetJoystickAxisInitialState")?,
            })
        };
        let mut joysticks = Joysticks { devices: Vec::new(), sdl: load() };
        // The ones connected before: SDL tells of them once, and an earlier
        // window, such as the launcher's, may have taken that event.
        for id in joysticks.known_to_sdl() {
            joysticks.connect(id);
        }
        joysticks
    }

    unsafe fn known_to_sdl(&self) -> Vec<u32> {
        let Some(sdl) = &self.sdl else { return Vec::new() };
        let mut count = 0;
        let list = (sdl.list)(&mut count);
        if list.is_null() {
            return Vec::new();
        }
        let ids = std::slice::from_raw_parts(list, count.max(0) as usize).to_vec();
        (sdl.free)(list as Pointer);
        ids
    }

    /// Opens a device of SDL's, unless it's a gamepad or open already.
    unsafe fn connect(&mut self, id: u32) -> Option<usize> {
        let sdl = self.sdl.as_ref()?;
        if self.owns(id) {
            return None;
        }
        let name = (sdl.name)(id);
        let name = if name.is_null() { String::new() } else { CStr::from_ptr(name).to_string_lossy().into_owned() };
        let (kind, gamepad) = ((sdl.kind)(id), (sdl.is_gamepad)(id));
        // Not opened when it is a gamepad, whatever its axes and buttons.
        kind_of(kind, &name, gamepad, 0, 0)?;
        let joystick = (sdl.open)(id);
        if joystick.is_null() {
            return None;
        }
        let count = |count: unsafe extern "C" fn(Pointer) -> c_int| unsafe { count(joystick) }.max(0) as usize;
        let (axes, buttons, hats) = (count(sdl.axes), count(sdl.buttons), count(sdl.hats));
        let guid: String = (sdl.guid)(id).0.iter().map(|byte| format!("{byte:02x}")).collect();
        (sdl.update)();
        let rests: Vec<Option<f32>> = (0..axes)
            .map(|axis| {
                let mut value = 0;
                (sdl.initial)(joystick, axis as c_int, &mut value).then(|| part_of_whole(value))
            })
            .collect();
        let kind = kind_of(kind, &name, gamepad, axes, buttons)?;
        let index = self.add(Description { id, guid, name, kind, axes, buttons, hats });
        self.devices[index].rests = rests;
        Some(index)
    }

    /// Adds a device, which SDL found or a script made up. Returns its place.
    pub fn add(&mut self, new: Description) -> usize {
        let same = |key: &str| self.devices.iter().any(|device| device.key == key);
        let key = std::iter::once(new.guid.clone()).chain((2..).map(|number| format!("{}#{number}", new.guid))).find(|key| !same(key)).unwrap_or_default();
        self.devices.push(Device {
            id: new.id,
            key,
            name: new.name,
            kind: new.kind,
            axes: vec![None; new.axes],
            rests: vec![None; new.axes],
            recent: vec![Recent::default(); new.axes],
            ranges: Ranges::new(),
            buttons: vec![false; new.buttons],
            hats: vec![0; new.hats],
        });
        self.devices.len() - 1
    }

    /// The gamepad, as a device that is always there and at rest until it's used.
    pub fn gamepad() -> Joysticks {
        let mut gamepad = Joysticks::default();
        gamepad.add(Description { id: 0, guid: GAMEPAD.to_string(), name: "Controller".to_string(), kind: Kind::Gamepad, axes: GAMEPAD_AXES, buttons: GAMEPAD_BUTTONS, hats: 0 });
        gamepad
    }

    /// Moves an axis of the gamepad, numbered as SDL does.
    pub fn move_gamepad_axis(&mut self, axis: u8, value: f32) -> Option<Change> {
        *self.devices.first_mut()?.axes.get_mut(axis as usize)? = Some(value);
        Some(Change::Axis(0, axis))
    }

    pub fn press_gamepad_button(&mut self, button: u8, down: bool) -> Option<Change> {
        *self.devices.first_mut()?.buttons.get_mut(button as usize)? = down;
        Some(Change::Button(0, button, down))
    }

    /// Follows one of SDL's gamepad events, for the gamepad (`gamepad`).
    pub fn gamepad_event(&mut self, event: &[u8; 128]) -> Option<Change> {
        match u32::from_le_bytes([event[0], event[1], event[2], event[3]]) {
            EVENT_GAMEPAD_AXIS => self.move_gamepad_axis(event[20], part_of_whole(i16::from_le_bytes([event[24], event[25]]))),
            EVENT_GAMEPAD_BUTTON_DOWN => self.press_gamepad_button(event[20], true),
            EVENT_GAMEPAD_BUTTON_UP => self.press_gamepad_button(event[20], false),
            _ => None,
        }
    }

    /// Puts every control at rest, as when the gamepad was taken away.
    pub fn let_go(&mut self) {
        for device in &mut self.devices {
            device.axes.fill(None);
            device.buttons.fill(false);
            device.hats.fill(0);
        }
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    /// Gives every device what was measured of it, found by its key.
    pub fn calibrate(&mut self, measured: impl Fn(&str) -> Ranges) {
        for device in &mut self.devices {
            device.ranges = measured(&device.key);
        }
    }

    /// Begins to measure every axis there is.
    pub fn measure(&self, now: Instant) -> Measure {
        let now_at = |device: &Device| device.axes.iter().zip(&device.rests).map(|(value, rest)| value.or(*rest)).collect();
        Measure::new(now, &self.devices.iter().map(now_at).collect::<Vec<_>>())
    }

    /// Hands a change on to the measurement.
    pub fn measure_change(&self, measure: &mut Measure, change: Change, now: Instant) {
        if let Change::Axis(index, axis) = change {
            if let Some(value) = self.devices[index].axes[axis as usize] {
                measure.moved(now, index, axis, value);
            }
        }
    }

    /// Whether an axis may read something else soon with no event: one that jumps
    /// is followed a little later.
    pub fn settling(&self) -> bool {
        let now = Instant::now();
        self.devices.iter().any(|device| device.recent.iter().enumerate().any(|(axis, recent)| device.range(axis as u8).is_some_and(|range| range.jumps) && recent.settling(now)))
    }

    /// Whether SDL's device `id` is one of these, and so not to be opened as a gamepad.
    pub fn owns(&self, id: u32) -> bool {
        self.devices.iter().any(|device| device.id == id)
    }

    /// The device an input is on, if it's connected.
    pub fn device_of(&self, input: &Input) -> Option<&Device> {
        self.devices.iter().find(|device| device.key == input.device)
    }

    /// The main stick's x and y, for a pointer in the game's menus.
    pub fn stick(&self) -> [f32; 2] {
        let stick = self.devices.iter().find(|device| device.kind == Kind::Stick);
        [0, 1].map(|axis| stick.and_then(|device| device.axis(axis)).unwrap_or(0.0))
    }

    /// What an input reads: 0 for one that isn't connected or hasn't moved.
    pub fn value(&self, input: &Input) -> f32 {
        let value = self.device_of(input).map_or(0.0, |device| device.value(input.control));
        if input.reversed { -value } else { value }
    }

    /// Follows one of SDL's events. `None` when it changed nothing here, as a
    /// gamepad's: SDL sends those as a joystick's too.
    pub fn event(&mut self, event: &[u8; 128]) -> Option<Change> {
        let word = |at: usize| u32::from_le_bytes([event[at], event[at + 1], event[at + 2], event[at + 3]]);
        let (kind, id, number) = (word(0), word(16), event[20]);
        if kind == EVENT_ADDED {
            return unsafe { self.connect(id) }.map(Change::Added);
        }
        let index = self.devices.iter().position(|device| device.id == id)?;
        let device = &mut self.devices[index];
        match kind {
            EVENT_REMOVED => {
                self.devices.remove(index);
                Some(Change::Removed)
            }
            EVENT_AXIS => {
                let value = part_of_whole(i16::from_le_bytes([event[24], event[25]]));
                let place = device.axes.get_mut(number as usize)?;
                *place = Some(value);
                device.rests[number as usize].get_or_insert(value);
                device.recent[number as usize].follow(Instant::now(), value);
                Some(Change::Axis(index, number))
            }
            EVENT_BUTTON_DOWN | EVENT_BUTTON_UP => {
                let down = kind == EVENT_BUTTON_DOWN;
                *device.buttons.get_mut(number as usize)? = down;
                Some(Change::Button(index, number, down))
            }
            EVENT_HAT => {
                *device.hats.get_mut(number as usize)? = event[21];
                Some(Change::Hat(index, number, event[21]))
            }
            _ => None,
        }
    }
}

/// An SDL event made up, for scripts and tests: `value` is an axis's position
/// from -1 to 1, a hat's bits, or whether a button is down.
pub fn made_up_event(kind: u32, id: u32, number: u8, value: f32) -> [u8; 128] {
    let mut event = [0; 128];
    event[..4].copy_from_slice(&kind.to_le_bytes());
    event[16..20].copy_from_slice(&id.to_le_bytes());
    event[20] = number;
    if kind == EVENT_AXIS {
        event[24..26].copy_from_slice(&((value.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    } else {
        event[21] = value as u8;
    }
    event
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn joystick(id: u32, kind: Kind, axes: usize, buttons: usize, hats: usize) -> Description {
        Description { id, guid: format!("guid{axes}{buttons}{hats}"), name: format!("Test {kind:?}"), kind, axes, buttons, hats }
    }

    #[test]
    fn devices_are_told_apart() {
        // By SDL's type, by name, and by what they have.
        assert_eq!(kind_of(TYPE_FLIGHT_STICK, "Thrustmaster T.16000M", false, 4, 16), Some(Kind::Stick));
        assert_eq!(kind_of(TYPE_THROTTLE, "Some Lever", false, 5, 30), Some(Kind::Throttle));
        assert_eq!(kind_of(0, "Thrustmaster TWCS Throttle", false, 8, 14), Some(Kind::Throttle));
        assert_eq!(kind_of(0, "T.Flight Rudder Pedals", false, 3, 0), Some(Kind::Pedals));
        assert_eq!(kind_of(0, "CH Products Joystick", false, 3, 4), Some(Kind::Stick));
        // The user's own, with a twist, a lever, a hat and seven buttons.
        assert_eq!(kind_of(0, "Logitech Inc. WingMan Extreme Digital 3D", false, 4, 7), Some(Kind::Stick));
        // A gamepad stays one, unless its name says that it's a flight stick.
        assert_eq!(kind_of(1, "Xbox Wireless Controller", true, 6, 15), None);
        assert_eq!(kind_of(0, "Generic USB Joystick", true, 4, 12), None);
        assert_eq!(kind_of(1, "Thrustmaster T.Flight Hotas X", true, 4, 12), Some(Kind::Stick));
        // A wheel, or something with a single axis, does nothing by itself.
        assert_eq!(kind_of(2, "Racing Wheel", false, 4, 12), Some(Kind::Other));
        assert_eq!(kind_of(0, "Odd Sensor", false, 1, 0), Some(Kind::Other));
    }

    #[test]
    fn inputs_are_saved_and_read_back() {
        let controls = [Control::Axis(0), Control::Axis(7), Control::Button(31), Control::Hat(0, Direction::Up), Control::Hat(1, Direction::Left), Control::Trigger(1)];
        for control in controls {
            for reversed in [false, true] {
                let input = Input { device: "0300abcd#2".to_string(), control, reversed };
                assert_eq!(Input::from_saved(&input.saved()), Some(input));
            }
        }
        assert_eq!(Input { device: "g".into(), control: Control::Axis(1), reversed: true }.saved(), "g: axis 2, reversed");
        for wrong in ["", "g", "g:", "g: axis", "g: axis 0", "g: axis x", "g: axis 300", "g: hat 1", "g: hat 1 north", "g: wheel 1", ": axis 1", "g: axis 1, turned", "g: axis 1 2"] {
            assert_eq!(Input::from_saved(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn events_move_axes_buttons_and_hats() {
        let mut joysticks = Joysticks::default();
        joysticks.add(joystick(7, Kind::Stick, 3, 2, 1));
        let input = |control, reversed| Input { device: "guid321".to_string(), control, reversed };
        // Nothing moved yet: everything reads 0.
        assert_eq!(joysticks.value(&input(Control::Axis(2), false)), 0.0);
        assert_eq!(joysticks.event(&made_up_event(EVENT_AXIS, 7, 2, -1.0)), Some(Change::Axis(0, 2)));
        assert_eq!(joysticks.value(&input(Control::Axis(2), false)), -1.0);
        assert_eq!(joysticks.value(&input(Control::Axis(2), true)), 1.0);
        assert_eq!(joysticks.event(&made_up_event(EVENT_BUTTON_DOWN, 7, 1, 1.0)), Some(Change::Button(0, 1, true)));
        assert_eq!(joysticks.value(&input(Control::Button(1), false)), 1.0);
        joysticks.event(&made_up_event(EVENT_BUTTON_UP, 7, 1, 0.0));
        assert_eq!(joysticks.value(&input(Control::Button(1), false)), 0.0);
        // Up and right together.
        joysticks.event(&made_up_event(EVENT_HAT, 7, 0, 3.0));
        for (direction, value) in [(Direction::Up, 1.0), (Direction::Right, 1.0), (Direction::Down, 0.0), (Direction::Left, 0.0)] {
            assert_eq!(joysticks.value(&input(Control::Hat(0, direction), false)), value, "{direction:?}");
        }
        // SDL's lowest value, -32768, is still -1.
        let mut lowest = made_up_event(EVENT_AXIS, 7, 0, 0.0);
        lowest[24..26].copy_from_slice(&i16::MIN.to_le_bytes());
        joysticks.event(&lowest);
        assert_eq!(joysticks.value(&input(Control::Axis(0), false)), -1.0);
    }

    #[test]
    fn a_measured_axis_reads_all_of_its_way() {
        let mut joysticks = Joysticks::default();
        joysticks.add(joystick(1, Kind::Stick, 4, 2, 0));
        let input = |axis, reversed| Input { device: "guid420".to_string(), control: Control::Axis(axis), reversed };
        joysticks.event(&made_up_event(EVENT_AXIS, 1, 0, 0.62));
        joysticks.event(&made_up_event(EVENT_AXIS, 1, 1, 0.62));
        assert!(joysticks.value(&input(0, false)) < 0.63, "as SDL has it");
        assert!(!joysticks.devices()[0].is_calibrated());
        let measured = crate::calibrate::from_saved("axis 1: -0.61 -0.02 0.62, axis 3: -0.58 0 0.57 jumps");
        // Another model's leaves it alone.
        joysticks.calibrate(|key| if key == "other" { measured.clone() } else { Ranges::new() });
        assert!(!joysticks.devices()[0].is_calibrated());
        joysticks.calibrate(|key| if key == "guid420" { measured.clone() } else { Ranges::new() });
        assert!(joysticks.devices()[0].is_calibrated());
        assert_eq!((joysticks.value(&input(0, false)), joysticks.value(&input(0, true))), (1.0, -1.0));
        assert!(joysticks.value(&input(1, false)) < 0.63, "not measured");
        // The twist jumps: nothing comes of it at once, and it's looked at again.
        joysticks.event(&made_up_event(EVENT_AXIS, 1, 2, 0.0));
        joysticks.event(&made_up_event(EVENT_AXIS, 1, 2, -0.95));
        assert_eq!(joysticks.value(&input(2, false)), 0.0);
        assert!(joysticks.settling());
        let later = Instant::now() + std::time::Duration::from_secs(1);
        assert_eq!(joysticks.devices()[0].axis_at(2, later), Some(-1.0));
    }

    #[test]
    fn a_joystick_is_measured_by_its_events() {
        let mut joysticks = Joysticks::default();
        joysticks.add(joystick(1, Kind::Stick, 2, 2, 0));
        let begin = Instant::now();
        let at = |ms| begin + std::time::Duration::from_millis(ms);
        let mut measure = joysticks.measure(begin);
        for (ms, value) in [(100, 0.0), (400, -0.61), (1000, 0.62), (1600, 0.0)] {
            let change = joysticks.event(&made_up_event(EVENT_AXIS, 1, 0, value)).unwrap();
            joysticks.measure_change(&mut measure, change, at(ms));
            measure.tick(at(ms + 290));
        }
        assert_eq!(measure.progress(), (1, 2));
        let ranges = measure.ranges(0, |_| true);
        let range = ranges[0].unwrap();
        assert!((range.low + 0.61).abs() < 0.01 && (range.high - 0.62).abs() < 0.01 && !range.jumps, "{range:?}");
        assert_eq!(ranges[1], None);
    }

    #[test]
    fn the_gamepad_is_a_device_of_its_own() {
        let mut pad = Joysticks::gamepad();
        let input = |control| Input { device: GAMEPAD.to_string(), control, reversed: false };
        // From any gamepad, whatever its id.
        assert_eq!(pad.gamepad_event(&made_up_event(EVENT_BUTTON_DOWN + 0x4e, 77, 9, 1.0)), Some(Change::Button(0, 9, true)));
        assert_eq!(pad.value(&input(Control::Button(9))), 1.0);
        let mut pulled = made_up_event(EVENT_AXIS, 3, 5, 1.0);
        pulled[..4].copy_from_slice(&EVENT_GAMEPAD_AXIS.to_le_bytes());
        assert_eq!(pad.gamepad_event(&pulled), Some(Change::Axis(0, 5)));
        assert_eq!((pad.value(&input(Control::Trigger(1))), pad.value(&input(Control::Trigger(0)))), (1.0, 0.0));
        // A joystick's events aren't its own, and it can be let go.
        assert_eq!(pad.gamepad_event(&made_up_event(EVENT_BUTTON_DOWN, 0, 1, 1.0)), None);
        pad.let_go();
        assert_eq!((pad.value(&input(Control::Button(9))), pad.value(&input(Control::Trigger(1)))), (0.0, 0.0));
    }

    #[test]
    fn events_of_others_change_nothing() {
        let mut joysticks = Joysticks::default();
        joysticks.add(joystick(7, Kind::Stick, 2, 2, 0));
        // A gamepad's, and controls the device hasn't got.
        assert_eq!(joysticks.event(&made_up_event(EVENT_AXIS, 8, 0, 1.0)), None);
        assert_eq!(joysticks.event(&made_up_event(EVENT_AXIS, 7, 2, 1.0)), None);
        assert_eq!(joysticks.event(&made_up_event(EVENT_BUTTON_DOWN, 7, 2, 1.0)), None);
        assert_eq!(joysticks.event(&made_up_event(EVENT_HAT, 7, 0, 1.0)), None);
        // Without SDL nothing can be opened.
        assert_eq!(joysticks.event(&made_up_event(EVENT_ADDED, 9, 0, 0.0)), None);
    }

    #[test]
    fn a_removed_device_lets_everything_go() {
        let mut joysticks = Joysticks::default();
        joysticks.add(joystick(7, Kind::Stick, 2, 2, 0));
        joysticks.event(&made_up_event(EVENT_AXIS, 7, 0, 1.0));
        let turn = Input { device: "guid220".to_string(), control: Control::Axis(0), reversed: false };
        assert_eq!(joysticks.value(&turn), 1.0);
        assert_eq!(joysticks.event(&made_up_event(EVENT_REMOVED, 7, 0, 0.0)), Some(Change::Removed));
        assert_eq!(joysticks.value(&turn), 0.0);
        assert!(!joysticks.owns(7) && joysticks.devices().is_empty());
    }

    #[test]
    fn two_of_one_model_have_names_of_their_own() {
        let mut joysticks = Joysticks::default();
        for id in 1..=3 {
            joysticks.add(joystick(id, Kind::Stick, 2, 2, 0));
        }
        let keys: Vec<&str> = joysticks.devices().iter().map(|device| device.key.as_str()).collect();
        assert_eq!(keys, ["guid220", "guid220#2", "guid220#3"]);
        // The first unplugged and back again is the first once more.
        joysticks.event(&made_up_event(EVENT_REMOVED, 1, 0, 0.0));
        joysticks.add(joystick(4, Kind::Stick, 2, 2, 0));
        assert_eq!(joysticks.devices()[2].key, "guid220");
    }
}
