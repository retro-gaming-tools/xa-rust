//! The chip's samples, 49,716 a second, as the mixer's 44,100.

/// Turns the chip's samples into the mixer's, 1225 for every 1381, through a filter
/// that keeps what the mixer's rate can hold.
struct Resampler {
    /// The filter for each place an output sample can have between two of the chip's.
    filters: Vec<[f32; Resampler::TAPS]>,
    /// The chip's last samples, the newest at `newest`.
    past: [(f32, f32); Resampler::TAPS],
    newest: usize,
    place: usize,
}

impl Resampler {
    const TAPS: usize = 32;
    /// 44,100 and 49,716 without their common factor.
    const OUT: usize = 1225;
    const IN: usize = 1381;

    fn new() -> Resampler {
        use std::f64::consts::PI;
        // A little under half the output's rate, in the chip's samples.
        let cutoff = 0.5 * Resampler::OUT as f64 / Resampler::IN as f64 * 0.94;
        let filters = (0..Resampler::OUT)
            .map(|place| {
                let middle = Resampler::TAPS as f64 / 2.0 - 1.0 + place as f64 / Resampler::OUT as f64;
                let taps: [f64; Resampler::TAPS] = std::array::from_fn(|tap| {
                    let away = tap as f64 - middle;
                    let sinc = if away.abs() < 1e-9 { 2.0 * cutoff } else { (2.0 * PI * cutoff * away).sin() / (PI * away) };
                    let window = 0.5 + 0.5 * (PI * away / (Resampler::TAPS as f64 / 2.0)).cos();
                    sinc * if away.abs() < Resampler::TAPS as f64 / 2.0 { window } else { 0.0 }
                });
                let sum: f64 = taps.iter().sum();
                taps.map(|tap| (tap / sum) as f32)
            })
            .collect();
        Resampler { filters, past: [(0.0, 0.0); Resampler::TAPS], newest: 0, place: 0 }
    }

    /// The next sample for the mixer, taking what it needs from the chip.
    fn next(&mut self, mut chip: impl FnMut() -> (i32, i32)) -> (f32, f32) {
        self.place += Resampler::IN;
        while self.place >= Resampler::OUT {
            self.place -= Resampler::OUT;
            self.newest = (self.newest + 1) % Resampler::TAPS;
            let (left, right) = chip();
            self.past[self.newest] = (left as f32, right as f32);
        }
        let mut sum = (0.0, 0.0);
        for (tap, weight) in self.filters[self.place].iter().enumerate() {
            // The oldest first.
            let (left, right) = self.past[(self.newest + 1 + tap) % Resampler::TAPS];
            sum = (sum.0 + left * weight, sum.1 + right * weight);
        }
        sum
    }
}

/// Takes out what doesn't swing. Most of the chip's waves lie more above the middle than
/// below, and a card's output passes no steady level: without this, music that starts or
/// stops would click.
#[derive(Default)]
struct Centring {
    came: f32,
    went: f32,
}

impl Centring {
    /// How much of the last sample stays: a high-pass at 5 Hz, below anything heard.
    const KEPT: f32 = 1.0 - 2.0 * std::f32::consts::PI * 5.0 / 44_100.0;

    fn next(&mut self, sample: f32) -> f32 {
        self.went = sample - self.came + Centring::KEPT * self.went;
        self.came = sample;
        self.went
    }
}

/// What a card's output does to the chip's samples.
pub struct Output {
    resampler: Resampler,
    centring: [Centring; 2],
}

impl Default for Output {
    fn default() -> Output {
        Output { resampler: Resampler::new(), centring: Default::default() }
    }
}

impl Output {
    /// The next sample for the mixer, left and right, where 1 is the chip's full scale.
    /// `chip` gives its next sample, and is asked once or twice.
    pub fn next(&mut self, chip: impl FnMut() -> (i32, i32)) -> (f32, f32) {
        let (left, right) = self.resampler.next(chip);
        (self.centring[0].next(left / 32768.0), self.centring[1].next(right / 32768.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_keeps_its_pitch_and_loudness() {
        let mut output = Output::default();
        let mut at = 0u32;
        let tone = |at: u32| ((at as f64 * 1000.0 * 2.0 * std::f64::consts::PI / 49_716.0).sin() * 16384.0) as i32;
        let samples: Vec<f32> = (0..44_100)
            .map(|_| {
                output.next(|| {
                    at += 1;
                    (tone(at), 0)
                })
            })
            .map(|(left, right)| {
                assert_eq!(right, 0.0);
                left
            })
            .collect();
        assert!((49_700..=49_720).contains(&at), "a second takes {at} of the chip's samples");
        // From a tenth of a second on: the filter rings for a moment before the tone comes in.
        let steady = &samples[4_410..];
        let waves = steady.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count();
        assert!((899..=901).contains(&waves), "{waves} waves in nine tenths of a second");
        let peak = steady.iter().fold(0f32, |peak, sample| peak.max(sample.abs()));
        assert!((0.47..0.53).contains(&peak), "{peak}");
    }

    #[test]
    fn a_steady_level_is_not_heard() {
        let mut output = Output::default();
        let last = (0..44_100).map(|_| output.next(|| (20_000, -20_000))).last().unwrap();
        assert!(last.0.abs() < 0.001 && last.1.abs() < 0.001, "{last:?}");
    }
}
