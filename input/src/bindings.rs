//! Which joystick control does what: a port's table of functions, the presets
//! for the joysticks that are connected, and the player's own choices, kept in
//! the settings as `joystick.NAME=INPUT` or `controller.NAME=INPUT`, one
//! `Bindings` for each.

use crate::devices::{Control, Device, Direction, Input, Joysticks, Kind};

/// Whether a function takes an axis or something that is pressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Takes {
    Axis,
    Press,
}

/// The part a control plays on any joystick, for the presets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// The main stick, left and right, and forward and back (back is positive).
    StickX,
    StickY,
    /// The throttle: one of its own, or the lever on the stick (forward is negative).
    Lever,
    /// Pedals, or the stick's twist.
    Twist,
    /// The main stick's buttons, counted from 0: the trigger first.
    Button(u8),
    /// The main stick's first hat.
    Hat(Direction),
    /// The gamepad's axes, buttons and triggers, numbered as SDL does.
    PadAxis(u8),
    PadButton(u8),
    PadTrigger(u8),
}

/// What a function is on until the player chooses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Preset {
    pub role: Role,
    pub reversed: bool,
}

impl Preset {
    pub const fn on(role: Role) -> Option<Preset> {
        Some(Preset { role, reversed: false })
    }

    pub const fn reversed(role: Role) -> Option<Preset> {
        Some(Preset { role, reversed: true })
    }
}

/// One thing a game does, as a port's table lists it. An axis function reads 1
/// all the way to what `prompt` asks for.
pub struct Function {
    /// The name it's saved under.
    pub name: &'static str,
    /// The launcher's label.
    pub label: &'static str,
    pub takes: Takes,
    /// For an axis, which way to move it when the player assigns one, such as
    /// "Push it forward": that direction becomes the function's 1.
    pub prompt: &'static str,
    /// With a throttle connected, and without one.
    pub with_lever: Option<Preset>,
    pub without_lever: Option<Preset>,
    /// On the gamepad.
    pub on_gamepad: Option<Preset>,
}

/// What the player chose for a function.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Choice {
    /// Nothing: the preset for whatever is connected.
    #[default]
    Preset,
    /// Off.
    Nothing,
    Input(Input),
}

/// Far enough from the middle to be a lever that stays where it's put.
const OFF_CENTRE: f32 = 0.25;

/// Where the parts are on the joysticks connected.
#[derive(Default, Debug, PartialEq)]
struct Layout {
    stick: Option<usize>,
    lever: Option<(usize, u8)>,
    twist: Option<(usize, u8)>,
    gamepad: Option<usize>,
}

/// The first of these axes that the device has, one that rests off the centre
/// before the others.
fn lever_among(device: &Device, axes: &[u8]) -> Option<u8> {
    let has = |axis: &&u8| (**axis as usize) < device.axis_count();
    let off_centre = |axis: &&u8| device.rest(**axis).is_some_and(|rest| rest.abs() > OFF_CENTRE);
    axes.iter().filter(has).find(off_centre).or_else(|| axes.iter().find(has)).copied()
}

/// The lever and the twist on a stick. SDL only numbers the axes, so this goes
/// by how sticks usually order them: x and y, then the twist and the lever (four
/// axes, such as a T.16000M or an Extreme 3D Pro) or the lever and, last, the
/// twist (six or more, such as an X52). An axis that rests at an end is no
/// twist, which tells apart the four-axis sticks that have them the other way
/// round, and a third axis alone.
fn lever_and_twist(stick: &Device) -> (Option<u8>, Option<u8>) {
    let rests_off_centre = |axis: u8| stick.rest(axis).is_some_and(|rest| rest.abs() > OFF_CENTRE);
    match stick.axis_count() {
        0..=2 => (None, None),
        3 if rests_off_centre(2) => (Some(2), None),
        3 => (None, Some(2)),
        4 | 5 if rests_off_centre(2) && !rests_off_centre(3) => (Some(2), Some(3)),
        4 | 5 => (Some(3), Some(2)),
        _ => (Some(2), Some(5)),
    }
}

/// Whether an axis springs back to its middle, as a stick and a twist do. For
/// other devices' axes that isn't known.
pub fn returns_to_middle(device: &Device, axis: u8) -> bool {
    match device.kind {
        Kind::Stick => axis < 2 || lever_and_twist(device).1 == Some(axis),
        Kind::Gamepad => axis < crate::devices::FIRST_TRIGGER,
        _ => false,
    }
}

impl Function {
    /// Which way round an axis usually is for this function, from its presets: a
    /// stick pushed away reads low, and flies forward. A player asked to move an
    /// axis moves it either way, whatever the prompt says, so that tells nothing.
    pub fn usually_reversed(&self) -> bool {
        [self.with_lever, self.without_lever, self.on_gamepad].into_iter().flatten().next().is_some_and(|preset| preset.reversed)
    }
}

/// An axis as the player knows it, with its number: `twist (axis 3)`. SDL only
/// numbers them, so the word is the guess the presets go by, and an axis with
/// none is just its number. Saved settings have `Control::name` instead.
pub fn axis_name(device: &Device, axis: u8) -> String {
    let word = match device.kind {
        Kind::Stick => {
            let (lever, twist) = lever_and_twist(device);
            match axis {
                0 => "stick x",
                1 => "stick y",
                _ if lever == Some(axis) => "throttle",
                _ if twist == Some(axis) => "twist",
                _ => "",
            }
        }
        Kind::Throttle if lever_among(device, OWN_LEVER) == Some(axis) => "throttle",
        Kind::Pedals if rudder_of(device) == Some(axis) => "rudder",
        _ => "",
    };
    let number = Control::Axis(axis).name();
    if word.is_empty() { number } else { format!("{word} ({number})") }
}

/// A throttle's own first two axes are often a small stick for the thumb.
const OWN_LEVER: &[u8] = &[2, 0, 3, 1];

/// The toe brakes come first on pedals, the rudder last.
fn rudder_of(pedals: &Device) -> Option<u8> {
    (pedals.axis_count().min(3) as u8).checked_sub(1)
}

impl Layout {
    fn of(joysticks: &Joysticks) -> Layout {
        let devices = joysticks.devices();
        let first = |kind: Kind| devices.iter().position(|device| device.kind == kind);
        let stick = first(Kind::Stick);
        let (on_stick_lever, on_stick_twist) = stick.map_or((None, None), |index| lever_and_twist(&devices[index]));
        let own_lever = first(Kind::Throttle).and_then(|index| Some((index, lever_among(&devices[index], OWN_LEVER)?)));
        let rudder = first(Kind::Pedals).and_then(|index| Some((index, rudder_of(&devices[index])?)));
        Layout {
            stick,
            lever: own_lever.or(stick.zip(on_stick_lever)),
            twist: rudder.or(stick.zip(on_stick_twist)),
            gamepad: first(Kind::Gamepad),
        }
    }

    fn control(&self, role: Role, devices: &[Device]) -> Option<(usize, Control)> {
        let stick = self.stick.map(|index| (index, &devices[index]));
        match role {
            Role::StickX | Role::StickY => {
                let axis = if role == Role::StickX { 0 } else { 1 };
                stick.filter(|(_, device)| device.axis_count() > axis as usize).map(|(index, _)| (index, Control::Axis(axis)))
            }
            Role::Lever => self.lever.map(|(index, axis)| (index, Control::Axis(axis))),
            Role::Twist => self.twist.map(|(index, axis)| (index, Control::Axis(axis))),
            Role::Button(button) => stick.filter(|(_, device)| device.button_count() > button as usize).map(|(index, _)| (index, Control::Button(button))),
            Role::Hat(direction) => stick.filter(|(_, device)| device.has_hat()).map(|(index, _)| (index, Control::Hat(0, direction))),
            Role::PadAxis(axis) => self.gamepad.map(|index| (index, Control::Axis(axis))),
            Role::PadButton(button) => self.gamepad.map(|index| (index, Control::Button(button))),
            Role::PadTrigger(trigger) => self.gamepad.map(|index| (index, Control::Trigger(trigger))),
        }
    }
}

/// A port's functions and what the player chose for them.
pub struct Bindings {
    /// The settings' lines start with this, such as `joystick.`.
    setting: &'static str,
    functions: &'static [Function],
    choices: Vec<Choice>,
}

const NOTHING: &str = "none";

impl Bindings {
    pub fn new(setting: &'static str, functions: &'static [Function]) -> Bindings {
        Bindings { setting, functions, choices: vec![Choice::Preset; functions.len()] }
    }

    pub fn functions(&self) -> &'static [Function] {
        self.functions
    }

    pub fn choice(&self, index: usize) -> &Choice {
        &self.choices[index]
    }

    /// What each function is on now, with the joysticks that are connected.
    pub fn inputs(&self, joysticks: &Joysticks) -> Vec<Option<Input>> {
        let layout = Layout::of(joysticks);
        let devices = joysticks.devices();
        self.functions
            .iter()
            .zip(&self.choices)
            .map(|(function, choice)| match choice {
                Choice::Nothing => None,
                Choice::Input(input) => Some(input.clone()),
                Choice::Preset => {
                    let preset = if layout.gamepad.is_some() {
                        function.on_gamepad
                    } else if layout.lever.is_some() {
                        function.with_lever
                    } else {
                        function.without_lever
                    }?;
                    let (device, control) = layout.control(preset.role, devices)?;
                    let input = Input { device: devices[device].key.clone(), control, reversed: preset.reversed };
                    // A control the player gave to something else doesn't do two things.
                    let taken = self.choices.iter().any(|other| matches!(other, Choice::Input(other) if other.device == input.device && other.control == input.control));
                    (!taken).then_some(input)
                }
            })
            .collect()
    }

    /// Gives a function a control. Another function the player had put on it is left with none.
    pub fn set(&mut self, index: usize, input: Input) {
        for choice in &mut self.choices {
            if matches!(choice, Choice::Input(other) if other.device == input.device && other.control == input.control) {
                *choice = Choice::Nothing;
            }
        }
        self.choices[index] = Choice::Input(input);
    }

    /// Turns a function off.
    pub fn clear(&mut self, index: usize) {
        self.choices[index] = Choice::Nothing;
    }

    /// Turns a function's axis round. False when it has none.
    pub fn reverse(&mut self, index: usize, joysticks: &Joysticks) -> bool {
        let Some(Some(mut input)) = self.inputs(joysticks).into_iter().nth(index) else { return false };
        if !matches!(input.control, Control::Axis(_)) {
            return false;
        }
        input.reversed = !input.reversed;
        self.choices[index] = Choice::Input(input);
        true
    }

    /// Puts every function back to its preset.
    pub fn reset(&mut self) {
        self.choices.fill(Choice::Preset);
    }

    /// Reads one settings line's key and value; true when it was a function's.
    /// A value that makes no sense leaves the preset.
    pub fn read_setting(&mut self, name: &str, value: &str) -> bool {
        let Some(name) = name.strip_prefix(self.setting) else { return false };
        if let Some(index) = self.functions.iter().position(|function| function.name == name) {
            let value = value.trim();
            if value.eq_ignore_ascii_case(NOTHING) {
                self.choices[index] = Choice::Nothing;
            } else if let Some(input) = Input::from_saved(value).filter(|input| fits(self.functions[index].takes, input.control)) {
                self.choices[index] = Choice::Input(input);
            }
        }
        true
    }

    /// The settings' lines, one for each function the player changed.
    pub fn setting_lines(&self) -> String {
        let setting = self.setting;
        let line = |(function, choice): (&Function, &Choice)| match choice {
            Choice::Preset => String::new(),
            Choice::Nothing => format!("{setting}{}={NOTHING}\n", function.name),
            Choice::Input(input) => format!("{setting}{}={}\n", function.name, input.saved()),
        };
        self.functions.iter().zip(&self.choices).map(line).collect()
    }
}

/// Whether a control can be given to a function of this kind.
pub fn fits(takes: Takes, control: Control) -> bool {
    matches!(control, Control::Axis(_)) == (takes == Takes::Axis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::tests::joystick;
    use crate::devices::{made_up_event, EVENT_AXIS};

    const FUNCTIONS: &[Function] = &[
        Function { name: "forward", label: "Forward", takes: Takes::Axis, prompt: "", with_lever: Preset::reversed(Role::Lever), without_lever: Preset::reversed(Role::StickY), on_gamepad: Preset::reversed(Role::PadAxis(1)) },
        Function { name: "turn", label: "Turn", takes: Takes::Axis, prompt: "", with_lever: Preset::on(Role::StickX), without_lever: Preset::on(Role::StickX), on_gamepad: Preset::on(Role::PadAxis(2)) },
        Function { name: "strafe", label: "Strafe", takes: Takes::Axis, prompt: "", with_lever: Preset::on(Role::Twist), without_lever: Preset::on(Role::Twist), on_gamepad: Preset::on(Role::PadAxis(0)) },
        Function { name: "fire", label: "Fire", takes: Takes::Press, prompt: "", with_lever: Preset::on(Role::Button(0)), without_lever: Preset::on(Role::Button(0)), on_gamepad: Preset::on(Role::PadTrigger(1)) },
        Function { name: "look", label: "Look", takes: Takes::Press, prompt: "", with_lever: Preset::on(Role::Hat(Direction::Up)), without_lever: None, on_gamepad: None },
    ];

    fn connected(devices: &[(Kind, usize, usize, usize)]) -> Joysticks {
        let mut joysticks = Joysticks::default();
        for (index, (kind, axes, buttons, hats)) in devices.iter().enumerate() {
            joysticks.add(joystick(index as u32, *kind, *axes, *buttons, *hats));
        }
        joysticks
    }

    fn controls(bindings: &Bindings, joysticks: &Joysticks) -> Vec<Option<(String, Control)>> {
        bindings.inputs(joysticks).into_iter().map(|input| input.map(|input| (input.device, input.control))).collect()
    }

    #[test]
    fn a_stick_with_a_lever_flies_forward_on_it() {
        let bindings = Bindings::new("joystick.", FUNCTIONS);
        let joysticks = connected(&[(Kind::Stick, 4, 12, 1)]);
        let on = |control| Some(("guid4121".to_string(), control));
        assert_eq!(controls(&bindings, &joysticks), [on(Control::Axis(3)), on(Control::Axis(0)), on(Control::Axis(2)), on(Control::Button(0)), on(Control::Hat(0, Direction::Up))]);
        // Pushed away from the player, which reads -1, is forward.
        let forward = bindings.inputs(&joysticks)[0].clone().unwrap();
        let mut joysticks = joysticks;
        joysticks.event(&made_up_event(EVENT_AXIS, 0, 3, -1.0));
        assert_eq!(joysticks.value(&forward), 1.0);
    }

    #[test]
    fn a_plain_stick_flies_forward_by_itself() {
        let bindings = Bindings::new("joystick.", FUNCTIONS);
        let on = |control| Some(("guid240".to_string(), control));
        assert_eq!(controls(&bindings, &connected(&[(Kind::Stick, 2, 4, 0)])), [on(Control::Axis(1)), on(Control::Axis(0)), None, on(Control::Button(0)), None]);
    }

    #[test]
    fn an_axis_that_rests_at_an_end_is_the_lever() {
        // SDL's first value of an axis is where it rested.
        let resting = |axes: usize, rests: &[(u8, f32)]| {
            let mut joysticks = connected(&[(Kind::Stick, axes, 4, 0)]);
            for (axis, value) in rests {
                joysticks.event(&made_up_event(EVENT_AXIS, 0, *axis, *value));
            }
            lever_and_twist(&joysticks.devices()[0])
        };
        assert_eq!(resting(3, &[]), (None, Some(2)));
        assert_eq!(resting(3, &[(2, 1.0)]), (Some(2), None));
        assert_eq!(resting(4, &[]), (Some(3), Some(2)));
        assert_eq!(resting(4, &[(2, 0.01), (3, 1.0)]), (Some(3), Some(2)));
        // A Logitech WingMan Extreme Digital 3D as it lay on the desk (2026-12-25).
        assert_eq!(resting(4, &[(0, 0.0), (1, -0.02), (2, 0.04), (3, -0.46)]), (Some(3), Some(2)));
        assert_eq!(resting(4, &[(2, -1.0), (3, 0.0)]), (Some(2), Some(3)));
        assert_eq!(resting(7, &[]), (Some(2), Some(5)));
    }

    #[test]
    fn a_function_knows_its_usual_way_round() {
        let reversed = |name: &str| FUNCTIONS.iter().find(|function| function.name == name).unwrap().usually_reversed();
        assert!(reversed("forward"));
        assert!(!reversed("turn") && !reversed("strafe"));
    }

    #[test]
    fn axes_are_named_by_what_they_are() {
        let names = |kind, axes| {
            let joysticks = connected(&[(kind, axes, 4, 1)]);
            (0..axes as u8).map(|axis| axis_name(&joysticks.devices()[0], axis)).collect::<Vec<_>>()
        };
        // The user's WingMan: they took "axis 3" for its x axis, and it's the twist.
        assert_eq!(names(Kind::Stick, 4), ["stick x (axis 1)", "stick y (axis 2)", "twist (axis 3)", "throttle (axis 4)"]);
        assert_eq!(names(Kind::Stick, 2), ["stick x (axis 1)", "stick y (axis 2)"]);
        assert_eq!(names(Kind::Throttle, 3), ["axis 1", "axis 2", "throttle (axis 3)"]);
        assert_eq!(names(Kind::Pedals, 3), ["axis 1", "axis 2", "rudder (axis 3)"]);
        assert_eq!(names(Kind::Other, 2), ["axis 1", "axis 2"]);
    }

    #[test]
    fn a_throttle_and_pedals_go_before_the_sticks_own() {
        let bindings = Bindings::new("joystick.", FUNCTIONS);
        let joysticks = connected(&[(Kind::Pedals, 3, 0, 0), (Kind::Throttle, 6, 14, 1), (Kind::Stick, 4, 16, 1)]);
        let inputs = controls(&bindings, &joysticks);
        assert_eq!(inputs[0], Some(("guid6141".to_string(), Control::Axis(2))));
        assert_eq!(inputs[1], Some(("guid4161".to_string(), Control::Axis(0))));
        assert_eq!(inputs[2], Some(("guid300".to_string(), Control::Axis(2))));
        // A pair of levers with no small stick: the first one.
        let mut joysticks = connected(&[(Kind::Throttle, 5, 14, 0)]);
        joysticks.event(&made_up_event(EVENT_AXIS, 0, 0, 1.0));
        assert_eq!(Layout::of(&joysticks).lever, Some((0, 0)));
    }

    #[test]
    fn nothing_connected_and_other_devices_do_nothing() {
        let bindings = Bindings::new("joystick.", FUNCTIONS);
        assert!(bindings.inputs(&Joysticks::default()).iter().all(Option::is_none));
        assert!(bindings.inputs(&connected(&[(Kind::Other, 4, 12, 1)])).iter().all(Option::is_none));
    }

    #[test]
    fn the_gamepad_has_presets_and_settings_of_its_own() {
        let mut bindings = Bindings::new("controller.", FUNCTIONS);
        let mut pad = Joysticks::gamepad();
        let on = |control| Some(("gamepad".to_string(), control));
        assert_eq!(controls(&bindings, &pad), [on(Control::Axis(1)), on(Control::Axis(2)), on(Control::Axis(0)), on(Control::Trigger(1)), None]);
        // A trigger can be given to something pressed, a stick's axis can't.
        assert!(fits(Takes::Press, Control::Trigger(0)) && !fits(Takes::Axis, Control::Trigger(0)));
        bindings.set(4, Input { device: "gamepad".to_string(), control: Control::Trigger(1), reversed: false });
        assert_eq!(bindings.setting_lines(), "controller.look=gamepad: trigger 2\n");
        assert_eq!(controls(&bindings, &pad)[3], None, "firing gave the trigger up");
        assert!(!bindings.read_setting("joystick.look", "none"));
        pad.move_gamepad_axis(5, 0.8);
        assert_eq!(pad.value(bindings.inputs(&pad)[4].as_ref().unwrap()), 0.8);
    }

    #[test]
    fn a_choice_wins_and_no_control_does_two_things() {
        let mut bindings = Bindings::new("joystick.", FUNCTIONS);
        let joysticks = connected(&[(Kind::Stick, 4, 12, 1)]);
        let axis = |axis| Input { device: "guid4121".to_string(), control: Control::Axis(axis), reversed: false };
        // Turning on the twist: strafing, there by its preset, gives it up.
        bindings.set(1, axis(2));
        let inputs = bindings.inputs(&joysticks);
        assert_eq!((inputs[1].clone(), inputs[2].clone()), (Some(axis(2)), None));
        // And one the player had put there too.
        bindings.set(2, axis(2));
        assert_eq!(bindings.choice(1), &Choice::Nothing);
        assert_eq!(bindings.inputs(&joysticks)[2], Some(axis(2)));
        bindings.reset();
        assert_eq!(bindings.inputs(&joysticks)[1], Some(axis(0)));
    }

    #[test]
    fn an_axis_turns_round_and_back() {
        let mut bindings = Bindings::new("joystick.", FUNCTIONS);
        let joysticks = connected(&[(Kind::Stick, 4, 12, 1)]);
        assert!(bindings.reverse(1, &joysticks));
        assert!(bindings.inputs(&joysticks)[1].as_ref().unwrap().reversed);
        assert!(bindings.reverse(1, &joysticks));
        assert!(!bindings.inputs(&joysticks)[1].as_ref().unwrap().reversed);
        // A button has no other way round, and a function without a control neither.
        assert!(!bindings.reverse(3, &joysticks));
        bindings.clear(1);
        assert!(!bindings.reverse(1, &joysticks));
    }

    #[test]
    fn choices_are_kept_and_presets_are_not_written() {
        let mut bindings = Bindings::new("joystick.", FUNCTIONS);
        assert_eq!(bindings.setting_lines(), "");
        bindings.set(0, Input { device: "g#2".to_string(), control: Control::Axis(1), reversed: true });
        bindings.clear(3);
        let lines = bindings.setting_lines();
        assert_eq!(lines, "joystick.forward=g#2: axis 2, reversed\njoystick.fire=none\n");
        let mut read = Bindings::new("joystick.", FUNCTIONS);
        for line in lines.lines() {
            let (name, value) = line.split_once('=').unwrap();
            assert!(read.read_setting(name, value));
        }
        assert_eq!(read.choices, bindings.choices);
        assert!(!read.read_setting("hotkey.vsync", "F9"));
        // Nonsense, a function that's gone, and a button for an axis leave the presets.
        let mut read = Bindings::new("joystick.", FUNCTIONS);
        for (name, value) in [("joystick.turn", "what"), ("joystick.gone", "g: axis 1"), ("joystick.turn", "g: button 1"), ("joystick.fire", "g: axis 1")] {
            assert!(read.read_setting(name, value));
        }
        assert!(read.choices.iter().all(|choice| *choice == Choice::Preset));
    }

    #[test]
    fn a_choice_waits_for_its_joystick() {
        let mut bindings = Bindings::new("joystick.", FUNCTIONS);
        let away = Input { device: "elsewhere".to_string(), control: Control::Axis(0), reversed: false };
        bindings.set(1, away.clone());
        let joysticks = connected(&[(Kind::Stick, 4, 12, 1)]);
        // Kept, reads 0, and isn't replaced by the preset of another joystick.
        assert_eq!(bindings.inputs(&joysticks)[1], Some(away.clone()));
        assert_eq!(joysticks.value(&away), 0.0);
        assert!(joysticks.device_of(&away).is_none());
    }
}
