//! The envelopes and the LFOs, a voice at a time.

const QUIET: f32 = 0.001;
const QUIET_LOG: f32 = -6.907_755;
const SHORTEST: f32 = 1e-6;

/// The times as the steps they take, and the factors for a whole chunk.
#[derive(Clone, Copy)]
pub struct Shape {
    attack: f32,
    decay: f32,
    release: f32,
    sustain: f32,
    looped: bool,
    rate: f32,
    fall: [f32; 2]
}

fn fall(seconds: f32, rate: f32, samples: usize) -> f32 {libm::expf(QUIET_LOG * samples as f32 / (rate * seconds))}

impl Shape {
    /// From the times, the sustain and whether it is a loop.
    pub fn new(values: &[f32], rate: f32) -> Self {
        let (decay, release) = (values[1], values[3]);
        let whole = crate::functions::CHUNK;
        Self {
            attack: values[0], decay, release, sustain: values[2], looped: values[4] != 0.0, rate,
            fall: [fall(decay, rate, whole), fall(release, rate, whole)]
        }
    }
}

fn moved(seconds: f32, amount: f32, octaves: f32) -> f32 {
    if amount == 0.0 {seconds} else {(seconds * libm::exp2f(octaves * amount) + amount * 0.3).max(SHORTEST)}
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Stage {#[default] Off, Attack, Decay, Sustain, Release}

#[derive(Clone, Copy, Default)]
pub struct Envelope {
    pub stage: Stage,
    value: f32,
    from: f32,
    /// What came out last.
    pub level: f32
}

impl Envelope {
    pub fn start(&mut self) {*self = Self {stage: Stage::Attack, ..Self::default()}}

    /// Goes on from where it is, `again` begins the attack in any case.
    pub fn resume(&mut self, again: bool) {
        self.value = self.level;
        if again || matches!(self.stage, Stage::Off | Stage::Release) {self.stage = Stage::Attack}
    }

    pub fn is_held(&self) -> bool {matches!(self.stage, Stage::Attack | Stage::Decay | Stage::Sustain)}

    pub fn release(&mut self, shape: &Shape, moves: [f32; 4]) {
        let sustain = (shape.sustain + moves[2]).clamp(0.0, 1.0);
        self.from = match self.stage {
            Stage::Off | Stage::Release => return,
            Stage::Attack => self.value,
            Stage::Decay => sustain + (1.0 - sustain) * self.value,
            Stage::Sustain => sustain
        };
        self.value = 1.0;
        self.stage = Stage::Release;
    }

    /// The level after some samples. `moves` are for attack, decay, sustain and release.
    pub fn advance(&mut self, shape: &Shape, moves: [f32; 4], samples: usize) -> f32 {
        let mut left = samples;
        let sustain = (shape.sustain + moves[2]).clamp(0.0, 1.0);
        let whole = samples == crate::functions::CHUNK;
        if self.stage == Stage::Attack {
            let step = 1.0 / (shape.rate * moved(shape.attack, moves[0], 3.0));
            let needed = libm::ceilf((1.0 - self.value) / step).max(1.0);
            if needed > left as f32 {
                self.value += step * left as f32;
                self.level = self.value;
                return self.level;
            }
            left -= needed as usize;
            self.value = 1.0;
            self.stage = Stage::Decay;
        }
        self.level = match self.stage {
            Stage::Decay => {
                self.value *= if left == samples && whole && moves[1] == 0.0 {shape.fall[0]} else {
                    fall(moved(shape.decay, moves[1], 3.0), shape.rate, left)
                };
                if self.value < QUIET {
                    self.value = if shape.looped {sustain} else {0.0};
                    self.stage = if shape.looped {Stage::Attack} else {Stage::Sustain};
                    sustain
                } else {
                    sustain + (1.0 - sustain) * self.value
                }
            }
            Stage::Sustain => {
                if shape.looped {
                    self.value = sustain;
                    self.stage = Stage::Attack;
                }
                sustain
            }
            Stage::Release => {
                self.value *= if whole && moves[3] == 0.0 {shape.fall[1]} else {
                    fall(moved(shape.release, moves[3], 6.0), shape.rate, left)
                };
                if self.value < QUIET {
                    self.value = 0.0;
                    self.stage = Stage::Off;
                }
                self.value * self.from
            }
            _ => 0.0
        };
        self.level
    }
}

/// One LFO of one voice.
#[derive(Clone, Copy, Default)]
pub struct Lfo {phase: f32, held: f32}

#[derive(Clone, Copy)]
pub struct Wave {
    /// Turns per sample.
    pub step: f32,
    pub random: bool
}

impl Lfo {
    pub fn restart(&mut self) {self.phase = 0.0}

    pub fn hold(&mut self, value: f32) {self.held = value}

    pub fn advance(&mut self, wave: &Wave, shape: &crate::tables::Shapes, moved: f32, samples: usize, random: impl FnOnce() -> f32) -> f32 {
        let step = if moved == 0.0 {wave.step} else {(wave.step * libm::exp2f(moved * 4.0)).min(0.5)};
        let phase = self.phase + step * samples as f32;
        let whole = libm::floorf(phase);
        self.phase = phase - whole;
        if wave.random {
            if whole != 0.0 {self.held = random()}
            return self.held;
        }
        shape.at(self.phase)
    }
}
