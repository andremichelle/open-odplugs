use crate::curves::{sine, Random};

/// One value a part of a block.
#[derive(Clone, Copy)]
pub struct Lfo {offset: f64, from: f32, to: f32}

const RANDOM: usize = 11;

impl Lfo {
    pub fn phase(&self) -> f32 {self.offset as f32}

    /// A note starts it again, `frames` are left in the part of the block.
    pub fn restart(&mut self, random: &mut Random) {
        self.offset = 0.0;
        self.from = self.to;
        self.to = random.bipolar();
    }

    /// The transport's place in cycles.
    pub fn follow(&mut self, cycles: f64) {self.offset = cycles - libm::floor(cycles)}

    pub fn next(&mut self, wave: usize, step: f64, frames: usize, random: &mut Random) -> f32 {
        let next = self.offset + step * frames as f64;
        self.offset = next - libm::floor(next);
        if wave < RANDOM {return wave_at(wave, self.offset as f32)}
        if next >= 1.0 {
            self.from = self.to;
            self.to = random.bipolar();
        }
        if wave == RANDOM {return self.to}
        let at = (1.0 - libm::cos(core::f64::consts::PI * self.offset)) as f32 / 2.0;
        self.from + at * (self.to - self.from)
    }
}

/// The waves of the LFOs, without the oscillators' band limits.
pub fn wave_at(wave: usize, phase: f32) -> f32 {
    let steps = |steps: f32| 2.0 * libm::floorf(steps * phase) / (steps - 1.0) - 1.0;
    let square = |phase: f32| if phase < 0.5 {1.0} else {-1.0};
    let pyramid = |squares: usize| {
        let sum: f32 = (0..squares).map(|index| {
            let phase = 0.75 + phase + index as f32 / (2 * squares) as f32;
            square(phase - libm::floorf(phase))
        }).sum();
        sum / squares as f32
    };
    match wave {
        0 => sine(phase),
        1 => {
            let turned = if phase >= 0.25 {phase - 0.25} else {phase + 0.75};
            (2.0 - 4.0 * turned).abs() - 1.0
        }
        2 => square(phase),
        3 => 1.0 - 2.0 * phase,
        4 => 2.0 * phase - 1.0,
        5 => steps(3.0),
        6 => steps(4.0),
        7 => steps(8.0),
        8 => pyramid(2),
        9 => pyramid(4),
        _ => pyramid(8)
    }
}

/// The step sequencer.
#[derive(Clone, Copy)]
pub struct Steps {offset: f64, pub step: usize, value: f64}

impl Steps {
    pub fn restart(&mut self) {
        self.offset = 0.0;
        self.step = 0;
    }

    pub fn follow(&mut self, steps: f64, count: usize) {
        let whole = libm::floor(steps);
        self.offset = steps - whole;
        self.step = (whole - libm::floor(whole / count as f64) * count as f64) as usize;
    }

    /// `slide`: the seconds in which half of a step's distance is done.
    pub fn next(&mut self, heights: &[f32], step: f64, slide: f64, frames: usize, sample_rate: f64) -> f32 {
        let next = self.offset + step * frames as f64;
        let whole = libm::floor(next);
        self.offset = next - whole;
        self.step = (self.step + whole as usize) % heights.len();
        let target = heights[self.step] as f64;
        let kept = if slide > 0.0 {libm::exp2(-(frames as f64) / (slide * sample_rate))} else {0.0};
        self.value = target + kept * (self.value - target);
        self.value as f32
    }
}
