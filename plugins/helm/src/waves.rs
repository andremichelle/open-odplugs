//! The oscillators' wave tables: a wave has 64 of them, each with one harmonic less. Computed when the module starts.
use crate::simd::{F4, U4};

pub const SIZE: usize = 1024;
/// One more than SIZE, for the step from the last to the first.
pub type Table = [f32; SIZE + 1];
type Wave = [Table; LEVELS];
const LEVELS: usize = 64;
const FRACTION: u32 = 22;
const MASK: u32 = (1 << FRACTION) - 1;
const FRACTION_SCALE: f32 = 1.0 / (1u32 << FRACTION) as f32;

/// Triangle, square, saw up, 3, 4 and 8 steps, 3, 5 and 9 pyramid. Sine is the same at every level.
pub struct Waves {sine: Table, waves: [Wave; 9], ready: bool}

static mut WAVES: Waves = Waves {sine: [0.0; SIZE + 1], waves: [[[0.0; SIZE + 1]; LEVELS]; 9], ready: false};

/// The tables, made at the first call: from `init`, outside the render.
pub fn waves() -> &'static Waves {
    // SAFETY: a plugin runs on one thread, nothing writes them after the first call
    unsafe {
        let waves = &mut *core::ptr::addr_of_mut!(WAVES);
        if !waves.ready {
            waves.fill();
            waves.ready = true;
        }
        &*core::ptr::addr_of!(WAVES)
    }
}

impl Waves {
    /// The table of a wave for an increment of the phase, and its sign.
    pub fn table(&self, wave: usize, increment: i32) -> (&Table, f32) {
        let level = (LEVELS as i32 - i32::MAX / increment.max(1)).clamp(0, LEVELS as i32 - 2) as usize;
        match wave {
            0 => (&self.sine, 1.0),
            1 | 2 => (&self.waves[wave - 1][level], 1.0),
            // down is up turned over
            3 => (&self.waves[2][level], -1.0),
            _ => (&self.waves[(wave - 2).min(8)][level], 1.0)
        }
    }

    fn fill(&mut self) {
        for (index, value) in self.sine.iter_mut().enumerate() {
            *value = libm::sin(core::f64::consts::TAU * (index % SIZE) as f64 / SIZE as f64) as f32;
        }
        let [triangle, square, saw, steps_3, steps_4, steps_8, pyramid_3, pyramid_5, pyramid_9] = &mut self.waves;
        let scale = 2.0 / core::f32::consts::PI;
        // the last level is the first harmonic alone, every level before it adds the next one
        for harmonic in 1..LEVELS {
            let level = LEVELS - harmonic;
            let number = harmonic as f32;
            let odd = harmonic % 2 == 1;
            let turned = harmonic % 4 == 3;
            for index in 0..SIZE {
                let sine = self.sine[index * harmonic % SIZE];
                let [triangle_before, square_before, saw_before] = if level == LEVELS - 1 {[0.0; 3]}
                    else {[triangle[level + 1][index], square[level + 1][index], saw[level + 1][(index + SIZE / 2) % SIZE]]};
                saw[level][(index + SIZE / 2) % SIZE] = saw_before + if odd {scale} else {-scale} * sine / number;
                square[level][index] = square_before + if odd {2.0 * scale * sine / number} else {0.0};
                triangle[level][index] = triangle_before
                    + if odd {(if turned {-2.0} else {2.0}) * scale * scale * sine / (number * number)} else {0.0};
            }
        }
        for index in 0..SIZE {
            let phase = index as f32 / SIZE as f32;
            let turned = if phase >= 0.25 {phase - 0.25} else {phase + 0.75};
            triangle[0][index] = (2.0 - 4.0 * turned).abs() - 1.0;
            square[0][index] = if phase < 0.5 {1.0} else {-1.0};
            saw[0][index] = 2.0 * phase - 1.0;
        }
        for (steps, wave) in [(3, steps_3), (4, steps_4), (8, steps_8)] {
            let size = steps as f32 / (steps - 1) as f32;
            for level in 0..LEVELS {
                let harmonics = (LEVELS - level) / steps;
                for index in 0..SIZE {
                    let less = if harmonics > 0 {saw[LEVELS - harmonics][steps * index % SIZE] / steps as f32} else {0.0};
                    wave[level][index] = size * (saw[level][index] - less);
                }
            }
        }
        for (squares, wave) in [(2, pyramid_3), (4, pyramid_5), (8, pyramid_9)] {
            for level in 0..LEVELS {
                for part in 0..squares {
                    let offset = 3 * SIZE / 4 + part * SIZE / (2 * squares);
                    for index in 0..SIZE {
                        wave[level][index] += square[level][(index + offset) % SIZE] / squares as f32;
                    }
                }
            }
        }
        for table in self.waves.iter_mut().flatten() {table[SIZE] = table[0]}
    }
}

/// Four values of a table, its phases turn once in 32 bits.
#[inline(always)]
pub fn read(table: &Table, phase: U4) -> F4 {
    let [from, to] = F4::pairs(table, phase.shr::<FRACTION>());
    from + phase.and(MASK).to_f32() * F4::splat(FRACTION_SCALE) * (to - from)
}
