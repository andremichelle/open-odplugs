//! Halves the rate up to three times with half-band filters (a Kaiser windowed sinc), as the original's oversampler.

use core::f64::consts::PI;

const MAX_LENGTH: usize = 64;

#[derive(Clone, Copy)]
struct HalfBand {
    weights: [f64; MAX_LENGTH], // the odd taps, they only meet the first sample of each pair
    first: [f64; 2 * MAX_LENGTH], // twice in a row, so a window never wraps
    second: [f64; 2 * MAX_LENGTH],
    length: usize,
    position: usize
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..50 {
        let factor = x / (2 * k) as f64;
        term *= factor * factor;
        sum += term;
        if term < 1e-12 * sum {break}
    }
    sum
}

impl HalfBand {
    const EMPTY: Self = Self {
        weights: [0.0; MAX_LENGTH], first: [0.0; 2 * MAX_LENGTH], second: [0.0; 2 * MAX_LENGTH], length: 8, position: 0
    };

    fn design(half: usize, attenuation: f64) -> Self {
        let mut band = Self {length: 2 * half, ..Self::EMPTY};
        let beta = 0.1102 * (attenuation - 8.7);
        let span = 2.0 * half as f64;
        let mut sum = 0.5;
        for k in 0..half {
            let m = (2 * k + 1) as f64;
            let sinc = libm::sin(PI * m / 2.0) / (PI * m);
            let window = bessel_i0(beta * libm::sqrt((1.0 - (m / span) * (m / span)).max(0.0))) / bessel_i0(beta);
            band.weights[half + k] = sinc * window;
            sum += 2.0 * sinc * window;
        }
        for k in 0..half {
            band.weights[half + k] /= sum;
            band.weights[half - 1 - k] = band.weights[half + k];
        }
        band
    }

    #[inline(always)]
    fn process(&mut self, first: f64, second: f64) -> f64 {
        let length = self.length;
        let position = self.position;
        self.first[position] = first;
        self.first[position + length] = first;
        self.second[position] = second;
        self.second[position + length] = second;
        let start = if position + 1 == length {0} else {position + 1};
        self.position = start;
        let centre = 0.5 * self.second[start + length / 2 - 1];
        let mut sums = [0.0; 8];
        for (weights, samples) in self.weights[..length].chunks_exact(8).zip(self.first[start..start + length].chunks_exact(8)) {
            for lane in 0..8 {sums[lane] += weights[lane] * samples[lane]}
        }
        centre + (((sums[0] + sums[1]) + (sums[2] + sums[3])) + ((sums[4] + sums[5]) + (sums[6] + sums[7])))
    }
}

#[derive(Clone, Copy)]
pub struct Decimator {
    bands: [HalfBand; 3],
    stages: usize
}

impl Decimator {
    pub fn new(stages: usize) -> Self {
        let mut bands = [HalfBand::EMPTY; 3];
        // the last stage sets the edge of the pass band and is long
        for (stage, band) in bands.iter_mut().enumerate().take(stages) {
            *band = if stage + 1 == stages {HalfBand::design(32, 110.0)} else {HalfBand::design(12, 100.0)}
        }
        Self {bands, stages}
    }

    pub fn clear(&mut self) {
        for band in self.bands.iter_mut() {
            band.first.fill(0.0);
            band.second.fill(0.0);
            band.position = 0;
        }
    }

    /// takes 2^stages samples of `work`, which it overwrites
    #[inline(always)]
    pub fn process(&mut self, work: &mut [f64; 8]) -> f64 {
        let mut count = 1 << self.stages;
        for band in self.bands[..self.stages].iter_mut() {
            count /= 2;
            for index in 0..count {work[index] = band.process(work[2 * index], work[2 * index + 1])}
        }
        work[0]
    }

    /// in samples of the output rate
    pub fn latency(&self) -> f64 {
        let mut rate = 1.0 / (1 << self.stages) as f64;
        let mut latency = 0.0;
        for band in self.bands[..self.stages].iter() {
            rate *= 2.0;
            latency += (band.length as f64 - 1.0) * rate / 2.0;
        }
        latency
    }
}
