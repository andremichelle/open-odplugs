use crate::fft::{exp, fft, mul, Complex};
use crate::layout::{FS, REGIONS};
use crate::random::Random;
use std::f64::consts::PI;

const SEED: u64 = 0xb0a4d5eed;
const BASS_CORNER: f64 = 70.0;
const TREBLE_CORNER: f64 = 3800.0;
const TREBLE_SLOPE: f64 = 1.8;
const DECAY: f64 = 1.10;
const RIPPLE: f64 = 0.25;
const SPREAD: f64 = 0.7;
const POSITION_DEPTH: f64 = 0.5;
const HEAD_SECONDS: f64 = 0.2;

pub type Stereo = [Vec<f64>; 2];

pub struct Responses {
    pub tail: Stereo, // of the summed force
    pub regions: Vec<Stereo> // the first 0.2 s, along the bridge
}

fn radiation(f: f64) -> f64 {
    (f * f / (f * f + BASS_CORNER * BASS_CORNER)) / (1.0 + (f / TREBLE_CORNER).powf(TREBLE_SLOPE))
}

fn transform(values: &[f64], size: usize) -> Vec<Complex> {
    let mut spectrum: Vec<Complex> = (0..size).map(|index| (values.get(index).copied().unwrap_or(0.0), 0.0)).collect();
    fft(&mut spectrum, false);
    spectrum
}

// the minimum phase equalizer that flattens a response toward the radiation target
fn correction(response: &[f64]) -> Vec<Complex> {
    let n = (response.len() * 2).next_power_of_two();
    let half = n / 2;
    let magnitude: Vec<f64> = transform(response, n)[..=half].iter().map(|(re, im)| (re.hypot(*im) + 1e-12).ln()).collect();
    let mut sums = vec![0.0; half + 2];
    for (index, value) in magnitude.iter().enumerate() {sums[index + 1] = sums[index] + value}
    let mut correction: Vec<Complex> = vec![(0.0, 0.0); n];
    for index in 0..=half {
        let (low, high) = ((index as f64 / 1.122) as usize, half.min((index as f64 * 1.122) as usize + 1));
        let smooth = if high <= low {magnitude[index]} else {(sums[high + 1] - sums[low]) / (high - low + 1) as f64};
        let f = index as f64 * FS as f64 / n as f64;
        let target = radiation(f).max(1e-5) / (1.0 + (f / 17500.0).powi(24)).sqrt();
        let ripple = (magnitude[index] - smooth).clamp(-(10f64.ln()), 10f64.ln());
        let keep = RIPPLE + (1.0 - RIPPLE) * ((450.0 - f) / 250.0).clamp(0.0, 1.0);
        correction[index].0 = target.ln() - smooth - (1.0 - keep) * ripple;
        if index > 0 && index < half {correction[n - index] = correction[index]}
    }
    fft(&mut correction, true);
    for value in &mut correction[1..half] {*value = (value.0 * 2.0, value.1 * 2.0)}
    correction[half + 1..].fill((0.0, 0.0));
    fft(&mut correction, false);
    correction.iter().map(|value| exp(*value)).collect()
}

fn correct(response: &mut [f64], correction: &[Complex]) {
    let mut spectrum = transform(response, correction.len());
    spectrum.iter_mut().zip(correction).for_each(|(value, factor)| *value = mul(*value, *factor));
    fft(&mut spectrum, true);
    response.iter_mut().zip(&spectrum).for_each(|(target, value)| *target = value.0);
}

fn region_position(region: usize) -> f64 {(region as f64 + 0.5) / REGIONS as f64}

pub fn responses() -> Responses {
    let fs = FS as f64;
    let length = (1.4 * DECAY * fs) as usize;
    let mut base: Stereo = [vec![0.0; length], vec![0.0; length]];
    let mut regions: Vec<Stereo> = (0..REGIONS).map(|_| [vec![0.0; length], vec![0.0; length]]).collect();
    let mut random = Random::new(SEED);
    let mut spatial = Random::new(SEED ^ 0x9e3779b97f4a7c15);
    let mut f = 48.0f64;
    while f < 16_500.0 {
        let t60 = (0.04 + 0.30 * (100.0 / f).powf(0.7)).min(0.45) * DECAY;
        let sigma = 1000f64.ln() / t60;
        let amplitude = radiation(f) * 10f64.powf(random.uniform(-1.0, 1.0) * 3.0 / 20.0);
        let phase_left = random.uniform(0.0, 1.0) * 2.0 * PI;
        let coherence = (f / 700.0).clamp(0.0, 1.0);
        let phase_right = phase_left + coherence * random.uniform(-1.0, 1.0) * PI;
        let amplitude_right = amplitude * 10f64.powf(coherence * random.uniform(-1.0, 1.0) * 3.0 / 20.0);
        let mut left = (amplitude * phase_left.cos(), amplitude * phase_left.sin());
        let mut right = (amplitude_right * phase_right.cos(), amplitude_right * phase_right.sin());
        let step = exp((-sigma / fs, 2.0 * PI * f / fs));
        // the mode's shape along the bridge, zero mean over the regions, and a constant power pan
        let cycles = 0.5 + f / 800.0;
        let phase = spatial.uniform(0.0, 1.0) * 2.0 * PI;
        let shapes: [f64; REGIONS] = core::array::from_fn(|region| (2.0 * PI * cycles * region_position(region) + phase).cos());
        let mean = shapes.iter().sum::<f64>() / REGIONS as f64;
        let directional = ((f - 60.0) / 540.0).clamp(0.0, 1.0);
        let gains: [[f64; 2]; REGIONS] = core::array::from_fn(|region| {
            let weight = (1.0 + POSITION_DEPTH * 0.25 * (shapes[region] - mean)) * 2f64.sqrt();
            let angle = PI / 4.0 * (1.0 + SPREAD * directional * (2.0 * region_position(region) - 1.0));
            [weight * angle.cos(), weight * angle.sin()]
        });
        for index in 0..length.min((t60 * 1.15 * fs) as usize) {
            base[0][index] += left.1;
            base[1][index] += right.1;
            for (region, gains) in regions.iter_mut().zip(&gains) {
                region[0][index] += gains[0] * left.1;
                region[1][index] += gains[1] * right.1;
            }
            left = mul(left, step);
            right = mul(right, step);
        }
        f += (3.2 + f * 0.0042) * (0.75 + 0.5 * random.uniform(0.0, 1.0));
    }
    for channel in 0..2 {
        let correction = correction(&base[channel]);
        correct(&mut base[channel], &correction);
        for region in &mut regions {correct(&mut region[channel], &correction)}
    }
    let energy: f64 = base.iter().flatten().map(|value| value * value).sum();
    let scale = 1.0 / (energy / 2.0).sqrt();
    // the regions keep their head, the shared response's rest is the tail
    let head = (HEAD_SECONDS * fs) as usize;
    let fade = head / 5;
    let window = |index: usize| if index < head - fade {1.0} else if index >= head {0.0}
        else {0.5 * (1.0 + (PI * (index - (head - fade)) as f64 / fade as f64).cos())};
    for channel in &mut base {
        for (index, value) in channel.iter_mut().enumerate() {*value *= scale * (1.0 - window(index))}
    }
    for channel in regions.iter_mut().flatten() {
        channel.truncate(head);
        for (index, value) in channel.iter_mut().enumerate() {*value *= scale * window(index)}
    }
    Responses {tail: base, regions}
}
