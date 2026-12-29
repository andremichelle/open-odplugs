use crate::curves::{Frames, BLOCK};

/// Two seconds at 48 kHz: the longest piece it repeats.
const LENGTH: usize = 96000;

/// Records the start of a sound and repeats it, until it is time for a new recording.
pub struct Stutter {
    // the values to go to
    period_to: f64,
    resample: f64,
    softness: f64,
    offset: f64,
    recorded: usize,
    until_resample: f64,
    period: f64,
    amplitude: f64,
    repeating: bool,
    memory: [f32; LENGTH]
}

impl Stutter {
    /// The times in frames.
    pub fn set(&mut self, period: f64, resample: f64, softness: f32) {
        self.resample = resample;
        self.period_to = period.min(resample).min(LENGTH as f64);
        self.softness = core::f64::consts::PI * (1.0 / (softness as f64).max(0.00001)).max(1.0);
    }

    fn record(&mut self) {
        self.repeating = false;
        self.until_resample = self.resample;
        self.offset = 0.0;
        self.recorded = 0;
    }

    pub fn process(&mut self, frames: usize, started: bool, audio: &mut Frames) {
        let mut period = if self.period > 0.0 && !started {self.period} else {self.period_to};
        let slope = (self.period_to - period) / frames as f64;
        if started {self.record()} else {self.until_resample = self.until_resample.min(self.resample)}
        let mut done = 0;
        // a rate can leave less than a frame to do: it goes on all the same
        while done < frames {
            let mut left = period - self.offset;
            if self.repeating {left = left.min(self.until_resample)}
            let count = (libm::ceil(left).max(1.0) as usize).min(frames - done);
            let kept = count.min(LENGTH - self.recorded);
            self.memory[self.recorded..self.recorded + kept].copy_from_slice(&audio[done..done + kept]);
            self.recorded += kept;
            period += count as f64 * slope;
            self.until_resample -= count as f64;
            let next = self.offset + count as f64;
            let edge = (period - next).min(next).min(self.until_resample);
            let amplitude = self.window(edge, period);
            let step = ((amplitude - self.amplitude) / count as f64) as f32;
            let mut level = self.amplitude as f32;
            let part = &mut audio[done..(done + count).min(BLOCK)];
            if self.repeating {
                let from = (self.offset as usize).min(LENGTH - count);
                for (audio, &played) in part.iter_mut().zip(&self.memory[from..]) {
                    level += step;
                    *audio = level * played;
                }
            } else {
                for audio in part {
                    level += step;
                    *audio *= level;
                }
            }
            done += count;
            self.offset = next;
            self.amplitude = amplitude;
            if self.offset >= period {
                self.repeating = true;
                self.offset = 0.0;
            }
            if self.until_resample <= 0.0 {self.record()}
        }
        self.period = self.period_to;
    }

    // fades at both ends of a piece
    fn window(&self, edge: f64, period: f64) -> f64 {
        const PI: f64 = core::f64::consts::PI;
        let distance = (self.softness * (2.0 * edge / period - 1.0)).abs();
        0.5 * libm::cos((distance - self.softness + PI).clamp(0.0, PI)) + 0.5
    }
}
