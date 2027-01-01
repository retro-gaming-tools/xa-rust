//! The launcher's wait for "move an axis or press a button".

use crate::bindings::{returns_to_middle, Takes};
use crate::devices::{Change, Control, Device, Direction, Input, Joysticks, Kind, FIRST_TRIGGER};
use std::time::{Duration, Instant};

/// How far an axis must move: more than a worn stick jitters, and less than its
/// way to the end. A WingMan Extreme Digital 3D pushed all the way reads 0.62
/// until it's measured (`calibrate`).
const MOVED: f32 = 0.4;
/// How long it must stay that far. The same joystick's twist jumps to -0.8 for 8
/// to 30 ms, and for up to 0.2 s in a row, whenever the stick is touched or let go.
const HELD: Duration = Duration::from_millis(400);
/// A stick's x or y is meant when it's held this much less far than the axis held
/// furthest: a hand that pushes a stick aside may turn its grip as well.
const NEARLY: f32 = 0.4;
/// How far a gamepad's trigger is pulled to count as pressed.
const PULLED: f32 = 0.5;

/// An axis during a wait.
struct Watched {
    device: u32,
    axis: u8,
    /// Where it's measured from.
    start: f32,
    /// What it read as it was first looked at. It has to leave this too: one
    /// that reads far by itself, badly measured or worn, wasn't moved.
    began: f32,
    /// How far it is from `start` now.
    moved: f32,
    /// Since when that is more than `MOVED`.
    held_since: Option<Instant>,
}

/// A wait, from `new` until `answer` or `settled` gives an input.
pub struct Capture {
    takes: Takes,
    axes: Vec<Watched>,
}

impl Capture {
    pub fn new(takes: Takes, joysticks: &Joysticks) -> Capture {
        let axes = joysticks.devices().iter().flat_map(|device| (0..device.axis_count() as u8).filter_map(|axis| Some(Watched::new(device, axis, device.axis(axis)?))));
        Capture { takes, axes: axes.collect() }
    }

    /// The input a change means, if it's the answer. An axis is only noted here:
    /// which one was meant is known once it was held (`settled`).
    pub fn answer(&mut self, change: Change, joysticks: &Joysticks) -> Option<Input> {
        self.answer_at(change, joysticks, Instant::now())
    }

    fn answer_at(&mut self, change: Change, joysticks: &Joysticks, now: Instant) -> Option<Input> {
        let input = |device: usize, control, reversed| Some(Input { device: joysticks.devices()[device].key.clone(), control, reversed });
        match (self.takes, change) {
            // A gamepad's trigger is pulled like a button, and is no axis to fly with.
            (takes, Change::Axis(index, axis)) if joysticks.devices()[index].kind == Kind::Gamepad && axis >= FIRST_TRIGGER => {
                let pulled = joysticks.devices()[index].axis(axis)? > PULLED;
                let was_pulled = self.axes.iter().any(|watched| watched.axis == axis && watched.start > PULLED);
                if was_pulled && !pulled {
                    self.axes.retain(|watched| watched.axis != axis);
                }
                (takes == Takes::Press && pulled && !was_pulled).then(|| input(index, Control::Trigger(axis - FIRST_TRIGGER), false)).flatten()
            }
            (Takes::Axis, Change::Axis(index, axis)) => {
                let device = &joysticks.devices()[index];
                let value = device.axis(axis)?;
                let place = self.axes.iter().position(|watched| (watched.device, watched.axis) == (device.id, axis)).unwrap_or_else(|| {
                    // The first word of an axis is where it rested.
                    self.axes.push(Watched::new(device, axis, device.scaled_rest(axis).unwrap_or(value)));
                    self.axes.len() - 1
                });
                let watched = &mut self.axes[place];
                watched.moved = value - watched.start;
                let far = watched.moved.abs() > MOVED && (value - watched.began).abs() > MOVED;
                watched.held_since = if far { watched.held_since.or(Some(now)) } else { None };
                None
            }
            (Takes::Press, Change::Button(index, button, true)) => input(index, Control::Button(button), false),
            (Takes::Press, Change::Hat(index, hat, position)) => {
                // A corner is two directions: wait for a clear one.
                let direction = Direction::ALL.into_iter().find(|direction| direction.bit() == position)?;
                input(index, Control::Hat(hat, direction), false)
            }
            _ => None,
        }
    }

    /// Whether an axis is far enough now, and may be held.
    pub fn moving(&self) -> bool {
        self.axes.iter().any(|watched| watched.held_since.is_some())
    }

    /// The axis that was meant, once one was held for a while: the one held
    /// furthest, or a stick's x or y held nearly as far. It is `reversed` when
    /// it's towards its lower end.
    pub fn settled(&self, joysticks: &Joysticks, now: Instant) -> Option<Input> {
        let held = |watched: &&Watched| watched.held_since.is_some_and(|since| now.saturating_duration_since(since) >= HELD);
        let furthest = |a: &&Watched, b: &&Watched| a.moved.abs().total_cmp(&b.moved.abs());
        let most = self.axes.iter().filter(held).max_by(furthest)?;
        let device = joysticks.devices().iter().find(|device| device.id == most.device)?;
        let of_stick = self.axes.iter().filter(|watched| device.kind == Kind::Stick && watched.device == device.id && watched.axis < 2 && watched.held_since.is_some());
        let meant = of_stick.max_by(furthest).filter(|own| own.moved.abs() >= most.moved.abs() - NEARLY).unwrap_or(most);
        Some(Input { device: device.key.clone(), control: Control::Axis(meant.axis), reversed: meant.moved < 0.0 })
    }

    /// How far each axis is now, for the log and the player.
    pub fn movement(&self) -> String {
        let far = self.axes.iter().filter(|watched| watched.moved.abs() > 0.1);
        far.map(|watched| format!("{} {:+.2}", Control::Axis(watched.axis).name(), watched.moved)).collect::<Vec<_>>().join(", ")
    }
}

impl Watched {
    /// A stick or a twist is measured from its middle, wherever it was as the
    /// wait began: it may just have jumped, and its way back is no movement. A
    /// throttle may lie anywhere.
    fn new(device: &Device, axis: u8, value: f32) -> Watched {
        let start = if returns_to_middle(device, axis) { 0.0 } else { value };
        Watched { device: device.id, axis, start, began: value, moved: 0.0, held_since: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::tests::joystick;
    use crate::devices::{made_up_event, EVENT_AXIS, EVENT_BUTTON_DOWN, EVENT_BUTTON_UP, EVENT_HAT};

    fn stick() -> Joysticks {
        let mut joysticks = Joysticks::default();
        joysticks.add(joystick(1, Kind::Stick, 4, 4, 1));
        joysticks
    }

    /// Follows an event and gives the wait's answer to it.
    fn after(capture: &mut Capture, joysticks: &mut Joysticks, kind: u32, number: u8, value: f32) -> Option<(Control, bool)> {
        let change = joysticks.event(&made_up_event(kind, 1, number, value))?;
        capture.answer(change, joysticks).or_else(|| capture.settled(joysticks, later())).map(|input| (input.control, input.reversed))
    }

    /// Once an axis that moved just now was held.
    fn later() -> Instant {
        Instant::now() + 2 * HELD
    }

    /// The axis a wait takes, and after how many ms, when axes move at these ms.
    /// `before` is where they were as it began.
    fn taken(before: &[(u8, f32)], moves: &[(u64, u8, f32)]) -> Option<(u64, Control)> {
        let mut joysticks = stick();
        for (axis, value) in [(0, 0.0), (1, 0.0), (2, 0.0), (3, 0.44)].iter().chain(before) {
            joysticks.event(&made_up_event(EVENT_AXIS, 1, *axis, *value));
        }
        let mut capture = Capture::new(Takes::Axis, &joysticks);
        let begin = Instant::now();
        (0..5000).find_map(|ms| {
            let now = begin + Duration::from_millis(ms);
            for (_, axis, value) in moves.iter().filter(|(at, ..)| *at == ms) {
                let change = joysticks.event(&made_up_event(EVENT_AXIS, 1, *axis, *value)).unwrap();
                assert_eq!(capture.answer_at(change, &joysticks, now), None);
            }
            capture.settled(&joysticks, now).map(|input| (ms, input.control))
        })
    }

    #[test]
    fn a_twist_that_jumps_is_not_taken_for_the_stick() {
        // As a WingMan Extreme Digital 3D sent it: the twist jumps as the hand
        // takes the stick, which reads 0.62 at its end.
        let touched = [(0, 2, -0.87), (24, 2, -0.3), (40, 2, -0.6), (56, 2, -0.1), (200, 0, 0.31), (260, 0, 0.61), (300, 2, -0.24)];
        assert_eq!(taken(&[], &touched), Some((660, Control::Axis(0))));
        // The jumps alone, up to 0.2 s in a row, as the stick is let go.
        assert_eq!(taken(&[], &[(0, 2, -0.45), (136, 2, -0.33), (144, 2, -0.72), (344, 2, -0.2), (500, 2, -0.82), (532, 2, 0.0)]), None);
        // A wait that began during a jump: its way back is no movement.
        assert_eq!(taken(&[(2, -0.78)], &[(16, 2, -0.1)]), None);
        assert_eq!(taken(&[(2, -0.78)], &[(16, 2, -0.1), (900, 0, -0.63)]), Some((1300, Control::Axis(0))));
        // Turned on purpose, it is taken.
        assert_eq!(taken(&[], &[(0, 2, -0.29), (100, 2, 0.47), (160, 2, 0.62), (200, 0, 0.07)]), Some((500, Control::Axis(2))));
    }

    #[test]
    fn an_axis_that_reads_far_by_itself_is_not_taken_until_it_moves() {
        // A twist badly measured reads all the way as the wait begins, and its
        // sensor goes on speaking.
        assert_eq!(taken(&[(2, 1.0)], &[(0, 2, 0.98), (100, 2, 1.0), (900, 2, 0.97)]), None);
        // Another axis is taken all the same, and the twist once it's moved.
        assert_eq!(taken(&[(2, 1.0)], &[(0, 2, 0.98), (10, 0, 0.7)]), Some((410, Control::Axis(0))));
        assert_eq!(taken(&[(2, 1.0)], &[(0, 2, -1.0)]), Some((400, Control::Axis(2))));
    }

    #[test]
    fn a_grip_that_turns_along_is_not_taken_for_the_stick() {
        // Turned first and further, with the stick on its way to its end.
        assert_eq!(taken(&[], &[(0, 2, 1.0), (300, 0, 0.62)]), Some((400, Control::Axis(0))));
        // Turned, with the stick giving a little.
        assert_eq!(taken(&[], &[(0, 2, 1.0), (100, 0, 0.5)]), Some((400, Control::Axis(2))));
        // Of x and y, the one held furthest.
        assert_eq!(taken(&[], &[(0, 0, 0.5), (10, 1, -1.0)]), Some((400, Control::Axis(1))));
        // A lever stays where it's put.
        assert_eq!(taken(&[], &[(0, 3, -0.5)]), Some((400, Control::Axis(3))));
    }

    #[test]
    fn an_axis_counts_once_it_moved_far() {
        let mut joysticks = stick();
        let mut capture = Capture::new(Takes::Axis, &joysticks);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 1, 0.0), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 1, 0.3), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 1, 0.8), Some((Control::Axis(1), false)));
        // Moved the other way, it's turned round.
        let mut capture = Capture::new(Takes::Axis, &joysticks);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 1, 0.4), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 1, -0.6), Some((Control::Axis(1), true)));
    }

    #[test]
    fn a_throttle_at_its_end_is_no_answer() {
        let mut joysticks = stick();
        let mut capture = Capture::new(Takes::Axis, &joysticks);
        // SDL's first word of it is where it lay.
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 3, 1.0), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 3, 0.7), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 3, 0.2), Some((Control::Axis(3), true)));
        // Nor when it was moved there before.
        joysticks.event(&made_up_event(EVENT_AXIS, 1, 3, -1.0));
        let mut capture = Capture::new(Takes::Axis, &joysticks);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 3, -0.9), None);
    }

    #[test]
    fn a_gamepads_trigger_is_pressed_and_its_sticks_move() {
        let mut pad = Joysticks::gamepad();
        // Held as the wait began, it has to be let go first.
        pad.move_gamepad_axis(5, 1.0);
        let mut capture = Capture::new(Takes::Press, &pad);
        let mut pull = |capture: &mut Capture, axis, value| {
            let change = pad.move_gamepad_axis(axis, value)?;
            capture.answer(change, &pad).map(|input| input.control)
        };
        assert_eq!(pull(&mut capture, 5, 0.9), None);
        assert_eq!(pull(&mut capture, 0, 1.0), None, "a stick is no button");
        assert_eq!(pull(&mut capture, 5, 0.0), None);
        assert_eq!(pull(&mut capture, 5, 0.7), Some(Control::Trigger(1)));
        let mut capture = Capture::new(Takes::Axis, &Joysticks::gamepad());
        assert_eq!(pull(&mut capture, 4, 1.0), None, "a trigger is no axis");
    }

    #[test]
    fn a_button_or_a_clear_hat_direction_is_pressed() {
        let mut joysticks = stick();
        let mut capture = Capture::new(Takes::Press, &joysticks);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_AXIS, 0, 1.0), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_BUTTON_UP, 2, 0.0), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_BUTTON_DOWN, 2, 1.0), Some((Control::Button(2), false)));
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_HAT, 0, 3.0), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_HAT, 0, 0.0), None);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_HAT, 0, 8.0), Some((Control::Hat(0, Direction::Left), false)));
        // A function that takes an axis takes no button.
        let mut capture = Capture::new(Takes::Axis, &joysticks);
        assert_eq!(after(&mut capture, &mut joysticks, EVENT_BUTTON_DOWN, 1, 1.0), None);
    }
}
