//! The grains: a place in the sample, an envelope, a filter and a place around the head. Four are computed at a time.
use crate::params::{self, Params};
use crate::simd::{Stored, F4};
use crate::window::Windows;
use core::f32::consts::{PI, TAU};

pub const BLOCK: usize = 32;
/// A block with room for a last group of four that starts within it.
pub type Frames = [f32; BLOCK + 4];
pub const POOL: usize = 128;
// the way around the head at 192 kHz
const HISTORY: usize = 128;

// within 3e-7 of its value, from -87 to 88
#[inline(always)]
fn exp(x: f32) -> f32 {
    const ROUND: f32 = 12_582_912.0;
    let shifted = x * core::f32::consts::LOG2_E + ROUND;
    let whole = shifted - ROUND;
    let rest = (x - whole * 0.693_359_4) + whole * 2.121_944_4e-4;
    let series = 1.0 + rest * (1.0 + rest * (0.5 + rest * (0.166_666_67
        + rest * (0.041_666_67 + rest * (0.008_333_334 + rest * 0.001_388_889)))));
    let power = (shifted.to_bits() as i32).wrapping_sub(0x4b40_0000).wrapping_add(127) << 23;
    series * f32::from_bits(power as u32)
}

/// What a grain starts with.
#[derive(Clone, Copy)]
pub struct Start {
    pub voice: u8,
    pub position: f64,
    /// Frames of the sample per frame of the output, before the pitch.
    pub increment: f64,
    pub length: f64,
    pub age: f64,
    pub shape: f64,
    pub semitones: f64,
    pub filter: i32,
    pub cutoff: f64,
    pub resonance: f64,
    pub azimuth: f64,
    pub elevation: f64,
    pub distance: f64,
    /// Degrees a second.
    pub turn: f64,
    pub room: f64,
    pub gain: f64
}

/// How far the age moves a grain over its life.
#[derive(Clone, Copy)]
struct Ages {semitones: f32, octaves: f32, resonance: f32, azimuth: f32, elevation: f32, distance: f32, gain: f32}

#[derive(Clone, Copy)]
pub struct Grain {
    pub active: bool,
    pub start: Start,
    ages: Ages,
    aging: bool,
    pair: u8,
    blend: f32,
    step: f64,
    level: f32,
    // the filter, what it gives of the input, the band and the low pass, and its state
    a1: f32, a2: f32, a3: f32,
    of_input: f32, of_band: f32, of_low: f32,
    ic1: f32, ic2: f32,
    air: f32, air_coef: f32,
    tilt: f32, tilt_gain: f32,
    shadow: f32, shadow_coef: f32,
    right_near: bool,
    // the cosine of the elevation
    flat: f32,
    near: f32,
    far: f32,
    delay: f32,
    send: f32,
    // the shadowed sound of the last frames, for the far ear
    history: [f32; HISTORY]
}

/// What sounds in a block.
pub struct Bus<'a> {pub left: &'a mut [f32; BLOCK], pub right: &'a mut [f32; BLOCK], pub room: &'a mut [f32; BLOCK]}

impl Grain {
    pub fn spawn(&mut self, start: Start, params: &Params, sample_rate: f32) {
        let scaled = start.shape.clamp(0.0, 1.0) * 4.0;
        let pair = (scaled as usize).min(3);
        self.pair = pair as u8;
        self.blend = (scaled - pair as f64) as f32;
        self.start = start;
        self.aging = params.ages;
        self.ages = Ages {
            semitones: (params.age(params::PITCH) * 96.0 + params.age(params::FINE) * 2.0) as f32,
            octaves: params.age(params::CUTOFF) as f32 * libm::log2f(1000.0),
            resonance: params.age(params::RESONANCE) as f32,
            azimuth: params.age(params::AZIMUTH) as f32 * 360.0,
            elevation: params.age(params::ELEVATION) as f32 * 180.0,
            distance: params.age(params::DISTANCE) as f32 * libm::logf(60.0),
            gain: params.age(params::GAIN) as f32 * 48.0
        };
        (self.ic1, self.ic2, self.air, self.tilt, self.shadow) = (0.0, 0.0, 0.0, 0.0, 0.0);
        self.history = [0.0; HISTORY];
        self.active = true;
        self.tone(0.0, sample_rate);
        self.place(0.0, true, sample_rate);
    }

    /// From 0 to 1, below 0 before it starts.
    pub fn phase(&self) -> f32 {(self.start.age / self.start.length) as f32}

    /// Frames of the sample it covers.
    pub fn span(&self) -> f32 {(self.start.length * self.step).abs() as f32}

    pub fn level(&self, windows: &Windows) -> f32 {
        let at = self.phase().clamp(0.0, 1.0);
        let row = windows.pair(self.pair as usize)[(at * Windows::SCALE) as usize];
        (row[0] + (row[1] - row[0]) * self.blend) * self.level
    }

    // the level, the pitch, the filter and the distance at a phase of the grain's life
    fn tone(&mut self, phase: f32, sample_rate: f32) {
        let (start, ages) = (&self.start, &self.ages);
        let cutoff = (start.cutoff as f32 * libm::exp2f(ages.octaves * phase)).clamp(20.0, sample_rate * 0.45);
        let resonance = (start.resonance as f32 + ages.resonance * phase).clamp(0.0, 1.0);
        let g = libm::tanf(PI * cutoff / sample_rate);
        let k = 2.0 - 1.96 * resonance;
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
        (self.of_input, self.of_band, self.of_low) = match start.filter {
            0 => (0.0, 0.0, 1.0),
            1 => (0.0, 1.0, 0.0),
            _ => (1.0, -k, -1.0)
        };
        let distance = (start.distance as f32 * libm::expf(ages.distance * phase)).clamp(0.5, 30.0);
        let air = (20000.0 / (1.0 + 0.25 * (distance - 1.0).max(0.0))).clamp(1000.0, sample_rate * 0.45);
        self.air_coef = libm::expf(-TAU * air / sample_rate);
        self.send = start.room as f32 * (0.3 + 0.7 * (distance / 10.0).min(1.0));
        self.level = libm::exp10f((start.gain as f32 + ages.gain * phase) / 20.0) / distance;
        self.step = start.increment * libm::exp2((start.semitones + (ages.semitones * phase) as f64) / 12.0);
    }

    // the ears, `raise` where the elevation changes
    fn place(&mut self, phase: f32, raise: bool, sample_rate: f32) {
        let start = &self.start;
        let seconds = start.age.max(0.0) / sample_rate as f64;
        let turns = (start.azimuth + start.turn * seconds + (self.ages.azimuth * phase) as f64) * (1.0 / 360.0);
        let azimuth = (turns - libm::floor(turns)) as f32 * TAU;
        if raise {
            let elevation = (start.elevation as f32 + self.ages.elevation * phase).clamp(-90.0, 90.0) * (PI / 180.0);
            self.flat = libm::cosf(elevation);
            self.tilt_gain = 0.6 * libm::sinf(elevation);
        }
        let lateral = libm::sinf(azimuth) * self.flat;
        let side = lateral.abs().min(1.0);
        self.right_near = lateral >= 0.0;
        self.delay = 0.0875 / 343.0 * (libm::asinf(side) + side) * sample_rate;
        self.near = 1.0 + 0.15 * side;
        self.far = 1.0 - 0.35 * side;
        // fades in with the side, so a grain in the centre sounds the same on both ears
        let shadow = (20000.0 * exp(side * -2.813_410_7)).clamp(20.0, sample_rate * 0.45);
        self.shadow_coef = (side * 8.0).min(1.0) * exp(-TAU * shadow / sample_rate);
    }

    // the coefficients of the next frames, computed anew where something moves them
    fn prepare(&mut self, sample_rate: f32) {
        let phase = self.phase().max(0.0);
        if self.aging {self.tone(phase, sample_rate)}
        if self.aging || self.start.turn != 0.0 {self.place(phase, self.aging, sample_rate)}
    }

    // the sample at the grain's place, `from` and `to` are the frames it sounds in
    fn read<T: Stored>(&mut self, left: &[T], right: &[T], stereo: bool, from: usize, to: usize, target: &mut Frames) {
        const ONE: f64 = 4294967296.0;
        let count = left.len() as i64;
        let start = self.start.position - libm::floor(self.start.position / count as f64) * count as f64;
        self.start.position = start + self.step * (to - from) as f64;
        let step = (self.step * ONE) as i64;
        let begin = (start * ONE) as i64;
        let last = begin + step * (to - from) as i64;
        let inside = begin.min(last) >> 32 >= 1 && (begin.max(last) >> 32) + 3 < count;
        let value = |index: usize| if stereo {(left[index].to_f32() + right[index].to_f32()) * 0.5} else {left[index].to_f32()};
        let four = |at: usize| {
            let values = T::four(&left[at..at + 4]);
            if stereo {values.add(T::four(&right[at..at + 4])).mul(F4::splat(0.5))} else {values}
        };
        let mut position = begin;
        let mut frame = from;
        while frame < to {
            let places: [i64; 4] = core::array::from_fn(|lane| position + step * lane as i64);
            position += step * 4;
            let t = F4::fractions(places.map(|place| place as u32));
            let rows = places.map(|place| {
                let index = (place >> 32) - 1;
                // the last four may read past `to`, `inside` leaves only their place open
                if inside {return four(index.clamp(0, count - 4) as usize)}
                F4::from(core::array::from_fn(|offset| value((index + offset as i64).rem_euclid(count) as usize)))
            });
            let [y0, y1, y2, y3] = F4::transpose(rows);
            let half = F4::splat(0.5);
            let c1 = y2.sub(y0).mul(half);
            let c2 = y0.sub(y1.mul(F4::splat(2.5))).add(y2.add(y2)).sub(y3.mul(half));
            let c3 = y3.sub(y0).mul(half).add(y1.sub(y2).mul(F4::splat(1.5)));
            c3.mul(t).add(c2).mul(t).add(c1).mul(t).add(y1).store(&mut target[frame..]);
            frame += 4;
        }
    }

    // its envelope, its level and that of its voice
    fn shape(&self, windows: &Windows, voice: &Frames, from: usize, to: usize, target: &mut Frames) {
        let rows = windows.pair(self.pair as usize);
        let scale = 1.0 / self.start.length;
        let (first, step) = ((self.start.age * scale) as f32, scale as f32);
        let (blend, level) = (F4::splat(self.blend), F4::splat(self.level));
        let rising = F4::from([0.0, step, 2.0 * step, 3.0 * step]);
        let (one, hundred) = (F4::splat(1.0), F4::splat(100.0));
        let mut frame = from;
        while frame < to {
            let at = first + (frame - from) as f32 * step;
            let phase = F4::splat(at).add(rising).min(one);
            let (index, t) = phase.mul(F4::splat(Windows::SCALE)).split();
            let [a, b, to_a, to_b] = F4::transpose(index.map(|index| F4::load(&rows[index.min(rows.len() - 1)])));
            let (a, b) = (a.add(to_a.mul(t)), b.add(to_b.mul(t)));
            let edge = phase.mul(hundred).min(one).mul(one.sub(phase).mul(hundred).min(one));
            a.add(b.sub(a).mul(blend)).mul(edge).mul(level).mul(F4::load(&voice[frame..])).store(&mut target[frame..]);
            frame += 4;
        }
        // silent from its end on
        for value in target[to..to + 4].iter_mut() {*value = 0.0}
    }
}

fn lanes(grains: &[&mut Grain; 4], of: impl Fn(&Grain) -> f32) -> F4 {F4::from(core::array::from_fn(|lane| of(grains[lane])))}

// four grains side by side
#[inline(always)]
fn four_frames(rows: &[Frames; 4], at: usize) -> [F4; 4] {
    F4::transpose([F4::load(&rows[0][at..]), F4::load(&rows[1][at..]), F4::load(&rows[2][at..]), F4::load(&rows[3][at..])])
}

/// The next `frames` of four grains, at most `BLOCK`. A grain that is not active stays silent.
#[allow(clippy::too_many_arguments)]
pub fn render<T: Stored>(grains: &mut [&mut Grain; 4], windows: &Windows, voices: &[Frames], left: &[T], right: &[T], stereo: bool,
                      frames: usize, sample_rate: f32, bus: &mut Bus) {
    let mut input = [[0.0; BLOCK + 4]; 4];
    let mut levels = [[0.0; BLOCK + 4]; 4];
    let mut ends = [0; 4];
    let mut ended = [false; 4];
    for (lane, grain) in grains.iter_mut().enumerate() {
        if !grain.active {continue}
        grain.prepare(sample_rate);
        // it starts at the first whole frame from its age 0 on, and is over once its age reaches its length
        let from = if grain.start.age < 0.0 {(libm::ceil(-grain.start.age) as usize).min(frames)} else {0};
        grain.start.age += from as f64;
        let left_over = libm::ceil((grain.start.length - grain.start.age).max(0.0)) as usize;
        let to = (from + left_over).min(frames);
        ended[lane] = from + left_over < frames;
        ends[lane] = to;
        if to > from {
            grain.read(left, right, stereo, from, to, &mut input[lane]);
            grain.shape(windows, &voices[grain.start.voice as usize], from, to, &mut levels[lane]);
            grain.start.age += (to - from) as f64;
        }
    }
    let (a1, a2, a3) = (lanes(grains, |grain| grain.a1), lanes(grains, |grain| grain.a2), lanes(grains, |grain| grain.a3));
    let (of_input, of_band, of_low) =
        (lanes(grains, |grain| grain.of_input), lanes(grains, |grain| grain.of_band), lanes(grains, |grain| grain.of_low));
    let (air_coef, tilt_gain, shadow_coef) =
        (lanes(grains, |grain| grain.air_coef), lanes(grains, |grain| grain.tilt_gain), lanes(grains, |grain| grain.shadow_coef));
    let (mut ic1, mut ic2) = (lanes(grains, |grain| grain.ic1), lanes(grains, |grain| grain.ic2));
    let (mut air, mut tilt, mut shadow) = (lanes(grains, |grain| grain.air), lanes(grains, |grain| grain.tilt), lanes(grains, |grain| grain.shadow));
    let tilting = F4::splat(0.65);
    let mut direct = [[0.0; BLOCK]; 4];
    let mut shadowed = [[0.0; BLOCK]; 4];
    let mut at = 0;
    while at < frames {
        let (inputs, gains) = (four_frames(&input, at), four_frames(&levels, at));
        let (mut out, mut dull) = ([F4::splat(0.0); 4], [F4::splat(0.0); 4]);
        for frame in 0..(frames - at).min(4) {
            let x = inputs[frame];
            let v3 = x.sub(ic2);
            let v1 = a1.mul(ic1).add(a2.mul(v3));
            let v2 = ic2.add(a2.mul(ic1)).add(a3.mul(v3));
            ic1 = v1.add(v1).sub(ic1);
            ic2 = v2.add(v2).sub(ic2);
            let y = of_input.mul(x).add(of_band.mul(v1)).add(of_low.mul(v2));
            air = y.add(air.sub(y).mul(air_coef));
            tilt = air.add(tilt.sub(air).mul(tilting));
            let y = air.add(tilt_gain.mul(air.sub(tilt))).mul(gains[frame]);
            shadow = y.add(shadow.sub(y).mul(shadow_coef));
            out[frame] = y;
            dull[frame] = shadow;
        }
        for (lane, (y, dull)) in F4::transpose(out).into_iter().zip(F4::transpose(dull)).enumerate() {
            y.store(&mut direct[lane][at..]);
            dull.store(&mut shadowed[lane][at..]);
        }
        at += 4;
    }
    // the frames of the longest way around the head
    let reach = ((sample_rate * 0.00066) as usize + 5).min(HISTORY) & !3;
    let mut line = [0.0; HISTORY + BLOCK];
    let mut state = [[0.0; 4]; 5];
    for (values, target) in [ic1, ic2, air, tilt, shadow].into_iter().zip(state.iter_mut()) {values.store(target)}
    for (lane, grain) in grains.iter_mut().enumerate() {
        if !grain.active {continue}
        [grain.ic1, grain.ic2, grain.air, grain.tilt, grain.shadow] = core::array::from_fn(|index| state[index][lane]);
        // the far ear hears the shadowed sound of a moment ago
        let whole = libm::floorf(grain.delay);
        let fraction = grain.delay - whole;
        line[..reach].copy_from_slice(&grain.history[..reach]);
        line[reach..reach + BLOCK].copy_from_slice(&shadowed[lane]);
        let now = &line[reach - whole as usize..][..BLOCK];
        let before = &line[reach - whole as usize - 1..][..BLOCK];
        let mut far = [0.0; BLOCK];
        for ((far, now), before) in far.iter_mut().zip(now).zip(before) {*far = (now + (before - now) * fraction) * grain.far}
        for value in far[ends[lane]..].iter_mut() {*value = 0.0}
        let (near_ear, far_ear) = if grain.right_near {(&mut *bus.right, &mut *bus.left)} else {(&mut *bus.left, &mut *bus.right)};
        for (ear, value) in near_ear.iter_mut().zip(&direct[lane]) {*ear += value * grain.near}
        for (ear, value) in far_ear.iter_mut().zip(&far) {*ear += value}
        for (room, value) in bus.room.iter_mut().zip(&direct[lane]) {*room += value * grain.send}
        grain.history[..reach].copy_from_slice(&line[frames..frames + reach]);
        if ended[lane] {grain.active = false}
    }
}
