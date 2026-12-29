use crate::curves::{db_to_gain, midi_to_hz, Frames, Glide};
use crate::simd::F4;

/// Level in dB, resonance and key of four bands.
type Vowel = [[f64; 4]; 3];

const A: Vowel = [[24.0, 18.0, 17.0, 16.0], [10.0, 12.0, 16.0, 16.0], [75.7552343327, 84.5454706023, 100.08500317, 101.645729657]];
const E: Vowel = [[24.0, 10.0, 12.0, 10.0], [10.0, 12.0, 16.0, 16.0], [67.349957715, 92.39951181, 99.7552343327, 103.349957715]];
const I: Vowel = [[24.0, 9.0, 6.0, 4.0], [13.0, 12.0, 16.0, 16.0], [61.7825925179, 94.049554095, 101.03821678, 103.618371471]];
const O: Vowel = [[24.0, 14.0, 12.0, 12.0], [11.0, 12.0, 16.0, 16.0], [67.349957715, 79.349957715, 99.7552343327, 101.03821678]];

/// Four band passes side by side, their values from a field between four vowels.
pub struct Formant {
    /// In, out 1 and out 2; the third input has the first's opposite sign.
    now: [[f32; 4]; 3],
    past: [[f32; 4]; 4],
    gain: Glide,
    at: [f32; 2],
    to: [[f32; 4]; 3],
    gain_to: f64
}

impl Formant {
    pub fn process(&mut self, [x, y]: [f32; 2], sample_rate: f64, frames: usize, started: bool, audio: &mut Frames) {
        if self.at != [x, y] || self.gain_to == 0.0 {
            self.at = [x, y];
            let [x, y] = [x as f64, y as f64];
            let between = |a: f64, o: f64, i: f64, e: f64| {
                let (top, bottom) = (a + x * (o - a), i + x * (e - i));
                top + y * (bottom - top)
            };
            for band in 0..4 {
                let [db, resonance, key] = core::array::from_fn(|value| between(A[value][band], O[value][band], I[value][band], E[value][band]));
                let angle = core::f64::consts::TAU * midi_to_hz(key).clamp(1.0, sample_rate) / sample_rate;
                let (sin, cos) = (libm::sin(angle), libm::cos(angle));
                let alpha = sin / (2.0 * resonance.clamp(0.1, 16.0));
                let norm = 1.0 / (1.0 + alpha);
                self.to[0][band] = (db_to_gain(db) * alpha * norm) as f32;
                self.to[1][band] = (-2.0 * cos * norm) as f32;
                self.to[2][band] = ((1.0 - alpha) * norm) as f32;
            }
            self.gain_to = db_to_gain(between(-4.0, -4.0, -2.0, -2.0));
        }
        let level = self.gain.line(self.gain_to, false, frames);
        if started {
            self.past = [[0.0; 4]; 4];
            self.now = self.to;
        }
        let load = |rows: &[[f32; 4]; 3]| [F4::load(&rows[0]), F4::load(&rows[1]), F4::load(&rows[2])];
        let to = load(&self.to);
        let [mut gain, mut first, mut second] = load(&self.now);
        let part = F4::splat(1.0 / frames as f32);
        let steps = [(to[0] - gain) * part, (to[1] - first) * part, (to[2] - second) * part];
        let [mut in_1, mut in_2, mut out_1, mut out_2] = self.past.map(F4::from);
        for (index, audio) in audio[..frames].iter_mut().enumerate() {
            gain = gain + steps[0];
            first = first + steps[1];
            second = second + steps[2];
            let input = F4::splat(*audio);
            let out = (input - in_2) * gain - out_1 * first - out_2 * second;
            (in_2, in_1, out_2, out_1) = (in_1, input, out_1, out);
            let [a, b, c, d] = out.array();
            *audio = (a + b + c + d) * (level.first + level.step * index as f32);
        }
        self.past = [in_1, in_2, out_1, out_2].map(F4::array);
        self.now = self.to;
    }
}
