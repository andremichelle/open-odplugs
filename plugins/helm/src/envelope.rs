use crate::curves::{decay, KILL_SECONDS};

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum Stage {Release, Attack, Decay, Kill}

/// One value a part of a block. Times are squared, as in the original.
pub struct Envelope {stage: Stage, value: f64, length: f64, frames: usize, factor: f64}

/// The four controls, attack and decay and release as roots of seconds.
#[derive(Clone, Copy)]
pub struct Shape {pub attack: f32, pub decay: f32, pub sustain: f32, pub release: f32}

impl Envelope {
    pub fn start(&mut self) {
        self.stage = Stage::Attack;
        self.value = 0.0;
    }

    pub fn release(&mut self) {self.stage = Stage::Release}

    pub fn kill(&mut self) {self.stage = Stage::Kill}

    pub fn value(&self) -> f32 {self.value as f32}

    pub fn stage(&self) -> f32 {self.stage as u8 as f32}

    pub fn next(&mut self, shape: Shape, frames: usize, sample_rate: f64) -> f32 {
        let square = |value: f32| value as f64 * value as f64;
        let mut left = frames as f64;
        if self.stage == Stage::Attack {
            let step = 1.0 / (sample_rate * square(shape.attack).max(1e-9));
            let until = ((0.999 - self.value) / step) as i32;
            if until < frames as i32 {
                self.stage = Stage::Decay;
                self.value = 1.0;
                left -= until as f64;
            } else {
                self.value += left * step;
            }
        }
        match self.stage {
            Stage::Decay => {
                let sustain = shape.sustain as f64;
                self.value = sustain + (self.value - sustain) * self.factor(sample_rate * square(shape.decay), left);
            }
            Stage::Release => self.value *= self.factor(sample_rate * square(shape.release), left),
            Stage::Kill => self.value = (self.value - left / (KILL_SECONDS * sample_rate)).max(0.0),
            Stage::Attack => {}
        }
        self.value as f32
    }

    // the same for most blocks
    fn factor(&mut self, length: f64, left: f64) -> f64 {
        if self.length != length || self.frames != left as usize || self.factor == 0.0 {
            self.length = length;
            self.frames = left as usize;
            self.factor = decay(length, left);
        }
        self.factor
    }
}
