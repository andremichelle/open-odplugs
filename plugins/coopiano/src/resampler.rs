use crate::board::dot;
use crate::layout::{resampler_phases, FS, RESAMPLER_HALF, RESAMPLER_MAX_PHASES, RESAMPLER_TAPS};
use crate::CHUNK;

const RING: usize = 1024;

// From 44.1 kHz to the host's rate, with a filter of the worker's for every phase between two samples.
#[repr(C)]
pub struct Resampler {
    rate: u64,
    phases: usize,
    phase: usize,
    center: i64,
    written: u64,
    output: u64,
    ring: [[f32; 2 * RING]; 2], // written twice, so every window is in one piece
    zeros: usize,
    pub filters: [f32; RESAMPLER_MAX_PHASES * RESAMPLER_TAPS]
}

impl Resampler {
    pub fn init(&mut self, rate: usize) {
        self.rate = rate as u64;
        self.phases = resampler_phases(rate);
        self.reset();
    }

    // in frames of the host
    pub fn latency(&self) -> u32 {
        if self.phases == 1 {0} else {(RESAMPLER_HALF as u64 * self.rate).div_ceil(FS as u64) as u32}
    }

    pub fn supported(&self) -> bool {self.phases > 0 && self.phases <= RESAMPLER_MAX_PHASES}

    pub fn reset(&mut self) {
        self.written = 0;
        self.output = 0;
        self.ring.as_flattened_mut().fill(0.0);
        self.zeros = RING;
        if self.phases == 0 {return}
        let numerator = -(self.latency() as i64) * FS as i64;
        self.center = numerator.div_euclid(self.rate as i64);
        self.phase = numerator.rem_euclid(self.rate as i64) as usize / (self.rate as usize / self.phases);
    }

    // how many samples `count` more frames need
    pub fn needed(&self, count: usize) -> usize {
        (((self.output + count as u64) * FS as u64).div_ceil(self.rate) - self.written) as usize
    }

    pub fn push(&mut self, input: &[[f32; CHUNK]; 2], count: usize) {
        let silent = input.iter().all(|channel| channel[..count].iter().all(|value| *value == 0.0));
        self.zeros = if silent {(self.zeros + count).min(RING)} else {0};
        for (ring, input) in self.ring.iter_mut().zip(input) {
            for (index, value) in input[..count].iter().enumerate() {
                let slot = (self.written as usize + index) % RING;
                ring[slot] = *value;
                ring[slot + RING] = *value;
            }
        }
        self.written += count as u64;
    }

    pub fn pull(&mut self, left: &mut [f32], right: &mut [f32]) {
        let count = left.len();
        let step = FS / (self.rate as usize / self.phases);
        let direct = self.phases == 1 && self.rate == FS as u64;
        for (left, right) in left.iter_mut().zip(right) {
            if self.zeros < RING {
                if direct {
                    let slot = self.center.rem_euclid(RING as i64) as usize;
                    *left += self.ring[0][slot];
                    *right += self.ring[1][slot];
                } else {
                    let first = (self.center - RESAMPLER_HALF as i64).rem_euclid(RING as i64) as usize;
                    let filter = &self.filters[self.phase * RESAMPLER_TAPS..][..RESAMPLER_TAPS];
                    let (a, b) = dot(filter, &self.ring[0][first..first + RESAMPLER_TAPS], &self.ring[1][first..first + RESAMPLER_TAPS]);
                    *left += a;
                    *right += b;
                }
            }
            self.phase += step;
            self.center += (self.phase / self.phases) as i64;
            self.phase %= self.phases;
        }
        self.output += count as u64;
    }
}
