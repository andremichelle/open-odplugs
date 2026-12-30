//! The two LFOs run on from the start of the device, for all voices.
use crate::tables::LFO_PITCH_CENTS;

pub const SAW: i32 = 0;
pub const TRIANGLE: i32 = 1;
pub const SQUARE: i32 = 2;
pub const HOLD: i32 = 3;
pub const SMOOTH: i32 = 4;

/// The cycles that follow the tempo, in quarter notes.
pub static SYNC_BEATS: [f64; 30] = [64.0, 48.0, 36.0, 32.0, 24.0, 18.0, 16.0, 12.0, 9.0, 8.0, 6.0, 4.0, 3.5, 3.0, 2.0, 1.75, 1.5,
    4.0 / 3.0, 1.0, 0.875, 0.75, 2.0 / 3.0, 0.5, 0.375, 1.0 / 3.0, 0.25, 1.0 / 6.0, 0.125, 1.0 / 12.0, 1.0 / 24.0];

const SEED: u32 = 0x2545F491;

pub fn hertz(speed: i32) -> f64 {libm::exp2(speed as f64 / 12.0367) / 12.0}
pub fn beats(speed: i32) -> f64 {SYNC_BEATS[(speed.clamp(0, 127) * 30 / 128) as usize]}
/// The pitch moves in steps of 1/128 octave: how many at full swing.
pub fn pitch_steps(depth: i32) -> i32 {(LFO_PITCH_CENTS[depth.clamp(0, 127) as usize] as f64 / 9.375 + 0.5) as i32}

pub struct Lfo {
    pub phase: f64,
    previous: f64,
    current: f64,
    seed: u32
}

impl Lfo {
    pub fn init(&mut self) {
        self.phase = 0.0;
        self.seed = SEED;
        self.previous = self.random();
        self.current = self.random();
    }

    pub fn restart(&mut self) {
        self.phase = 0.0;
        self.advance();
    }

    fn advance(&mut self) {
        self.previous = self.current;
        self.current = self.random();
    }

    fn random(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f64 * (2.0 / 4294967296.0) - 1.0
    }

    /// `steps` get the steps of the pitch, `swing` of them at full level. The smooth random wave is another one on the amplitude.
    pub fn render(&mut self, output: &mut [f64], steps: &mut [i32], wave: i32, increment: f64, swing: i32, amplitude: bool) {
        let swing = swing as f64;
        for (output, step) in output.iter_mut().zip(steps) {
            let phase = self.phase;
            let value = match wave {
                SAW => 1.0 - 2.0 * phase,
                TRIANGLE => if phase < 0.5 {-1.0 + 4.0 * phase} else {3.0 - 4.0 * phase},
                SQUARE => if phase < 0.5 {1.0} else {-1.0},
                HOLD => self.current,
                SMOOTH if amplitude => -(self.current + (self.previous - self.current) * phase),
                SMOOTH => self.previous + (self.current - self.previous) * phase,
                _ => libm::sin(core::f64::consts::TAU * phase)
            };
            *output = value;
            *step = match wave {
                SAW => (libm::floor((value + 1.0) * 0.5 * (2.0 * swing + 1.0)) - swing).min(swing),
                TRIANGLE => if phase < 0.5 {libm::floor(swing * value)} else {libm::ceil(swing * value)},
                SQUARE => if value > 0.0 {swing} else {-swing},
                HOLD | SMOOTH => libm::floor(swing * value),
                _ => libm::copysign(libm::floor(swing * value.abs() + 0.25), value)
            } as i32;
            self.phase += increment;
            if self.phase >= 1.0 {
                self.phase -= libm::floor(self.phase);
                self.advance();
            }
        }
    }
}

/// On the amplitude an LFO moves in lines between points 32 or 64 samples apart, a jump takes until the next 256th sample.
pub struct AmplitudeShaper {
    snap: bool,
    current: f64,
    latch: f64,
    target: f64,
    step: f64,
    from: f64,
    to: f64,
    left: i32,
    since: i32,
    length: i32,
    wave: i32
}

impl AmplitudeShaper {
    pub fn init(&mut self) {
        *self = Self {snap: true, current: 0.0, latch: 0.0, target: 0.0, step: 0.0, from: 0.0, to: 0.0, left: 0, since: 0, length: 32, wave: -1};
    }

    pub fn snap(&mut self) {self.snap = true}

    fn line(&self) -> f64 {if self.since < self.length {self.from + self.step * self.since as f64} else {self.to}}

    /// `at`: the place of the first value in the block of the host, `end` the length of that block.
    pub fn process(&mut self, values: &mut [f64], wave: i32, hertz: f64, at: usize, end: usize) {
        if wave != self.wave {
            self.snap = true;
            self.wave = wave;
        }
        if wave == SMOOTH {return}
        let knot = if hertz > 10.0 {32} else {64};
        for (index, value) in values.iter_mut().enumerate() {
            let at = at + index;
            if wave == SQUARE || wave == HOLD {
                let offset = at & 255;
                if offset == 0 || self.snap {self.latch = *value}
                let target = if offset < knot {self.latch} else {*value};
                if self.snap {
                    self.current = target;
                    self.target = target;
                    self.left = 0;
                    self.snap = false;
                }
                if target != self.target || offset == 0 {
                    self.left = (256 - offset as i32).min(end as i32 - at as i32).max(1);
                    self.step = (target - self.current) / self.left as f64;
                    self.target = target;
                }
                if self.left > 0 {
                    self.left -= 1;
                    self.current = if self.left > 0 {self.current + self.step} else {self.target};
                }
                *value = self.current;
            } else {
                if at & (knot - 1) == 0 || self.snap {
                    self.from = if self.snap {*value} else {self.line()};
                    self.to = *value;
                    self.since = 0;
                    self.length = knot as i32;
                    self.step = (self.to - self.from) / knot as f64;
                    self.snap = false;
                }
                *value = self.line();
                self.since = (self.since + 1).min(self.length);
            }
        }
    }
}
