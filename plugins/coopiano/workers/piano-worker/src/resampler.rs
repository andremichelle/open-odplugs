use crate::layout::{resampler_phases, FS, RESAMPLER_HALF, RESAMPLER_MAX_PHASES, RESAMPLER_TAPS};
use std::f64::consts::PI;

// one Blackman-Harris windowed sinc per phase
pub fn filters(rate: usize) -> Option<Vec<f32>> {
    let phases = resampler_phases(rate);
    if phases == 0 || phases > RESAMPLER_MAX_PHASES {return None}
    let cutoff = 0.475 * (rate as f64 / FS as f64).min(1.0);
    let half = RESAMPLER_HALF as f64;
    let mut filters = vec![0.0f32; phases * RESAMPLER_TAPS];
    for (phase, filter) in filters.chunks_exact_mut(RESAMPLER_TAPS).enumerate() {
        let fraction = phase as f64 / phases as f64;
        let values: Vec<f64> = (0..=2 * RESAMPLER_HALF).map(|tap| {
            let x = tap as f64 - half - fraction;
            if x.abs() > half {return 0.0}
            let window = 0.35875 + 0.48829 * (PI * x / half).cos() + 0.14128 * (2.0 * PI * x / half).cos()
                + 0.01168 * (3.0 * PI * x / half).cos();
            window * if x == 0.0 {2.0 * cutoff} else {(2.0 * PI * cutoff * x).sin() / (PI * x)}
        }).collect();
        let sum: f64 = values.iter().sum();
        filter.iter_mut().zip(&values).for_each(|(target, value)| *target = (value / sum) as f32);
    }
    Some(filters)
}
