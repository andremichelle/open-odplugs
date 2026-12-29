//! From twice the sample rate to the sample rate: a half-band filter of 35 values.
use crate::group::CHUNK;
use crate::simd::F4;

const PAST: usize = 20;
const HALF: usize = CHUNK / 2;
// every second value of the filter is 0 but the one in the middle
const FACTORS: [f32; 9] = [5.189_449_4e-5, -0.000_572_688_24, 0.002_074_262_6, -0.005_431_708_4, 0.012_025_041, -0.024_088_17, 0.046_314_213, -0.094_751_59, 0.314_356_24];

#[derive(Clone, Copy)]
pub struct Decimator {
    first: [f32; PAST + HALF],
    second: [f32; PAST + HALF]
}

impl Decimator {
    /// Pairs in, the first half of `values` out.
    pub fn process(&mut self, values: &mut [f32; CHUNK], frames: usize) {
        for (pair, (first, second)) in values.chunks_exact(2).zip(self.first[PAST..].iter_mut().zip(&mut self.second[PAST..])).take(frames) {
            *first = pair[0];
            *second = pair[1];
        }
        for (group, target) in values[..HALF].chunks_exact_mut(4).enumerate().take(frames.div_ceil(4)) {
            let now = PAST + group * 4;
            let mut sum = F4::load(&self.second[now - 9..]) * F4::splat(0.5);
            for (index, factor) in FACTORS.into_iter().enumerate() {
                sum = sum + (F4::load(&self.first[now - index..]) + F4::load(&self.first[now - 17 + index..])) * F4::splat(factor);
            }
            sum.store(target);
        }
        self.first.copy_within(frames..frames + PAST, 0);
        self.second.copy_within(frames..frames + PAST, 0);
    }
}
