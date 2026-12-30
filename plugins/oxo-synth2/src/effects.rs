//! Behind the voices: the effect with ten types, the equalizer, the delay and the chorus. Whatever has nothing left to say
//! rests until something comes in.
use crate::params::*;
use crate::tables::*;
use core::f64::consts::{PI, TAU};

/// -180 dB
const QUIET: f64 = 1e-9;

fn silent(left: &[f32], right: &[f32]) -> bool {left.iter().chain(right).all(|&value| value == 0.0)}
fn faded(values: &[f64]) -> bool {values.iter().all(|value| value.abs() < QUIET)}

/// Lines of a ring buffer, read between its points. What was written before the last `clear` is silence.
#[derive(Clone, Copy)]
struct Ring {
    data: *mut f32,
    size: usize,
    at: usize,
    written: usize
}

impl Ring {
    /// # Safety
    /// `lines` lines of `size` floats at `data`, zero, that stay where they are.
    unsafe fn new(data: *mut f32, size: usize) -> Self {Self {data, size, at: 0, written: size}}
    fn clear(&mut self) {self.written = 0}
    #[inline(always)]
    fn write(&mut self, line: usize, value: f32) {
        // SAFETY: `at` is below the size
        unsafe { *self.data.add(line * self.size + self.at) = value }
    }
    #[inline(always)]
    fn advance(&mut self) {
        self.at += 1;
        if self.at == self.size {self.at = 0}
        if self.written < self.size {self.written += 1}
    }
    #[inline(always)]
    fn point(&self, line: usize, index: usize) -> f64 {
        if self.written < self.size {
            // the sample at `at` was written now or a whole round ago
            let age = if index < self.at {self.at - 1 - index} else {self.at + self.size - 1 - index};
            if age >= self.written {return 0.0}
        }
        // SAFETY: the index is wrapped into the size
        unsafe { *self.data.add(line * self.size + index) as f64 }
    }
    #[inline(always)]
    fn read(&self, line: usize, delay: f64) -> f64 {
        let mut position = self.at as f64 - delay;
        if position < 0.0 {position += self.size as f64}
        let whole = position as usize;
        let first = if whole >= self.size {whole - self.size} else {whole};
        let next = if first + 1 == self.size {0} else {first + 1};
        let t = position - whole as f64;
        self.point(line, first) * (1.0 - t) + self.point(line, next) * t
    }
}

/// One pole, not warped.
#[derive(Clone, Copy)]
struct OnePole {
    high: bool,
    bypass: bool,
    gain: f64,
    pole: f64,
    input: f64,
    output: f64
}

impl OnePole {
    const NEW: Self = Self {high: false, bypass: false, gain: 1.0, pole: 0.0, input: 0.0, output: 0.0};
    fn set(&mut self, hertz: f64, high: bool, sample_rate: f64) {
        let k = PI * hertz / sample_rate;
        self.high = high;
        self.bypass = false;
        self.gain = (if high {1.0} else {k}) / (1.0 + k);
        self.pole = (1.0 - k) / (1.0 + k);
    }
    #[inline(always)]
    fn process(&mut self, x: f64) -> f64 {
        if self.bypass {return x}
        let y = self.gain * (if self.high {x - self.input} else {x + self.input}) + self.pole * self.output;
        self.input = x;
        self.output = y;
        y
    }
    fn reset(&mut self) {
        self.input = 0.0;
        self.output = 0.0;
    }
    fn faded(&self) -> bool {faded(&[self.input, self.output])}
}

#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2]
}

impl Biquad {
    const NEW: Self = Self {b: [1.0, 0.0, 0.0], a: [0.0; 2], z: [[0.0; 2]; 2]};
    fn pass(&mut self, hertz: f64, q: f64, high: bool, sample_rate: f64) {
        let (sin, cos) = libm::sincos(TAU * hertz.min(sample_rate * 0.49) / sample_rate);
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha;
        let k = (if high {1.0 + cos} else {1.0 - cos}) / 2.0 / a0;
        self.b = [k, if high {-2.0 * k} else {2.0 * k}, k];
        self.a = [-2.0 * cos / a0, (1.0 - alpha) / a0];
    }
    /// Poles and zeros of the analog bell, the gain exact at its middle.
    fn bell(&mut self, hertz: f64, q: f64, gain: f64, sample_rate: f64) {
        let w = TAU * hertz.min(sample_rate * 0.49) / sample_rate;
        let pair = |q: f64| {
            let zeta = 1.0 / (2.0 * q);
            let decay = libm::exp(-zeta * w);
            let turn = libm::sqrt((1.0 - zeta * zeta).abs()) * w;
            [-2.0 * decay * if zeta <= 1.0 {libm::cos(turn)} else {libm::cosh(turn)}, decay * decay]
        };
        let (poles, zeros) = (pair(q), pair(q / gain));
        let (sin1, cos1) = libm::sincos(w);
        let (sin2, cos2) = libm::sincos(2.0 * w);
        let size = |[c1, c2]: [f64; 2]| libm::hypot(1.0 + c1 * cos1 + c2 * cos2, c1 * sin1 + c2 * sin2);
        let k = gain * size(poles) / size(zeros);
        self.b = [k, k * zeros[0], k * zeros[1]];
        self.a = poles;
    }
    #[inline(always)]
    fn process(&mut self, channel: usize, x: f64) -> f64 {
        let z = &mut self.z[channel];
        let y = self.b[0] * x + z[0];
        z[0] = self.b[1] * x - self.a[0] * y + z[1];
        z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
    fn reset(&mut self) {self.z = [[0.0; 2]; 2]}
    fn faded(&self) -> bool {faded(self.z.as_flattened())}
}

/// The times of the delay in quarter notes.
pub static DELAY_BEATS: [f64; 20] = [0.0, 1.0 / 24.0, 1.0 / 12.0, 1.0 / 8.0, 1.0 / 6.0, 0.25, 1.0 / 3.0, 0.375, 0.5, 2.0 / 3.0, 0.75,
    0.875, 1.0, 4.0 / 3.0, 1.5, 1.75, 2.0, 3.0, 3.5, 4.0];
const CLEAR_SECONDS: f64 = 0.015;
const TIME_GLIDE_SECONDS: f64 = 0.215;

pub struct Delay {
    sample_rate: f64,
    ring: Ring,
    smooth: [f64; 2],
    glide: f64,
    fade_length: usize,
    /// Samples until the lines are emptied.
    fade_out: usize,
    input_gain: f64,
    tone: [OnePole; 2],
    resting: bool,
    quiet: usize
}

impl Delay {
    fn size(sample_rate: f64) -> usize {(sample_rate * 9.0) as usize + 4}
    pub fn floats(sample_rate: f64) -> usize {2 * Self::size(sample_rate)}

    /// # Safety
    /// `memory` points to `floats` zeros that stay where they are.
    pub unsafe fn init(&mut self, sample_rate: f64, memory: *mut f32) {
        self.sample_rate = sample_rate;
        self.ring = Ring::new(memory, Self::size(sample_rate));
        self.smooth = [-1.0; 2];
        self.glide = 1.0 - libm::exp(-1.0 / (TIME_GLIDE_SECONDS * sample_rate));
        self.fade_length = ((sample_rate * CLEAR_SECONDS) as usize).max(1);
        self.tone = [OnePole::NEW; 2];
        self.reset();
    }

    pub fn reset(&mut self) {
        self.fade_out = 0;
        self.empty();
        self.resting = false;
        self.quiet = 0;
    }
    /// The echoes fade out, then the lines are empty.
    pub fn clear(&mut self) {if self.fade_out == 0 {self.fade_out = self.fade_length}}
    /// Nobody hears it.
    pub fn clear_now(&mut self) {
        if self.fade_out > 0 {
            self.fade_out = 0;
            self.empty();
            self.input_gain = 0.0;
        }
    }
    fn empty(&mut self) {
        self.ring.clear();
        self.input_gain = 1.0;
        for tone in &mut self.tone {tone.reset()}
    }

    /// The dry part stays in `left` and `right`, the echoes go to `wet`.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], wet: [&mut [f32]; 2], values: &Values, tempo: f64) {
        let [wet_left, wet_right] = wet;
        let sample_rate = self.sample_rate;
        let base = 4.0 * libm::floor(DELAY_BEATS[values[DELAY_TIME] as usize] * 60.0 / tempo.max(20.0) * sample_rate / 4.0);
        let spread = values[DELAY_SPREAD] - 64;
        let later = if spread == 0 {0.0} else {
            libm::floor(0.1 * sample_rate * libm::exp10((spread.abs().min(63) - 63) as f64 / 21.0))
        };
        let shortest = libm::floor(1e-4 * sample_rate);
        let longest = (self.ring.size - 4) as f64;
        let time = |late: bool| (base + if late {later} else {0.0}).max(shortest).min(longest);
        let target = [time(spread > 0), time(spread < 0)];
        if self.smooth[0] < 0.0 {self.smooth = target}
        let feedback = values[DELAY_FEEDBACK] as f64 / 127.0;
        let mix = values[DELAY_DRY_WET] as f64;
        let (wet, dry) = ((mix / 64.5).min(1.0), ((127.0 - mix) / 63.0).min(1.0));
        let tone = values[DELAY_TONE];
        for filter in &mut self.tone {
            if tone == 64 {filter.bypass = true} else {filter.set(DELAY_TONE_HZ[tone as usize] as f64, tone > 64, sample_rate)}
        }
        if self.resting {
            if self.fade_out == 0 && silent(left, right) {
                let rest = libm::pow(1.0 - self.glide, left.len() as f64);
                for (smooth, target) in self.smooth.iter_mut().zip(target) {*smooth = target + (*smooth - target) * rest}
                wet_left.fill(0.0);
                wet_right.fill(0.0);
                return;
            }
            self.resting = false;
        }
        let step = 1.0 / self.fade_length as f64;
        for (((left, right), wet_left), wet_right) in left.iter_mut().zip(right).zip(wet_left).zip(wet_right) {
            let mut output = wet;
            if self.fade_out > 0 {
                self.fade_out -= 1;
                if self.fade_out == 0 {
                    self.empty();
                    self.input_gain = 0.0;
                    self.smooth = target;
                } else {
                    output *= self.fade_out as f64 * step;
                }
            }
            for (smooth, target) in self.smooth.iter_mut().zip(target) {*smooth += (target - *smooth) * self.glide}
            let echo_left = self.tone[0].process(self.ring.read(0, self.smooth[0]));
            let echo_right = self.tone[1].process(self.ring.read(1, self.smooth[1]));
            let (in_left, in_right) = (*left as f64 * self.input_gain, *right as f64 * self.input_gain);
            if self.input_gain < 1.0 {self.input_gain = (self.input_gain + step).min(1.0)}
            let (write_left, write_right) = match values[DELAY_TYPE] {
                1 => (in_right + feedback * echo_right, in_left + feedback * echo_left),
                2 => (0.5 * (in_left + in_right) + feedback * echo_right, echo_left),
                _ => (in_left + feedback * echo_left, in_right + feedback * echo_right)
            };
            self.ring.write(0, write_left as f32);
            self.ring.write(1, write_right as f32);
            self.quiet = if write_left.abs() < QUIET && write_right.abs() < QUIET {self.quiet + 1} else {0};
            self.ring.advance();
            *left = (dry * *left as f64) as f32;
            *right = (dry * *right as f64) as f32;
            *wet_left = (output * echo_left) as f32;
            *wet_right = (output * echo_right) as f32;
        }
        let reach = self.smooth[0].max(self.smooth[1]).max(target[0]).max(target[1]) as usize;
        if self.fade_out == 0 && self.quiet > reach + 2 {
            self.resting = true;
            self.quiet = 0;
            self.empty();
        }
    }
}

/// The times of the chorus in samples at 44.1 kHz.
static CHORUS_TIMES: [u16; 128] = [
    2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 14, 16, 17, 19, 22, 24, 26, 29, 32, 35, 38, 41, 45, 49, 53, 57, 62, 67, 72, 77, 83, 90, 96, 103, 111,
    119, 127, 136, 145, 155, 166, 177, 188, 201, 214, 228, 242, 257, 273, 290, 308, 327, 347, 368, 389, 412, 437, 462, 489, 517, 546, 577,
    609, 643, 666, 677, 687, 697, 708, 718, 729, 739, 750, 760, 770, 781, 791, 802, 812, 822, 833, 843, 854, 864, 875, 885, 895, 906, 916,
    927, 937, 947, 958, 968, 979, 989, 1000, 1010, 1020, 1031, 1041, 1052, 1062, 1072, 1083, 1093, 1104, 1114, 1125, 1135, 1145, 1156,
    1166, 1177, 1187, 1197, 1208, 1218, 1229, 1239, 1250, 1260, 1270, 1281, 1291, 1302, 1312, 1323];

fn chorus_hertz(knob: i32) -> f64 {if knob <= 0 {0.01} else {2.9409 * libm::exp2((knob - 64) as f64 / 8.89)}}

/// A fast chorus swings less.
fn chorus_swing(hertz: f64) -> f64 {
    const POINTS: [(f64, f64); 4] = [(10.0, 1.0), (36.0, 0.98), (124.0, 0.92), (400.0, 0.62)];
    if hertz <= POINTS[0].0 {return 1.0}
    let index = if hertz > POINTS[2].0 {2} else if hertz > POINTS[1].0 {1} else {0};
    let ((f0, a0), (f1, a1)) = (POINTS[index], POINTS[index + 1]);
    a0 + (a1 - a0) * (libm::log(hertz / f0) / libm::log(f1 / f0)).clamp(0.0, 1.0)
}

/// Its own two lines, and two for the echoes of the delay: those are heard through the chorus only.
pub struct Chorus {
    sample_rate: f64,
    ring: Ring,
    phase: f64,
    echoes: bool,
    resting: bool,
    quiet: usize
}

struct Taps {
    delays: [f64; 4],
    four: bool,
    feedback: f64
}

impl Chorus {
    fn size(sample_rate: f64) -> usize {(sample_rate * 0.08) as usize + 4}
    pub fn floats(sample_rate: f64) -> usize {4 * Self::size(sample_rate)}

    /// # Safety
    /// `memory` points to `floats` zeros that stay where they are.
    pub unsafe fn init(&mut self, sample_rate: f64, memory: *mut f32) {
        self.sample_rate = sample_rate;
        self.ring = Ring::new(memory, Self::size(sample_rate));
        self.phase = 0.0;
        self.reset();
    }

    fn silence_lines(&mut self, first: usize) {
        // SAFETY: four lines
        unsafe { core::slice::from_raw_parts_mut(self.ring.data.add(first * self.ring.size), (4 - first) * self.ring.size) }.fill(0.0);
    }

    pub fn reset(&mut self) {
        self.silence_lines(0);
        self.echoes = false;
        self.resting = false;
        self.quiet = 0;
    }

    /// The LFO runs while the chorus is off too.
    pub fn advance(&mut self, count: usize, values: &Values) {
        self.phase += chorus_hertz(values[CHORUS_RATE]) / self.sample_rate * count as f64;
        self.phase -= libm::floor(self.phase);
    }

    #[inline(always)]
    fn voices(&mut self, line: usize, left: f32, right: f32, taps: &Taps) -> (f64, f64) {
        // a delay may be shorter than a sample: what is read may be what comes in
        self.ring.write(line, left);
        self.ring.write(line + 1, right);
        let first = self.ring.read(line, taps.delays[0]);
        let (wet, back) = if taps.four {
            let others = [self.ring.read(line + 1, taps.delays[1]), self.ring.read(line, taps.delays[2]), self.ring.read(line + 1, taps.delays[3])];
            ((first + others[0], others[1] + others[2]), others[2])
        } else {
            let second = self.ring.read(line + 1, taps.delays[1]);
            ((first, second), second)
        };
        let (left, right) = ((left as f64 + taps.feedback * first) as f32, (right as f64 + taps.feedback * back) as f32);
        self.ring.write(line, left);
        self.ring.write(line + 1, right);
        if left.abs() as f64 >= QUIET || right.abs() as f64 >= QUIET {self.quiet = 0}
        wet
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], echoes: Option<[&[f32]; 2]>, values: &Values) {
        let four = values[CHORUS_TYPE] >= 4;
        let same = values[CHORUS_TYPE] == 1;
        let hertz = chorus_hertz(values[CHORUS_RATE]);
        let base = libm::round(CHORUS_TIMES[values[CHORUS_TIME] as usize] as f64 * self.sample_rate / 44100.0);
        let depth = base * (libm::pow(100.0, values[CHORUS_DEPTH] as f64 / 127.0) - 1.0) / 99.0 * chorus_swing(hertz);
        let level = values[CHORUS_LEVEL] as f64 / 127.0;
        let increment = hertz / self.sample_rate;
        let longest = (self.ring.size - 3) as f64;
        if echoes.is_none() && self.echoes {self.silence_lines(2)}
        self.echoes = echoes.is_some();
        if self.resting {
            if silent(left, right) && echoes.is_none_or(|[left, right]| silent(left, right)) {return self.advance(left.len(), values)}
            self.resting = false;
        }
        let (turn_sin, turn_cos) = libm::sincos(TAU * increment);
        let (mut sin, mut cos) = libm::sincos(TAU * self.phase);
        let at = |swing: f64| (base + depth * swing).clamp(0.0, longest);
        let mut taps = Taps {delays: [0.0; 4], four, feedback: 0.99 * (values[CHORUS_FEEDBACK] - 64) as f64 / 64.0};
        for index in 0..left.len() {
            taps.delays = if four {[at(sin), at(-cos), at(-sin), at(cos)]} else {[at(sin), at(if same {sin} else {-cos}), 0.0, 0.0]};
            self.quiet += 1;
            let (wet_left, wet_right) = self.voices(0, left[index], right[index], &taps);
            let mut output = (left[index] as f64 + level * wet_left, right[index] as f64 + level * wet_right);
            if let Some([echo_left, echo_right]) = echoes {
                let (wet_left, wet_right) = self.voices(2, echo_left[index], echo_right[index], &taps);
                output.0 += wet_left;
                output.1 += wet_right;
            }
            self.ring.advance();
            (sin, cos) = (sin * turn_cos + cos * turn_sin, cos * turn_cos - sin * turn_sin);
            left[index] = output.0 as f32;
            right[index] = output.1 as f32;
        }
        self.phase += increment * left.len() as f64;
        self.phase -= libm::floor(self.phase);
        if self.quiet >= self.ring.size {
            self.silence_lines(0);
            self.resting = true;
            self.quiet = 0;
        }
    }
}

pub struct Equalizer {
    sample_rate: f64,
    settings: [i32; 4],
    peak: Biquad,
    tone: [OnePole; 2]
}

impl Equalizer {
    pub fn init(&mut self, sample_rate: f64) {
        *self = Self {sample_rate, settings: [-1; 4], peak: Biquad::NEW, tone: [OnePole::NEW; 2]};
    }

    pub fn reset(&mut self) {
        self.peak.reset();
        for tone in &mut self.tone {tone.reset()}
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        let settings = [values[EQ_FREQ], values[EQ_LEVEL], values[EQ_Q], values[EQ_TONE]];
        let peak = values[EQ_LEVEL] != 64;
        if silent(left, right) && (!peak || self.peak.faded()) && self.tone.iter().all(OnePole::faded) {return self.reset()}
        if settings != self.settings {
            self.settings = settings;
            let gain = libm::exp10((values[EQ_LEVEL] - 64) as f64 * 50.0 / 127.0 / 20.0);
            let q = 3.18 * libm::exp2((values[EQ_Q] - 64) as f64 / 38.16);
            self.peak.bell(50.0 * libm::pow(320.0, values[EQ_FREQ] as f64 / 127.0), if gain < 1.0 {q * gain} else {q}, gain, self.sample_rate);
            for tone in &mut self.tone {
                tone.set(EQ_TONE_HZ[values[EQ_TONE] as usize] as f64, values[EQ_TONE] > 64, self.sample_rate);
            }
        }
        for (channel, data) in [left, right].into_iter().enumerate() {
            for value in data {
                let mut x = *value as f64;
                if peak {x = self.peak.process(channel, x)}
                *value = self.tone[channel].process(x) as f32;
            }
        }
    }
}

const CURVE: usize = 1024;

/// A soft limit with sides of their own, w / (1 + |w / limit|^knee)^(1 / knee): value and slope over w / (|w| + 1).
struct Curve([[f64; 2]; CURVE + 2]);

impl Curve {
    fn init(&mut self, above: [f64; 2], below: [f64; 2]) {
        self.0[0] = [-below[0], 0.0];
        self.0[CURVE] = [above[0], 0.0];
        self.0[CURVE + 1] = [above[0], 0.0];
        for (index, point) in self.0.iter_mut().enumerate().take(CURVE).skip(1) {
            let u = 2.0 * index as f64 / CURVE as f64 - 1.0;
            let room = 1.0 - u.abs();
            let w = u / room;
            let [limit, knee] = if u >= 0.0 {above} else {below};
            let a = 1.0 + libm::pow((w / limit).abs(), knee);
            let root = libm::pow(a, -1.0 / knee);
            *point = [w * root, root / a * (2.0 / CURVE as f64) / (room * room)];
        }
    }
    #[inline(always)]
    fn read(&self, w: f64) -> f64 {
        let position = (w / (w.abs() + 1.0) + 1.0) * (0.5 * CURVE as f64);
        let index = (position as usize).min(CURVE);
        let t = position - index as f64;
        let ([y0, m0], [y1, m1]) = (self.0[index], self.0[index + 1]);
        let rise = y1 - y0;
        y0 + t * (m0 + t * (3.0 * rise - 2.0 * m0 - m1 + t * (m0 + m1 - 2.0 * rise)))
    }
}

/// Analog distortion 1 and 2, digital distortion, decimator, ring modulator, compressor, phasers with 2, 4, 8 and 12 stages.
pub struct Effect {
    sample_rate: f64,
    curves_ready: bool,
    curves: [Curve; 2],
    high: Biquad,
    low: Biquad,
    /// The settings behind `high` and `low`.
    filters_of: [i32; 2],
    feedback: [f64; 2],
    poles: [[f64; 4]; 2],
    stages: [[f64; 12]; 2],
    stage_feedback: [f64; 2],
    hold: [f64; 2],
    held: [f64; 2],
    hold_count: i32,
    levels: [f64; 2],
    phase: f64,
    sweep: f64,
    direction: f64
}

impl Effect {
    pub fn init(&mut self, sample_rate: f64) {
        self.sample_rate = sample_rate;
        self.curves_ready = false;
        self.high = Biquad::NEW;
        self.low = Biquad::NEW;
        self.filters_of = [-1; 2];
        self.reset();
    }

    pub fn reset(&mut self) {
        self.high.reset();
        self.low.reset();
        self.feedback = [0.0; 2];
        self.poles = [[0.0; 4]; 2];
        self.stages = [[0.0; 12]; 2];
        self.stage_feedback = [0.0; 2];
        self.hold = [0.0; 2];
        self.held = [0.0; 2];
        self.hold_count = 0;
        self.levels = [0.0; 2];
        self.phase = 0.0;
        self.sweep = 0.0;
        self.direction = 1.0;
    }

    pub fn process(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        let effect = values[EFFECT_TYPE];
        if silent(left, right) && self.rest(effect, left.len(), values) {return}
        match effect {
            0 => self.analog(left, right, values),
            1 | 2 => self.distort(left, right, values),
            3 => self.decimate(left, right, values),
            4 => self.ring(left, right, values),
            5 => self.compress(left, right, values),
            _ => self.phase(left, right, values)
        }
    }

    fn ring_step(&self, values: &Values) -> f64 {libm::pow(8000.0, values[EFFECT_CTRL1] as f64 / 127.0) / self.sample_rate}

    /// Nothing comes in: when nothing is left either, only the clocks go on.
    fn rest(&mut self, effect: i32, count: usize, values: &Values) -> bool {
        match effect {
            0 if faded(&self.feedback) && faded(self.poles.as_flattened()) && self.high.faded() && self.low.faded() => {
                self.feedback = [0.0; 2];
                self.poles = [[0.0; 4]; 2];
                self.high.reset();
                self.low.reset();
            }
            1 | 2 if self.high.faded() && self.low.faded() => {
                self.high.reset();
                self.low.reset();
            }
            3 if faded(&self.hold) && faded(&self.held) && faded(&self.stage_feedback) => {
                self.hold = [0.0; 2];
                self.held = [0.0; 2];
                self.stage_feedback = [0.0; 2];
                self.hold_count = (self.hold_count + count as i32) % (values[EFFECT_CTRL1] + 1);
            }
            4 => {
                self.phase += self.ring_step(values) * count as f64;
                self.phase -= libm::floor(self.phase);
            }
            5 if faded(&self.levels) => self.levels = [0.0; 2],
            6.. if faded(self.stages.as_flattened()) && faded(&self.stage_feedback) => {
                self.stages = [[0.0; 12]; 2];
                self.stage_feedback = [0.0; 2];
            }
            _ => return false
        }
        true
    }

    fn set_filters(&mut self, values: &Values) {
        let settings = [values[EFFECT_TYPE].min(1), values[EFFECT_CTRL2]];
        if settings == self.filters_of {return}
        self.filters_of = settings;
        let (hertz, q) = if settings[0] == 0 {(96.2836231, 2.37189425)} else {(100.0, 2.29)};
        self.high.pass(hertz, q, true, self.sample_rate);
        self.low.pass(400.0 * libm::pow(40.0, settings[1] as f64 / 127.0), 3.0, false, self.sample_rate);
    }

    fn analog(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        const BIAS1: f64 = 0.724662338;
        const BIAS2: f64 = 0.233492458;
        if !self.curves_ready {
            self.curves_ready = true;
            self.curves[0].init([0.81459387, 1.58674746], [0.581142865, 1.89364943]);
            self.curves[1].init([1.26459138, 2.39715448], [0.856279228, 1.48562438]);
        }
        self.set_filters(values);
        let knob = values[EFFECT_CTRL1] as usize;
        let (drive, output) = (AD1_DRIVE[knob], AD1_OUT[knob] * (values[EFFECT_LEVEL] + 2) as f64 / 129.0);
        let [first, second] = &self.curves;
        let (zero1, zero2) = (first.read(BIAS1), second.read(BIAS2));
        let a = 1.0 - libm::exp(-TAU * 95.3658895 / self.sample_rate);
        let [k1, k2] = [263.480241, 30.2652942].map(|hertz| {
            let k = libm::tan(PI * hertz / self.sample_rate);
            (1.0 / (1.0 + k), (1.0 - k) / (1.0 + k))
        });
        for (channel, data) in [left, right].into_iter().enumerate() {
            let (feedback, poles) = (&mut self.feedback[channel], &mut self.poles[channel]);
            for value in data {
                let z = first.read(drive * *value as f64 - 7.76408919 * *feedback + BIAS1) - zero1;
                *feedback += a * (z - *feedback);
                let h1 = (z - poles[0]) * k1.0 + k1.1 * poles[1];
                let v = second.read(1.46001006 * h1 + BIAS2) - zero2;
                let h2 = (v - poles[2]) * k2.0 + k2.1 * poles[3];
                *poles = [z, h1, v, h2];
                *value = (output * self.low.process(channel, self.high.process(channel, h2))) as f32;
            }
        }
    }

    fn distort(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        self.set_filters(values);
        let knob = values[EFFECT_CTRL1] as usize;
        let folds = values[EFFECT_TYPE] == 2;
        let peak = DD_PEAK[knob];
        let drive = if folds {DD_SLOPE[knob] / peak} else {
            let cell = (knob / 4).min(31);
            let t = ((knob - 4 * cell) as f64 / if cell == 31 {3.0} else {4.0}).min(1.0);
            libm::exp(libm::log(AD2_DRIVE[cell] as f64) * (1.0 - t) + libm::log(AD2_DRIVE[cell + 1] as f64) * t)
        };
        let output = (values[EFFECT_LEVEL] + 2) as f64 / 129.0;
        for (channel, data) in [left, right].into_iter().enumerate() {
            for value in data {
                let driven = drive * *value as f64;
                let shaped = if folds {peak * fold(driven)} else {bend(driven)};
                *value = (output * self.low.process(channel, self.high.process(channel, shaped))) as f32;
            }
        }
    }

    fn decimate(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        let period = values[EFFECT_CTRL1] + 1;
        let unit = 0.00643 * libm::exp2((values[EFFECT_CTRL2] / 8 - 8) as f64);
        let mix = if values[EFFECT_LEVEL] >= 127 {1.0} else {values[EFFECT_LEVEL] as f64 / 128.0};
        let k = libm::tan(PI * 14016.0 / self.sample_rate);
        let (b, a) = (k / (1.0 + k), (1.0 - k) / (1.0 + k));
        for (left, right) in left.iter_mut().zip(right) {
            if self.hold_count == 0 {self.hold = [*left, *right].map(|value| libm::floor(value as f64 / unit) * unit)}
            self.hold_count = (self.hold_count + 1) % period;
            for (channel, value) in [left, right].into_iter().enumerate() {
                let mut wet = self.hold[channel];
                if period > 1 {
                    let y = b * (wet + self.held[channel]) + a * self.stage_feedback[channel];
                    self.held[channel] = wet;
                    self.stage_feedback[channel] = y;
                    wet = y;
                }
                *value = ((1.0 - mix) * *value as f64 + mix * wet) as f32;
            }
        }
    }

    fn ring(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        let mix = values[EFFECT_LEVEL] as f64 / 127.0;
        let step = self.ring_step(values);
        for (left, right) in left.iter_mut().zip(right) {
            let gain = 1.0 - mix + mix * libm::sin(TAU * self.phase);
            self.phase += step;
            self.phase -= libm::floor(self.phase);
            *left = (*left as f64 * gain) as f32;
            *right = (*right as f64 * gain) as f32;
        }
    }

    fn compress(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        const TIMES: [(f64, f64); 11] = [(0.0, 0.0001), (8.0, 0.000643), (16.0, 0.001455), (24.0, 0.002735), (32.0, 0.004578),
            (48.0, 0.010796), (64.0, 0.022192), (80.0, 0.041823), (96.0, 0.074208), (112.0, 0.125771), (127.0, 0.199574)];
        let knob = values[EFFECT_CTRL2] as f64;
        let cell = (0..9).find(|&cell| knob <= TIMES[cell + 1].0).unwrap_or(9);
        let ((x0, t0), (x1, t1)) = (TIMES[cell], TIMES[cell + 1]);
        let t = ((knob - x0) / (x1 - x0)).clamp(0.0, 1.0);
        let seconds = libm::exp(libm::log(t0) * (1.0 - t) + libm::log(t1) * t);
        let a = 1.0 - libm::exp(-1.0 / (seconds * self.sample_rate));
        let softest = libm::exp10(-(10.0 + 0.3125 * values[EFFECT_CTRL1] as f64) / 5.0);
        let output = libm::exp10(1.5 * (values[EFFECT_LEVEL] as f64 / 127.0 - 1.0));
        for (left, right) in left.iter_mut().zip(right) {
            for (level, value) in self.levels.iter_mut().zip([&*left, &*right]) {*level += a * ((*value as f64).abs() - *level)}
            let gains = fourth_roots(self.levels.map(|level| {
                let square = (level / 0.2604) * (level / 0.2604);
                softest + square * square
            }));
            *left = (*left as f64 * output / gains[0]) as f32;
            *right = (*right as f64 * output / gains[1]) as f32;
        }
    }

    fn phase(&mut self, left: &mut [f32], right: &mut [f32], values: &Values) {
        let stages = [2, 4, 8, 12][(values[EFFECT_TYPE] - 6).clamp(0, 3) as usize];
        let swing = 0.02625 * values[EFFECT_CTRL1] as f64;
        let step = 4.0 * swing * 0.6418 * libm::exp2((values[EFFECT_CTRL2] - 64) as f64 / 12.9) / self.sample_rate;
        let feedback = 0.99 * (values[EFFECT_LEVEL] - 64) as f64 / 64.0;
        let moves = swing > 0.0 && !silent(left, right);
        let (up, down) = (libm::exp2(step), libm::exp2(-step));
        let scale = PI * 254.6 / self.sample_rate;
        let mut ratio = libm::exp2(self.sweep);
        for (left, right) in left.iter_mut().zip(right) {
            if moves {
                self.sweep += self.direction * step;
                if self.sweep > 2.32 + swing {
                    self.direction = -1.0;
                    self.sweep = 2.0 * (2.32 + swing) - self.sweep;
                    ratio = libm::exp2(self.sweep);
                } else if self.sweep < 2.32 - swing && self.direction < 0.0 {
                    self.direction = 1.0;
                    self.sweep = 2.0 * (2.32 - swing) - self.sweep;
                    ratio = libm::exp2(self.sweep);
                } else {
                    ratio *= if self.direction > 0.0 {up} else {down};
                }
            }
            let t = scale * ratio;
            let a = (t - 1.0) / (t + 1.0);
            for (channel, value) in [left, right].into_iter().enumerate() {
                let x = *value as f64;
                let mut y = x + feedback * self.stage_feedback[channel];
                for stage in &mut self.stages[channel][..stages] {
                    let output = a * y + *stage;
                    *stage = y - a * output;
                    y = output;
                }
                self.stage_feedback[channel] = y;
                *value = (0.5 * (x + y)) as f32;
            }
        }
    }
}

/// The smooth curve of the second distortion.
#[inline(always)]
fn bend(x: f64) -> f64 {
    let position = x.abs() / 0.05;
    if position >= 200.0 {return libm::copysign(AD2_CURVE[200] as f64, x)}
    let cell = position as usize;
    let (y0, y1) = (AD2_CURVE[cell] as f64, AD2_CURVE[cell + 1] as f64);
    libm::copysign(y0 + (y1 - y0) * (position - cell as f64), x)
}

/// Folds into a triangle between -1 and 1.
#[inline(always)]
fn fold(x: f64) -> f64 {
    let a = x.abs() + 1.0;
    let phase = a - 4.0 * libm::floor(a / 4.0);
    let y = if phase < 2.0 {phase - 1.0} else {3.0 - phase};
    if x < 0.0 {-y} else {y}
}

// libm's square root is slow in WebAssembly, the instruction is not
#[cfg(target_arch = "wasm32")]
#[inline(always)]
fn fourth_roots(values: [f64; 2]) -> [f64; 2] {
    use core::arch::wasm32::{f64x2, f64x2_extract_lane, f64x2_sqrt};
    let roots = f64x2_sqrt(f64x2_sqrt(f64x2(values[0], values[1])));
    [f64x2_extract_lane::<0>(roots), f64x2_extract_lane::<1>(roots)]
}
#[cfg(not(target_arch = "wasm32"))]
fn fourth_roots(values: [f64; 2]) -> [f64; 2] {values.map(|value| libm::sqrt(libm::sqrt(value)))}
