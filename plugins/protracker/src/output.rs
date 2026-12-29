//! From the four channels to stereo: the mixer and the output filters of an Amiga 500.
use core::f64::consts::PI;

struct Biquad {gains: [f32; 5], first: [f32; 2], second: [f32; 2]}

pub struct Output {
    sample_rate: f64,
    clocks: f64,
    gains: [[f32; 2]; 4],
    targets: [[f32; 2]; 4],
    steps: [[f32; 2]; 4],
    ramp: u32,
    fixed: f32,
    fixed_state: [f32; 2],
    led: Biquad,
    pub filter: bool,
    /// The highest level of each channel since it was last read, 1 is a full scale byte at volume 64.
    pub peaks: [f32; 4]
}

impl Output {
    pub fn init(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
        self.fixed = (1.0 - libm::exp(-2.0 * PI * 4900.0 / sample_rate)) as f32;
        let angle = 2.0 * PI * 3275.0 / sample_rate;
        let (sine, cosine) = (libm::sin(angle), libm::cos(angle));
        let alpha = sine / (2.0 * 0.7071);
        let scale = 1.0 / (1.0 + alpha);
        let outer = (((1.0 - cosine) / 2.0) * scale) as f32;
        self.led.gains = [outer, ((1.0 - cosine) * scale) as f32, outer, (-2.0 * cosine * scale) as f32, ((1.0 - alpha) * scale) as f32];
        self.filter = true;
    }

    /// The channels' left and right gains, reached after `ramp` frames.
    pub fn mix(&mut self, targets: [[f32; 2]; 4], ramp: u32) {
        self.targets = targets;
        self.ramp = ramp;
        if ramp == 0 {
            self.gains = targets;
            return
        }
        for channel in 0..4 {
            for side in 0..2 {
                self.steps[channel][side] = (targets[channel][side] - self.gains[channel][side]) / ramp as f32
            }
        }
    }

    /// The colour clocks of the next frame.
    pub fn clocks(&mut self) -> i32 {
        self.clocks += crate::paula::CLOCK;
        let clocks = (self.clocks / self.sample_rate) as i32;
        self.clocks -= clocks as f64 * self.sample_rate;
        clocks
    }

    pub fn frame(&mut self, channels: [f32; 4], led: bool) -> [f32; 2] {
        if self.ramp > 0 {
            self.ramp -= 1;
            for channel in 0..4 {for side in 0..2 {self.gains[channel][side] += self.steps[channel][side]}}
            if self.ramp == 0 {self.gains = self.targets}
        }
        let mut frame = [0.0f32; 2];
        for (channel, value) in channels.into_iter().enumerate() {
            self.peaks[channel] = self.peaks[channel].max(value.abs() / 8192.0);
            for (side, sum) in frame.iter_mut().enumerate() {*sum += value * self.gains[channel][side]}
        }
        for (side, value) in frame.iter_mut().enumerate() {
            *value /= 16384.0;
            if !self.filter {continue}
            self.fixed_state[side] += self.fixed * (*value - self.fixed_state[side]);
            *value = self.fixed_state[side];
            if !led {continue}
            let [b0, b1, b2, a1, a2] = self.led.gains;
            let input = *value;
            let output = b0 * input + self.led.first[side];
            self.led.first[side] = b1 * input - a1 * output + self.led.second[side];
            self.led.second[side] = b2 * input - a2 * output;
            *value = output;
        }
        frame
    }
}
