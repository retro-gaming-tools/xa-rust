//! What a joystick's axes really read: how far each one goes, where its middle
//! is, and whether its sensor jumps. SDL only scales an axis by the range the
//! driver names, and an old stick reaches part of that (a WingMan Extreme
//! Digital 3D two thirds), so the player can have it measured (`Measure`).
//!
//! Nothing here knows a certain joystick. One that was never measured reads as
//! SDL has it.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long an axis must stay at its end for that to count: longer than a worn
/// sensor's jumps, so none of them is taken for the end.
const HOLD: Duration = Duration::from_millis(250);
/// A jump is a place this far from where the axis was `JUMP_HALF` before, and is
/// again `JUMP_HALF` later. No hand moves an axis there and back in that time.
const JUMP: f32 = 0.25;
const JUMP_HALF: Duration = Duration::from_millis(60);
/// So many of them, and the axis is taken for one that jumps.
const JUMPS: u32 = 3;
/// An axis moved less than this, of the 2 from end to end, wasn't moved on purpose.
const LEAST_WAY: f32 = 0.5;
/// How much of the way to the end counts as all of it: a hand doesn't always
/// push as hard as it did for the measurement.
const NEARLY_ALL: f32 = 0.97;
/// An axis that rests this near where it was as the measuring began wasn't
/// held there: a spring brings it back that closely.
const SAME: f32 = 0.15;
/// The share of the way around the middle that reads 0.
const DEAD: f32 = 0.05;
/// The same for an axis that jumps, whose filter leaves some of it.
const DEAD_WHEN_JUMPING: f32 = 0.3;
/// Of an axis that jumps, the reading nearest the middle over this time counts.
/// A turn begins that much later.
const FILTER: Duration = Duration::from_millis(120);
/// After the stick was let go: how long it may swing, and is then watched.
const SWING: Duration = Duration::from_millis(1500);
const REST: Duration = Duration::from_millis(1500);

/// What was measured of one axis, as SDL's values from -1 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Range {
    pub low: f32,
    pub middle: f32,
    pub high: f32,
    pub jumps: bool,
}

impl Range {
    /// Where the axis is, from -1 at its lower end to 1 at its upper one.
    pub fn scaled(&self, value: f32) -> f32 {
        let way = if value < self.middle { self.middle - self.low } else { self.high - self.middle };
        let part = (value - self.middle) / way / NEARLY_ALL;
        let dead = if self.jumps { DEAD_WHEN_JUMPING } else { DEAD };
        ((part.abs().min(1.0) - dead) / (1.0 - dead)).max(0.0).copysign(part)
    }

    /// As it's saved: `-0.612 -0.018 0.617`, with ` jumps` for one that does.
    fn saved(&self) -> String {
        format!("{:.3} {:.3} {:.3}{}", self.low, self.middle, self.high, if self.jumps { " jumps" } else { "" })
    }

    fn from_saved(text: &str) -> Option<Range> {
        let mut words = text.split_whitespace();
        let mut number = || words.next()?.parse::<f32>().ok().filter(|number| (-1.0..=1.0).contains(number));
        let (low, middle, high) = (number()?, number()?, number()?);
        let jumps = match words.next() {
            None => false,
            Some("jumps") if words.next().is_none() => true,
            Some(_) => return None,
        };
        // Room on both sides, or it would be divided by nothing.
        (middle - low > 0.05 && high - middle > 0.05).then_some(Range { low, middle, high, jumps })
    }
}

/// What was measured of a device's axes; `None` for one that wasn't moved.
pub type Ranges = Vec<Option<Range>>;

/// As a settings line has it: `axis 1: LOW MIDDLE HIGH, axis 3: ... jumps`.
pub fn saved(ranges: &Ranges) -> String {
    let measured = ranges.iter().enumerate().filter_map(|(axis, range)| Some(format!("axis {}: {}", axis + 1, (*range)?.saved())));
    measured.collect::<Vec<_>>().join(", ")
}

/// Reads such a line. An axis that makes no sense is left as SDL has it.
pub fn from_saved(text: &str) -> Ranges {
    let mut ranges = Ranges::new();
    for part in text.split(',') {
        let read = || {
            let (axis, range) = part.trim().strip_prefix("axis ")?.split_once(':')?;
            let axis = axis.trim().parse::<u8>().ok()?.checked_sub(1)? as usize;
            Some((axis, Range::from_saved(range)?))
        };
        if let Some((axis, range)) = read() {
            if ranges.len() <= axis {
                ranges.resize(axis + 1, None);
            }
            ranges[axis] = Some(range);
        }
    }
    ranges
}

/// The last readings of an axis, each in force until the next one came: an axis
/// that doesn't move sends none.
#[derive(Clone, Default, Debug)]
pub struct Recent(VecDeque<(Instant, f32)>);

impl Recent {
    pub fn push(&mut self, now: Instant, value: f32) {
        self.0.push_back((now, value));
    }

    /// Forgets what is no longer in force after `before`.
    fn forget(&mut self, before: Instant) {
        while self.0.get(1).is_some_and(|(at, _)| *at <= before) {
            self.0.pop_front();
        }
    }

    /// The reading in force at a time, if it goes back that far.
    fn at(&self, time: Instant) -> Option<f32> {
        self.0.iter().take_while(|(at, _)| *at <= time).last().map(|(_, value)| *value)
    }

    /// Every reading in force since then.
    fn since(&self, time: Instant) -> impl Iterator<Item = f32> + '_ {
        let first = self.0.iter().take_while(|(at, _)| *at <= time).count().saturating_sub(1);
        self.0.iter().skip(first).map(|(_, value)| *value)
    }

    /// Follows a jumping axis: keeps as much as the filter needs.
    pub(crate) fn follow(&mut self, now: Instant, value: f32) {
        self.push(now, value);
        if let Some(before) = now.checked_sub(FILTER) {
            self.forget(before);
        }
    }

    /// The reading nearest the middle over the filter's time.
    pub(crate) fn steadied(&self, now: Instant, middle: f32) -> Option<f32> {
        let since = now.checked_sub(FILTER)?;
        self.since(since).min_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()))
    }

    /// Whether `steadied` may still change without another reading.
    pub(crate) fn settling(&self, now: Instant) -> bool {
        self.0.back().is_some_and(|(at, _)| now.saturating_duration_since(*at) <= 2 * FILTER) && self.0.len() > 1
    }
}

/// One axis while it's measured.
struct Watched {
    device: usize,
    axis: usize,
    recent: Recent,
    /// Where it was as the measuring began, if it had said.
    start: Option<f32>,
    /// The furthest places it was held at.
    low: f32,
    high: f32,
    jumps: u32,
    /// Where it was after it was let go, by how long.
    resting: Vec<f32>,
}

impl Watched {
    /// Takes the ends and the jumps from the last moments.
    fn watch(&mut self, now: Instant) {
        let Some(since) = now.checked_sub(HOLD) else { return };
        self.recent.forget(since);
        // Only once it's known for the whole time.
        if self.recent.at(since).is_none() {
            return;
        }
        self.low = self.low.min(self.recent.since(since).fold(f32::MIN, f32::max));
        self.high = self.high.max(self.recent.since(since).fold(f32::MAX, f32::min));
        if let (Some(before), Some(between), Some(after)) = (self.recent.at(now - 2 * JUMP_HALF), self.recent.at(now - JUMP_HALF), self.recent.at(now)) {
            let (from, back) = (between - before, between - after);
            self.jumps += (from.min(back) > JUMP || from.max(back) < -JUMP) as u32;
        }
    }

    fn moved(&self) -> bool {
        self.high - self.low >= LEAST_WAY
    }

    /// What was found out. `springs` is whether it goes back to its middle when
    /// let go; of the others that isn't known, and one that rests about halfway
    /// is taken for one that does.
    fn range(&self, springs: bool) -> Option<Range> {
        if !self.moved() {
            return None;
        }
        let mut resting = self.resting.clone();
        resting.sort_by(f32::total_cmp);
        let halfway = (self.low + self.high) / 2.0;
        let part = |rest: f32| (rest - self.low) / (self.high - self.low);
        let near = if springs { 0.2..=0.8 } else { 0.4..=0.6 };
        let jumps = self.jumps >= JUMPS;
        let rest = resting.get(resting.len() / 2).copied();
        let middle = match rest {
            Some(rest) if near.contains(&part(rest)) => rest,
            // At an end, and where it was before: it was moved to one side only,
            // and halfway would read as pushed while it's left alone. The other
            // side is taken to go as far.
            Some(rest) if springs && self.start.is_some_and(|start| (start - rest).abs() < SAME) => {
                let way = (self.high - rest).max(rest - self.low);
                return Some(Range { low: (rest - way).max(-1.0), middle: rest, high: (rest + way).min(1.0), jumps });
            }
            _ => halfway,
        };
        Some(Range { low: self.low, middle, high: self.high, jumps })
    }
}

/// How far a measurement is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    /// The player moves every axis to both ends.
    Ends,
    /// The player let go, and the middles are taken.
    Rest(Instant),
    Done,
}

/// Measures every axis of the joysticks connected. The caller hands it each
/// reading (`moved`) and calls `tick` as often as it draws.
pub struct Measure {
    stage: Stage,
    axes: Vec<Watched>,
}

impl Measure {
    /// `now_at` is what every device's axes read now, for those that said so.
    pub fn new(now: Instant, now_at: &[Vec<Option<f32>>]) -> Measure {
        let mut axes = Vec::new();
        for (device, values) in now_at.iter().enumerate() {
            for (axis, value) in values.iter().enumerate() {
                let mut recent = Recent::default();
                if let Some(value) = value {
                    recent.push(now, *value);
                }
                axes.push(Watched { device, axis, recent, start: *value, low: 1.0, high: -1.0, jumps: 0, resting: Vec::new() });
            }
        }
        Measure { stage: Stage::Ends, axes }
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// An axis read this value, as SDL has it.
    pub fn moved(&mut self, now: Instant, device: usize, axis: u8, value: f32) {
        if let Some(watched) = self.axes.iter_mut().find(|watched| (watched.device, watched.axis) == (device, axis as usize)) {
            watched.recent.push(now, value);
            if self.stage == Stage::Ends {
                watched.watch(now);
            }
        }
    }

    /// The player has moved everything, and lets go.
    pub fn ends_done(&mut self, now: Instant) {
        if self.stage == Stage::Ends {
            self.stage = Stage::Rest(now);
        }
    }

    /// Goes on with time alone: an axis held still sends nothing.
    pub fn tick(&mut self, now: Instant) {
        match self.stage {
            Stage::Ends => self.axes.iter_mut().for_each(|watched| watched.watch(now)),
            Stage::Rest(since) => {
                let passed = now.saturating_duration_since(since);
                if passed >= SWING {
                    for watched in &mut self.axes {
                        watched.resting.extend(watched.recent.at(now));
                    }
                }
                if passed >= SWING + REST {
                    self.stage = Stage::Done;
                }
            }
            Stage::Done => {}
        }
    }

    /// How many axes were moved far enough so far, and how many there are.
    pub fn progress(&self) -> (usize, usize) {
        (self.axes.iter().filter(|watched| watched.moved()).count(), self.axes.len())
    }

    /// What was measured of a device. `springs` says of each axis whether it
    /// goes back to its middle by itself.
    pub fn ranges(&self, device: usize, springs: impl Fn(u8) -> bool) -> Ranges {
        self.axes.iter().filter(|watched| watched.device == device).map(|watched| watched.range(springs(watched.axis as u8))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: u64 = 8;

    /// An axis moved as `path` says, (ms, value) with straight lines between,
    /// and jumps put over it: (at ms, for ms, value). Measured for its whole
    /// way, then let go to rest at `rest`.
    fn measured(path: &[(u64, f32)], jumps: &[(u64, u64, f32)], rest: f32, springs: bool) -> Option<Range> {
        let begin = Instant::now();
        let mut measure = Measure::new(begin, &[vec![Some(path[0].1)]]);
        let place = |ms: u64| {
            if let Some((.., value)) = jumps.iter().find(|(at, long, _)| (*at..at + long).contains(&ms)) {
                return *value;
            }
            let next = path.iter().position(|(at, _)| *at > ms).unwrap_or(path.len());
            match (path.get(next.wrapping_sub(1)), path.get(next)) {
                (Some((from, a)), Some((to, b))) => a + (b - a) * (ms - from) as f32 / (to - from) as f32,
                (Some((_, a)), None) => *a,
                _ => path[0].1,
            }
        };
        let end = path.last().unwrap().0;
        let mut last = path[0].1;
        for ms in (0..=end).step_by(STEP as usize) {
            let now = begin + Duration::from_millis(ms);
            // As a real one: it only speaks when it reads something else.
            if place(ms) != last {
                last = place(ms);
                measure.moved(now, 0, 0, last);
            }
            measure.tick(now);
        }
        let mut now = begin + Duration::from_millis(end);
        measure.ends_done(now);
        measure.moved(now, 0, 0, rest);
        while measure.stage() != Stage::Done {
            now += Duration::from_millis(16);
            measure.tick(now);
        }
        measure.ranges(0, |_| springs)[0]
    }

    /// To the left end, to the right one and back, each held for a second.
    fn both_ends(low: f32, high: f32) -> Vec<(u64, f32)> {
        vec![(0, 0.0), (500, 0.0), (700, low), (1700, low), (2100, high), (3100, high), (3300, 0.0), (4000, 0.0)]
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.02
    }

    #[test]
    fn a_stick_that_reaches_two_thirds_is_scaled_to_all_of_it() {
        let range = measured(&both_ends(-0.61, 0.66), &[], -0.02, true).unwrap();
        assert!(close(range.low, -0.61) && close(range.high, 0.66) && close(range.middle, -0.02) && !range.jumps, "{range:?}");
        assert_eq!((range.scaled(-0.61), range.scaled(0.66), range.scaled(-0.02)), (-1.0, 1.0, 0.0));
        // Not pushed quite as hard, it is still all the way; about the middle it's still.
        assert_eq!(range.scaled(0.65), 1.0);
        assert_eq!(range.scaled(0.0), 0.0);
        assert!(close(range.scaled(0.32), 0.5), "{}", range.scaled(0.32));
        // Further than it was measured is no more than all.
        assert_eq!((range.scaled(1.0), range.scaled(-1.0)), (1.0, -1.0));
    }

    #[test]
    fn a_stick_that_reaches_everything_keeps_it() {
        let range = measured(&both_ends(-1.0, 1.0), &[], 0.0, true).unwrap();
        assert_eq!((range.low, range.middle, range.high, range.jumps), (-1.0, 0.0, 1.0, false));
        assert!(close(range.scaled(0.5), 0.49));
    }

    #[test]
    fn a_sensors_jumps_are_no_end_and_are_noticed() {
        // As a WingMan's twist: to -0.95 for 8 to 30 ms and in bursts of 0.2 s,
        // while its end is -0.58.
        let jumps = [(520, 8, -0.95), (900, 24, -0.95), (1900, 200, -0.8), (2500, 16, -0.95), (2700, 30, -0.9), (3500, 24, -0.95), (3700, 200, -0.7)];
        let range = measured(&both_ends(-0.58, 0.57), &jumps, -0.02, true).unwrap();
        assert!(close(range.low, -0.58) && close(range.high, 0.57) && range.jumps, "{range:?}");
        // Thrown to an end and back by hand, an axis doesn't jump.
        let thrown = [(0, 0.0), (300, 0.0), (380, 1.0), (700, 1.0), (780, -1.0), (1100, -1.0), (1180, 1.0), (1500, 1.0), (1580, 0.0), (2000, 0.0)];
        assert_eq!(measured(&thrown, &[], 0.0, true).map(|range| range.jumps), Some(false));
    }

    #[test]
    fn an_axis_that_was_not_moved_is_left_alone() {
        assert_eq!(measured(&[(0, 0.0), (500, 0.1), (3000, 0.1)], &[], 0.0, true), None);
        // Nor is one moved by jumps alone.
        assert_eq!(measured(&[(0, 0.0), (3000, 0.0)], &[(500, 30, -0.95), (900, 200, -0.9), (2000, 30, 0.9)], 0.0, true), None);
        // One that never said where it is.
        let mut measure = Measure::new(Instant::now(), &[vec![None, None]]);
        measure.tick(Instant::now() + Duration::from_secs(1));
        assert_eq!(measure.progress(), (0, 2));
        assert_eq!(measure.ranges(0, |_| true), [None, None]);
    }

    #[test]
    fn a_lever_has_its_middle_halfway() {
        // Left at one end, where a stick would have its middle.
        let range = measured(&both_ends(-0.62, 0.52), &[], -0.62, false).unwrap();
        assert!(close(range.middle, -0.05), "{range:?}");
        // Pedals, of which it isn't known, rest near their middle.
        let range = measured(&both_ends(-0.62, 0.52), &[], 0.02, false).unwrap();
        assert!(close(range.middle, 0.02), "{range:?}");
        // A stick that rests at its end is worn out, or was still held.
        let range = measured(&both_ends(-0.62, 0.52), &[], 0.5, true).unwrap();
        assert!(close(range.middle, -0.05), "{range:?}");
    }

    #[test]
    fn a_twist_turned_one_way_only_rests_in_the_middle() {
        // Turned to one side and let go: it's back where the measuring found it.
        let one_way = [(0, 0.04), (500, 0.04), (700, -0.58), (1700, -0.58), (1900, 0.04), (3000, 0.04)];
        let range = measured(&one_way, &[], 0.04, true).unwrap();
        assert_eq!(range.scaled(0.04), 0.0, "{range:?}");
        assert_eq!((range.scaled(-0.58), range.scaled(0.66)), (-1.0, 1.0), "{range:?}");
        // Not turned at all, with one jump held long enough to pass for an end.
        let range = measured(&[(0, 0.04), (3000, 0.04)], &[(500, 400, -0.87)], 0.04, true).unwrap();
        assert_eq!(range.scaled(0.04), 0.0, "{range:?}");
        // Near an end of SDL's values, the guessed side stops there.
        let range = measured(&[(0, 0.1), (500, 0.1), (700, -1.0), (1700, -1.0), (1900, 0.1), (3000, 0.1)], &[], 0.1, true).unwrap();
        assert_eq!((range.scaled(0.1), range.high), (0.0, 1.0), "{range:?}");
    }

    #[test]
    fn progress_counts_the_axes_moved() {
        let begin = Instant::now();
        let at = |ms| begin + Duration::from_millis(ms);
        let mut measure = Measure::new(begin, &[vec![Some(0.0), Some(0.0)], vec![Some(-1.0)]]);
        assert_eq!(measure.progress(), (0, 3));
        measure.moved(at(400), 0, 1, -0.6);
        measure.tick(at(700));
        measure.moved(at(800), 0, 1, 0.6);
        measure.tick(at(1100));
        assert_eq!(measure.progress(), (1, 3));
        measure.moved(at(1200), 1, 0, 1.0);
        measure.tick(at(1500));
        assert_eq!(measure.progress(), (2, 3));
    }

    #[test]
    fn a_jumping_axis_is_steadied() {
        let begin = Instant::now();
        let at = |ms| begin + Duration::from_millis(ms);
        let mut recent = Recent::default();
        recent.follow(at(0), -0.02);
        // A burst of 100 ms isn't seen.
        recent.follow(at(500), -0.95);
        recent.follow(at(530), -0.6);
        recent.follow(at(560), -0.95);
        assert_eq!(recent.steadied(at(599), -0.02), Some(-0.02));
        recent.follow(at(600), -0.04);
        assert_eq!(recent.steadied(at(700), -0.02), Some(-0.04));
        // A turn is, a little later, with no further reading.
        recent.follow(at(1000), 0.57);
        assert_eq!(recent.steadied(at(1050), -0.02), Some(-0.04));
        assert!(recent.settling(at(1050)));
        assert_eq!(recent.steadied(at(1121), -0.02), Some(0.57));
        assert!(!recent.settling(at(2000)));
        // What the filter lets through is within the wide dead zone or small.
        let range = Range { low: -0.58, middle: -0.02, high: 0.57, jumps: true };
        assert_eq!(range.scaled(-0.18), 0.0);
        assert_eq!((range.scaled(-0.58), range.scaled(0.57)), (-1.0, 1.0));
    }

    #[test]
    fn ranges_are_saved_and_read_back() {
        let ranges = vec![Some(Range { low: -0.612, middle: -0.018, high: 0.617, jumps: false }), None, Some(Range { low: -0.58, middle: 0.0, high: 0.57, jumps: true })];
        assert_eq!(saved(&ranges), "axis 1: -0.612 -0.018 0.617, axis 3: -0.580 0.000 0.570 jumps");
        assert_eq!(from_saved(&saved(&ranges)), ranges);
        assert_eq!(saved(&vec![None, None]), "");
        // One that makes no sense is left as it is, the rest counts.
        for wrong in ["", "axis", "axis 0: -1 0 1", "axis 1: -1 0", "axis 1: 0 0 0", "axis 1: 1 0 -1", "axis 1: -2 0 1", "axis 1: -1 0 1 hops", "axis 1: -1 NaN 1", "axis 999: -1 0 1"] {
            assert!(from_saved(wrong).iter().all(Option::is_none), "{wrong:?}");
        }
        assert_eq!(from_saved("axis 1: x, axis 2: -1 0 1").len(), 2);
    }
}
