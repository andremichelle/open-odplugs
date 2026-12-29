//! The room: four delay lines in a Hadamard loop, damped.
use crate::simd::F4;

const LINE: usize = 8448;
const MILLISECONDS: [f64; 4] = [23.3, 29.9, 37.1, 43.7];
const QUIET: f32 = 1.0e-7;

pub struct Room {
    lines: [[f32; LINE]; 4],
    lengths: [usize; 4],
    index: [usize; 4],
    damp: [f32; 4],
    damping: f32,
    // frames since something went in or came round
    quiet: usize
}

impl Room {
    pub fn init(&mut self, sample_rate: f64) {
        self.lengths = MILLISECONDS.map(|time| ((time * 0.001 * sample_rate) as usize).clamp(64, LINE));
        self.damping = libm::exp(-core::f64::consts::TAU * 5000.0 / sample_rate) as f32;
        self.quiet = LINE;
    }

    pub fn clear(&mut self) {
        self.lines = [[0.0; LINE]; 4];
        self.damp = [0.0; 4];
        self.quiet = LINE;
    }

    /// Up to 32 frames, added to `left` and `right`.
    pub fn process(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let mut peak = 0.0f32;
        for &value in input {peak = peak.max(value.abs())}
        if peak > QUIET {self.quiet = 0}
        if self.quiet >= LINE {return}
        let damping = F4::splat(self.damping);
        let mut damp = F4::from(self.damp);
        let mut loudest = 0.0f32;
        for ((&input, left), right) in input.iter().zip(left).zip(right) {
            let value = F4::from(core::array::from_fn(|line| self.lines[line][self.index[line]]));
            damp = value.add(damp.sub(value).mul(damping));
            damp.store(&mut self.damp);
            let out = self.damp;
            let (a, b, c, d) = (out[0] + out[1], out[0] - out[1], out[2] + out[3], out[2] - out[3]);
            for (line, mixed) in [a + c, b + d, a - c, b - d].into_iter().enumerate() {
                let index = &mut self.index[line];
                self.lines[line][*index] = input + 0.275 * mixed;
                *index = if *index + 1 >= self.lengths[line] {0} else {*index + 1};
                loudest = loudest.max(mixed.abs());
            }
            *left += 0.35 * (out[0] + out[2]);
            *right += 0.35 * (out[1] + out[3]);
        }
        self.quiet = if loudest > QUIET {0} else {self.quiet + input.len()};
        if self.quiet >= LINE {self.clear()}
    }
}
