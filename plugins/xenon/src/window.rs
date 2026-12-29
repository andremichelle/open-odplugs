//! The envelopes of the grains. Five shapes follow each other, a grain has a mix of two neighbours.
const POINTS: usize = 1920;
const PAIRS: usize = 4;

pub struct Windows {
    // of two neighbours: both values and their way to the next point
    rows: [[[f32; 4]; POINTS + 2]; PAIRS]
}

fn window(shape: usize, phase: f64) -> f64 {
    match shape {
        0 => {
            let x = (phase - 0.5) / 0.16;
            libm::exp(-0.5 * x * x)
        }
        1 => 0.5 - 0.5 * libm::cos(core::f64::consts::TAU * phase),
        2 => 1.0 - (2.0 * phase - 1.0).abs(),
        3 => libm::exp(-5.0 * phase) * (phase * 30.0).clamp(0.0, 1.0),
        _ => libm::exp(-5.0 * (1.0 - phase)) * ((1.0 - phase) * 30.0).clamp(0.0, 1.0)
    }
}

impl Windows {
    pub fn init(&mut self) {
        let mut before = [0.0f32; 5];
        for point in 0..=POINTS + 1 {
            let now: [f32; 5] = core::array::from_fn(|shape| window(shape, (point.min(POINTS)) as f64 / POINTS as f64) as f32);
            for (pair, rows) in self.rows.iter_mut().enumerate() {
                if point > 0 {
                    rows[point - 1] = [before[pair], before[pair + 1], now[pair] - before[pair], now[pair + 1] - before[pair + 1]];
                }
            }
            before = now;
        }
    }

    pub const SCALE: f32 = POINTS as f32;

    /// The rows of a pair of shapes.
    #[inline(always)]
    pub fn pair(&self, pair: usize) -> &[[f32; 4]; POINTS + 2] {&self.rows[pair.min(PAIRS - 1)]}
}
