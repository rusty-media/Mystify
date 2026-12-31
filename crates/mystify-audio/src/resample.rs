//! Changes the sample rate of a song to that of the output.

/// How many places between two samples the curve is stored for. What lies between them is a straight line.
const PLACES: usize = 512;
/// Samples taken from each side.
const REACH: usize = 16;
/// Shape of the window: false tones stay about 90 dB below the music.
const BETA: f64 = 9.;

/// Reads between the samples of a song. A straight line from one sample to the next would dull high
/// tones and add false ones: 10 kHz of a 44.1 kHz song on a 48 kHz output also gave 13.9 kHz, only 21 dB below.
pub(crate) struct Resampler {
    pub(crate) reach: usize,
    /// For each place, the share of every sample within reach.
    curves: Vec<f32>,
    /// Samples can be passed on as they are.
    exact: bool,
}

impl Resampler {
    pub(crate) fn new(from: u32, to: u32) -> Self {
        // A lower rate cannot hold the highest tones, so they are taken out.
        let keep = (to.max(1) as f64 / from.max(1) as f64).min(1.);
        let reach = (REACH as f64 / keep).ceil() as usize;
        let mut curves = Vec::with_capacity((PLACES + 1) * 2 * reach);
        for place in 0..=PLACES {
            let start = curves.len();
            let at = place as f64 / PLACES as f64;
            for tap in 0..2 * reach {
                let x = tap as f64 - (reach - 1) as f64 - at;
                let angle = std::f64::consts::PI * x * keep;
                let sinc = if angle.abs() < 1e-9 { 1. } else { angle.sin() / angle };
                let edge = (1. - (x / reach as f64).powi(2)).max(0.);
                curves.push((sinc * bessel(BETA * edge.sqrt())) as f32);
            }
            // Every place is equally loud.
            let sum: f32 = curves[start..].iter().sum();
            curves[start..].iter_mut().for_each(|x| *x /= sum);
        }
        Self { reach, curves, exact: keep == 1. }
    }

    /// Writes the frame that lies `frac` after frame `i` of `song`. Before the first and after the
    /// last frame, those go on.
    pub(crate) fn read(&self, song: &[f32], channels: usize, i: usize, frac: f32, out: &mut [f32]) {
        let frames = song.len() / channels;
        if frames == 0 {
            return out.fill(0.);
        }
        if self.exact && frac == 0. {
            let i = i.min(frames - 1) * channels;
            for (c, x) in out.iter_mut().enumerate() {
                *x = song[i + c % channels];
            }
            return;
        }
        let taps = 2 * self.reach;
        let place = frac * PLACES as f32;
        let at = (place as usize).min(PLACES - 1);
        let between = place - at as f32;
        let (near, far) = self.curves[at * taps..(at + 2) * taps].split_at(taps);
        let first = i as isize + 1 - self.reach as isize;
        let inside = first >= 0 && first as usize + taps <= frames;
        out.fill(0.);
        for (tap, (a, b)) in near.iter().zip(far).enumerate() {
            let share = a + (b - a) * between;
            let from = first + tap as isize;
            let from = if inside { from as usize } else { from.clamp(0, frames as isize - 1) as usize } * channels;
            let frame = &song[from..from + channels];
            for (c, x) in out.iter_mut().enumerate() {
                *x += frame[c % channels] * share;
            }
        }
    }
}

/// The modified Bessel function I0, for the Kaiser window.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1., 1.);
    for n in 1..40 {
        term *= (x / (2 * n) as f64).powi(2);
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn convert(from: u32, to: u32, hz: f64) -> Vec<f32> {
        let song: Vec<f32> = (0..from / 2).map(|n| (n as f64 * TAU * hz / from as f64).sin() as f32 * 0.5).collect();
        let resampler = Resampler::new(from, to);
        (0..to / 4)
            .map(|n| {
                // Away from the start of the song.
                let at = (n + to / 8) as f64 * from as f64 / to as f64;
                let mut out = [0.];
                resampler.read(&song, 1, at as usize, at.fract() as f32, &mut out);
                out[0]
            })
            .collect()
    }
    /// Loudness of one tone in dB, where 0 is that of the original.
    fn level(sound: &[f32], rate: u32, hz: f64) -> f64 {
        let n = sound.len() as f64;
        let (mut re, mut im) = (0., 0.);
        for (k, x) in sound.iter().enumerate() {
            let window = 0.5 - 0.5 * (TAU * k as f64 / n).cos();
            let (s, c) = (TAU * hz * k as f64 / rate as f64).sin_cos();
            re += *x as f64 * window * c;
            im += *x as f64 * window * s;
        }
        20. * (re.hypot(im) * 8. / n).max(1e-12).log10()
    }

    #[test]
    fn a_tone_stays_one_tone_at_another_rate() {
        for hz in [100., 1000., 5000., 10_000., 15_000., 18_000.] {
            let sound = convert(44_100, 48_000, hz);
            let own = level(&sound, 48_000, hz);
            assert!(own.abs() < 0.1, "{hz} Hz: {own} dB");
            let mirror = 44_100. - hz;
            let mirror = if mirror > 24_000. { 48_000. - mirror } else { mirror };
            let false_tone = level(&sound, 48_000, mirror);
            assert!(false_tone < -80., "{hz} Hz: also {mirror} Hz at {false_tone} dB");
        }
    }

    #[test]
    fn tones_too_high_for_the_output_are_left_out() {
        assert!(level(&convert(96_000, 48_000, 15_000.), 48_000, 15_000.).abs() < 0.1);
        let folded = level(&convert(96_000, 48_000, 32_000.), 48_000, 16_000.);
        assert!(folded < -80., "{folded} dB");
    }

    #[test]
    fn nothing_changes_at_the_same_rate() {
        let song = [0.1, -0.2, 0.3, -0.4];
        let mut out = [0.; 2];
        Resampler::new(48_000, 48_000).read(&song, 2, 1, 0., &mut out);
        assert_eq!(out, [0.3, -0.4]);
        // One channel goes to both sides.
        Resampler::new(48_000, 48_000).read(&song, 1, 3, 0., &mut out);
        assert_eq!(out, [-0.4, -0.4]);
    }
}
