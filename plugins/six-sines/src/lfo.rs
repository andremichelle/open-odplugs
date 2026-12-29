//! The LFO of a node. A value for each block, the way between them is a straight line.
use crate::functions::{clamp, exp2, sin_pi, Random};
use crate::simd::{each_lane, mask, F4};

pub const RAMP: usize = 1;
pub const SAW: usize = 2;
pub const TRIANGLE: usize = 3;
pub const PULSE: usize = 4;
pub const NOISE: usize = 5;
pub const HOLD: usize = 6;
pub const STEPS: usize = 7;

pub const SONG: usize = 1;
pub const RANDOM_VOICE: usize = 2;
pub const RANDOM_NOTE: usize = 3;

pub const RATE_MIN: f32 = -7.0;
pub const RATE_MAX: f32 = 11.0;

#[derive(Clone, Copy)]
pub struct Setup {
    pub shape: usize,
    /// Cycles in a second as a power of two.
    pub rate: f32,
    /// What the rate is multiplied with to be phase in a block.
    pub scale: f32,
    /// Cycles, or steps, in a second.
    pub hertz: f32,
    pub deform: f32,
    pub start: f32,
    pub bipolar: bool,
    pub enveloped: bool,
    /// Shapes that jump are smoothed, except where they move a pitch.
    pub smooth: bool,
    pub run: usize,
    pub count: usize,
    pub steps: [f32; 16]
}

#[derive(Clone, Copy)]
pub struct Lfo {
    pub before: F4,
    pub value: F4,
    phase: F4,
    // the last four values of a noise, or steps
    past: [F4; 4],
    memory: [F4; 2],
    step: [u8; 4],
    restarts: u8,
    fresh: u8
}

/// The note as 0 to 1, another value for each node.
fn hash(seed: u32, node: u32) -> f32 {
    let mix = |mut bits: u32| {
        bits = (bits ^ bits >> 16).wrapping_mul(0x7feb_352d);
        bits = (bits ^ bits >> 15).wrapping_mul(0x846c_a68b);
        bits ^ bits >> 16
    };
    (mix(seed ^ mix(node + 1)) >> 8) as f32 / 16777216.0
}

fn bend(value: F4, amount: F4) -> F4 {
    let amount = amount * F4::splat(0.5);
    let once = value - amount * value * value + amount;
    once - amount * once * once + amount
}

fn cubic(past: &[F4; 4], part: F4) -> F4 {
    let [y3, y2, y1, y0] = *past;
    let a = y3 - y2 - y0 + y1;
    ((a * part + (y0 - y1 - a)) * part + (y2 - y0)) * part + y1
}

impl Lfo {
    /// `seed` is the note's, `song` the seconds since the song began.
    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, lane: usize, setup: &Setup, offset: f32, node: usize, seed: u32, song: f64, random: &mut Random) {
        self.fresh |= 1 << lane;
        let turns = song * setup.hertz as f64;
        if setup.shape == STEPS {
            let count = setup.count as f64;
            let mut place = (setup.start + offset).clamp(0.0, 0.999) as f64 * count;
            match setup.run {
                SONG => place += turns,
                RANDOM_VOICE => place += libm::floor(random.unipolar().lane(lane) as f64 * count),
                RANDOM_NOTE => place += libm::floor(hash(seed, node as u32) as f64 * count),
                _ => {}
            }
            let whole = libm::floor(place);
            // a step ahead, the shape is drawn a step late
            let step = (whole % count) as usize + 1;
            self.step[lane] = (step % setup.count) as u8;
            self.phase = self.phase.with(lane, (place - whole) as f32);
            for (back, past) in self.past.iter_mut().enumerate() {
                *past = past.with(lane, setup.steps[(step + 3 * setup.count - back) % setup.count]);
            }
            return;
        }
        let place = (setup.start + offset) as f64 + match setup.run {
            SONG => turns,
            RANDOM_VOICE => random.unipolar().lane(lane) as f64,
            RANDOM_NOTE => hash(seed, node as u32) as f64,
            _ => 0.0
        };
        let noise = matches!(setup.shape, NOISE | HOLD);
        if noise {self.restarts |= 1 << lane}
        let part = (place - libm::floor(place)) as f32;
        self.phase = self.phase.with(lane, if noise {1.0 + part.min(0.999_999)} else {part});
    }

    fn noise(&mut self, lanes: u8, deform: F4, random: &mut Random) {
        let size = deform.abs() * F4::splat(0.64);
        let size = F4::splat(2.0) * size - size * size;
        let sign = deform.above(F4::splat(0.0)).select(size, F4::splat(0.0) - size);
        let rest = F4::splat(1.0) - size;
        let level = F4::from(rest.array().map(|rest| 1.0 / libm::sqrtf(rest)));
        let lanes = mask(lanes);
        let second = random.bipolar() * rest - sign * self.memory[1];
        let first = second * rest - sign * self.memory[0];
        self.memory = [lanes.select(first, self.memory[0]), lanes.select(second, self.memory[1])];
        for back in [3, 2, 1] {self.past[back] = lanes.select(self.past[back - 1], self.past[back])}
        self.past[0] = lanes.select(first * level, self.past[0]);
    }

    /// A block on. `rate` and `deform` are added to those of the patch.
    pub fn advance(&mut self, setup: &Setup, rate: Option<F4>, deform: F4, lag: f32, random: &mut Random) {
        let step = match rate {
            None => F4::splat(setup.hertz * setup.scale),
            Some(rate) => {
                let whole = exp2(clamp(F4::splat(setup.rate) + rate, RATE_MIN, RATE_MAX));
                whole * F4::splat(setup.hertz * setup.scale * libm::exp2f(-setup.rate))
            }
        };
        self.phase = self.phase + step;
        let one = F4::splat(1.0);
        let turned = self.phase.above(one);
        let noise = matches!(setup.shape, NOISE | HOLD);
        let deform = clamp(deform + F4::splat(setup.deform), -1.0, 1.0);
        if setup.shape == STEPS {
            self.steps(setup, deform, turned.lanes(), lag);
        } else {
            if turned.any() {
                if noise {
                    let deform = deform * F4::splat(0.8);
                    if self.restarts != 0 {
                        for memory in &mut self.memory {*memory = mask(self.restarts).select(random.bipolar(), *memory)}
                        for _ in 0..8 {self.noise(self.restarts, deform, random)}
                        self.restarts = 0;
                    }
                    self.noise(turned.lanes(), deform, random);
                }
                // several cycles in a block are one
                self.phase = self.phase - self.phase.floor();
            }
            let phase = self.phase;
            let two = F4::splat(2.0);
            let target = match setup.shape {
                RAMP => bend(two * phase - one, deform),
                SAW => bend(one - two * phase, deform),
                TRIANGLE => {
                    let phase = phase + F4::splat(0.25);
                    let phase = phase - phase.floor();
                    bend(phase.min(one - phase) * F4::splat(4.0) - one, deform)
                }
                PULSE => ((deform + one) * F4::splat(0.5)).above(phase).select(one, F4::splat(-1.0)),
                NOISE => cubic(&self.past, phase),
                HOLD => self.past[0],
                _ => bend(F4::splat(0.0) - sin_pi(two * phase - one), deform)
            };
            let target = if setup.bipolar {target} else {(target + one) * F4::splat(0.5)};
            self.reach(target, setup, lag);
        }
    }

    fn reach(&mut self, target: F4, setup: &Setup, lag: f32) {
        self.before = self.value;
        let next = if setup.smooth {self.value + (target - self.value) * F4::splat(lag)} else {target};
        self.value = next;
        if self.fresh != 0 {
            let fresh = mask(self.fresh);
            self.value = fresh.select(target, next);
            self.before = fresh.select(target, self.before);
            self.fresh = 0;
        }
    }

    fn steps(&mut self, setup: &Setup, deform: F4, turned: u8, lag: f32) {
        each_lane(turned, |lane| {
            let phase = self.phase.lane(lane);
            let turns = libm::floorf(phase);
            for _ in 0..(turns as usize).min(4) {
                self.step[lane] = ((self.step[lane] as usize + 1) % setup.count) as u8;
                for back in [3, 2, 1] {self.past[back] = self.past[back].with(lane, self.past[back - 1].lane(lane))}
                self.past[0] = self.past[0].with(lane, setup.steps[self.step[lane] as usize]);
            }
            self.phase = self.phase.with(lane, phase - turns);
        });
        let past = self.past.map(F4::array);
        let (phase, deform) = (self.phase.array(), deform.array());
        let target = F4::from(core::array::from_fn(|lane| step_shape([past[0][lane], past[1][lane], past[2][lane]], phase[lane], deform[lane])));
        self.reach(clamp(target, -1.0, 1.0), setup, lag);
    }

    pub fn hold(&mut self) {self.before = self.value}

    /// Not in use: no value at all.
    pub fn rest(&mut self) {
        self.before = F4::splat(0.0);
        self.value = self.before;
        self.fresh = 0;
    }
}

/// Between steps, `smooth` from -1, spikes, over 0, steps, to 1, curves.
fn step_shape([next, now, last]: [f32; 3], phase: f32, smooth: f32) -> f32 {
    const LEAST: f32 = 0.00001;
    if smooth > 0.5 {
        let line = if phase > 0.5 {now + (phase - 0.5) * (next - now)} else {last + (phase + 0.5) * (now - last)};
        let square = phase * phase;
        let curve = 0.5 * (next * square + now * (2.0 * phase - 2.0 * square + 1.0) + last * (square - 2.0 * phase + 1.0));
        (2.0 - 2.0 * smooth) * line + (2.0 * smooth - 1.0) * curve
    } else if smooth > -0.0001 {
        let (place, early, late) = if phase > 0.5 {(phase - 1.0, now, next)} else {(phase, last, now)};
        let part = (0.5 - place / (2.0 * smooth + LEAST)).clamp(0.0, 1.0);
        late + part * (early - late)
    } else if smooth > -0.5 {
        now * ((1.0 - phase) / (LEAST - 2.0 * smooth)).clamp(0.0, 1.0)
    } else {
        now * (1.0 - (phase / (2.0 + 2.0 * smooth + LEAST)).clamp(0.0, 1.0))
    }
}
