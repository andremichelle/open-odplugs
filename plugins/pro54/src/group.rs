//! Four voices at once: envelopes, both oscillators, poly mod and the filter.
use crate::curves::{frequencies, saturate, smooth_saturate, tangent, Table};
use crate::simd::{F4, U4};

pub const LANES: usize = 4;
pub const FRAMES: usize = 128;
/// Where the amplifier's envelope falls to, so it gets through zero.
pub const FLOOR: f32 = -0.02;
const STILL: f32 = 0.0001;

macro_rules! group {
    ($($name:ident),*) => {
        /// The state of four voices, a lane each.
        #[derive(Clone, Copy)]
        #[repr(C)]
        pub struct Group {$(pub $name: F4),*}

        const FIELDS: usize = [$(stringify!($name)),*].len();
    }
}

group!(
    // held while a stretch is rendered
    pitch, tune_a, tune_b, frequency_a, frequency_b, unison, random_a, random_b, filter_random, poly_mod_random,
    amp, amp_level, amp_peak, amp_step, amp_way, amp_factor, amp_attack,
    env, env_level, env_peak, env_step, env_way, env_factor, env_attack,
    phase_a, saw_a, pulse_a, phase_b, saw_b, pulse_b, treble,
    cutoff, band, low, band2, low2, saturated, rumble,
    s0, s1, s2, s3, input, x1, x2, x3, x4, area1, area2, area3, area4
);

impl Group {
    fn fields(&mut self) -> &mut [F4; FIELDS] {
        // SAFETY: the struct is as many F4 and nothing else
        unsafe { &mut *(self as *mut Self as *mut [F4; FIELDS]) }
    }

    /// Takes the lanes of the mask from another.
    fn take(&mut self, lanes: U4, other: &mut Self) {
        for (field, other) in self.fields().iter_mut().zip(other.fields()) {*field = lanes.select(*other, *field)}
    }
}

/// What all voices share, sample by sample.
#[repr(align(16))]
pub struct Signals {
    pub noise: [f32; FRAMES],
    pub width_a: [f32; FRAMES],
    pub width_b: [f32; FRAMES],
    pub bend_a: [f32; FRAMES],
    pub bend_b: [f32; FRAMES],
    pub cutoff: [f32; FRAMES],
    pub filter_env: [f32; FRAMES],
    pub keyboard: [f32; FRAMES],
    pub level_a: [f32; FRAMES],
    pub level_b: [f32; FRAMES],
    pub glide: [f32; FRAMES],
    pub external: [f32; FRAMES]
}

/// What holds for a stretch.
#[derive(Clone, Copy)]
pub struct Settings {
    pub tau: f32,
    pub gliding: bool,
    pub follow_b: f32,
    pub amp_decay: f32,
    pub amp_sustain: f32,
    pub env_decay: f32,
    pub env_sustain: f32,
    pub saw_a: f32,
    pub pulse_a: bool,
    pub sync: bool,
    pub saw_b: f32,
    pub triangle_b: bool,
    pub pulse_b: bool,
    /// Whether poly mod goes anywhere.
    pub poly_mod: bool,
    pub poly_osc_b: f32,
    pub poly_env: f32,
    pub poly_pitch: f32,
    pub poly_width: f32,
    pub poly_filter: f32,
    pub noise: f32,
    pub high_pass: bool,
    pub resonance: f32,
    pub damping: f32,
    pub limit: f32,
    pub damping2: f32,
    pub limit2: f32,
    pub rumble: f32,
    pub version: i32
}

#[inline(always)]
fn sign(value: F4) -> F4 {value.reaches(F4::splat(0.0)).select(F4::splat(1.0), F4::splat(-1.0))}

/// Back into -1 to 1.
#[inline(always)]
fn wrapped(phase: F4) -> F4 {
    let one = F4::splat(1.0);
    phase - phase.reaches(one).keep(F4::splat(2.0)) + (F4::splat(-1.0)).reaches(phase).keep(F4::splat(2.0))
}

/// The two samples that round off an edge `x` samples ago.
#[inline(always)]
fn edge(x: F4) -> (F4, F4) {
    let rest = x - F4::splat(1.0);
    (F4::splat(2.0) - x * x, rest * rest)
}

impl Group {
    /// The next sample of the four voices. Those that end keep their state in `home`.
    #[inline(always)]
    fn step<const VERSION: i32>(&mut self, home: &mut Self, signals: &Signals, k: &Settings, table: &Table, index: usize, lanes: &mut U4) -> F4 {
        let s = self;
        let splat = F4::splat;
        let (zero, one, two, half) = (splat(0.0), splat(1.0), splat(2.0), splat(0.5));
        let (tau, floor, still, none) = (splat(k.tau), splat(FLOOR), splat(STILL), U4::splat(0));
        // where the filter goes
        let keyboard = splat(signals.keyboard[index]);
        let filter_env = splat(signals.filter_env[index]);
        if k.gliding {s.pitch = splat(signals.glide[index]) + s.unison}
        let base = splat(signals.cutoff[index]) + s.filter_random + keyboard * s.pitch;
        let mut target = frequencies(table, base + filter_env * s.env);
        // a voice ends
        let ended = zero.above(s.amp).mask(*lanes);
        if ended.any() {
            home.take(ended, s);
            for field in [&mut home.amp, &mut home.amp_way, &mut home.amp_level, &mut home.env] {*field = ended.select(zero, *field)}
            *lanes = lanes.without(ended);
        }
        let alive = *lanes;
        // envelopes that have arrived stay there
        let arrived = still.above(s.amp_way.abs());
        s.amp_way = arrived.select(zero, s.amp_way);
        s.amp_level = arrived.select(s.amp, s.amp_level);
        let arrived = still.above(s.env_way.abs());
        s.env_way = arrived.select(zero, s.env_way);
        s.env_level = arrived.select(s.env, s.env_level);
        s.rumble = splat(0.0000001).above(s.rumble * s.rumble).select(zero, s.rumble);

        let attack = s.amp_attack.bits().mask(alive);
        let way = s.amp_way * s.amp_factor;
        let falling = s.amp_level + way;
        if attack.any() {
            let rising = s.amp + s.amp_step;
            s.amp = attack.select(rising.min(s.amp_peak), falling);
            s.amp_way = attack.select(s.amp_way, way);
            let over = attack.mask(rising.above(s.amp_peak));
            if over.any() {
                s.amp_attack = attack.without(over).as_f32();
                s.amp_factor = over.select(splat(k.amp_decay), s.amp_factor);
                s.amp_level = over.select((s.amp_peak - floor) * splat(k.amp_sustain) + floor, s.amp_level);
                s.amp_way = over.select(s.amp_peak - s.amp_level, s.amp_way);
            }
        } else {
            (s.amp, s.amp_way) = (falling, way);
        }
        let attack = s.env_attack.bits().mask(alive);
        let way = s.env_way * s.env_factor;
        let falling = s.env_level + way;
        if attack.any() {
            let rising = s.env + s.env_step;
            s.env = attack.select(rising.min(s.env_peak), falling);
            s.env_way = attack.select(s.env_way, way);
            let over = attack.mask(rising.above(s.env_peak));
            if over.any() {
                s.env_attack = attack.without(over).as_f32();
                s.env_factor = over.select(splat(k.env_decay), s.env_factor);
                s.env_level = over.select(s.env_peak * splat(k.env_sustain), s.env_level);
                s.env_way = over.select(s.env_peak - s.env_level, s.env_way);
                target = over.select(frequencies(table, base + filter_env * s.env), target);
            }
        } else {
            (s.env, s.env_way) = (falling, way);
        }
        s.cutoff = s.cutoff + (target - s.cutoff) * splat(0.8);

        // oscillator B, its phase goes from -1 to 1
        if k.gliding {
            s.frequency_a = frequencies(table, s.pitch + s.tune_a);
            s.frequency_b = frequencies(table, splat(k.follow_b) * s.pitch + s.tune_b);
        }
        let f = ((s.frequency_b + s.frequency_b * splat(signals.bend_b[index])) * tau).max(zero);
        let slow = one.above(f);
        let ahead = slow.keep(s.phase_b + f);
        let wrap = ahead.reaches(one);
        let phase = ahead - wrap.keep(two);
        // the edges of this sample, there are none in most
        let distance = phase - splat(signals.width_b[index]);
        let near = wrapped(distance);
        let up = if k.pulse_b {zero.above(near * (near - f))} else {none};
        let bottom = if k.triangle_b {zero.above(phase * (phase - f))} else {none};
        let mut since = zero;
        let (mut saw_edge, mut pulse_edge, mut corner) = (s.saw_b, s.pulse_b, zero);
        (s.saw_b, s.pulse_b) = (zero, zero);
        if wrap.or(up).or(bottom).any() {
            let inverse = one / f.max(splat(1.0e-9));
            since = (one + phase) * inverse;
            let (down, down2) = edge(since);
            saw_edge = saw_edge + wrap.keep(down);
            s.saw_b = wrap.keep(down2);
            let (rise, rise2) = edge(near.abs() * inverse);
            pulse_edge = pulse_edge + wrap.keep(down) - up.keep(rise);
            s.pulse_b = s.saw_b - up.keep(rise2);
            let after = phase.abs() * inverse;
            corner = f * (bottom.keep(after * (two - after) - one) - wrap.keep(since * (two - since) - one));
        }
        let saw_b = slow.keep(splat(k.saw_b) * (phase + saw_edge + one));
        let mut others_b = zero;
        if k.pulse_b {others_b = half - half * (sign(distance) + pulse_edge)}
        if k.triangle_b {others_b = others_b + half + sign(phase) * (half * f - phase) + corner}
        let others_b = slow.keep(others_b);
        s.phase_b = phase;
        let poly_mod = if k.poly_mod {
            splat(k.poly_osc_b) * (saw_b + others_b) + splat(k.poly_env) * (s.env * s.poly_mod_random)
        } else {zero};

        // oscillator A
        let f = ((s.frequency_a + s.frequency_a * (splat(signals.bend_a[index]) + splat(k.poly_pitch) * poly_mod)) * tau).max(zero);
        let slow = one.above(f);
        let ahead = slow.keep(s.phase_a + f);
        let width = (splat(signals.width_a[index]) + splat(k.poly_width) * poly_mod).max(splat(-1.0)).min(one);
        let restart = if k.sync {wrap.mask(slow)} else {none};
        let level = splat(signals.level_a[index]);
        let osc_a = if restart.any() {
            let inverse = one / f.max(splat(1.0e-9));
            // where the restart is, the wave jumps from `before` to `phase`
            let gone = restart.keep(since * f);
            let turn = (ahead - gone).reaches(one);
            let before = ahead - turn.keep(two);
            let phase = restart.select(gone - one, before);
            let jump = phase - before;
            let (down, down2) = edge((one - before.abs()) * inverse);
            let (down, down2) = (turn.keep(down), turn.keep(down2));
            let (reset, reset2) = edge(since);
            let (reset, reset2) = (restart.keep(reset), restart.keep(reset2));
            let height = splat(-0.5) * jump;
            let saw = phase + s.saw_a + down + reset * height;
            s.saw_a = down2 + reset2 * height;
            let mut sum = splat(k.saw_a) * level * saw;
            if k.pulse_a {
                let distance = before - width;
                let near = wrapped(distance);
                let after = distance + jump;
                let up = zero.above((near - gone) * (near - f));
                let (rise, rise2) = edge(near.abs() * inverse);
                let up_after = restart.mask(zero.above(after * (after + jump - f)));
                let (rise_after, rise_after2) = edge(after.abs() * inverse);
                let high = restart.mask((distance - gone).above(zero));
                let value = sign(phase - width) + s.pulse_a + down - up.keep(rise) - up_after.keep(rise_after) + high.keep(reset);
                s.pulse_a = down2 - up.keep(rise2) - up_after.keep(rise_after2) + high.keep(reset2);
                sum = sum + level * value;
            }
            s.phase_a = phase;
            sum
        } else {
            let turn = ahead.reaches(one);
            let phase = ahead - turn.keep(two);
            let distance = phase - width;
            let near = wrapped(distance);
            let up = if k.pulse_a {zero.above(near * (near - f))} else {none};
            let (mut saw_edge, mut pulse_edge) = (s.saw_a, s.pulse_a);
            (s.saw_a, s.pulse_a) = (zero, zero);
            if turn.or(up).any() {
                let inverse = one / f.max(splat(1.0e-9));
                let (down, down2) = edge((one + phase) * inverse);
                let (down, down2) = (turn.keep(down), turn.keep(down2));
                let (rise, rise2) = edge(near.abs() * inverse);
                saw_edge = saw_edge + down;
                pulse_edge = pulse_edge + down - up.keep(rise);
                (s.saw_a, s.pulse_a) = (down2, down2 - up.keep(rise2));
            }
            let mut sum = splat(k.saw_a) * (phase + saw_edge);
            if k.pulse_a {sum = sum + sign(distance) + pulse_edge}
            s.phase_a = phase;
            level * sum
        };
        // the rounded edges cost treble, this gives it back
        let both = slow.keep(osc_a) + splat(signals.level_b[index]) * (saw_b - others_b);
        let mixed = both - splat(0.171) * s.treble + splat(k.noise * signals.noise[index] + signals.external[index]);
        s.treble = both;

        let cutoff = if k.poly_filter != 0.0 {s.cutoff + splat(k.poly_filter) * poly_mod * s.cutoff} else {s.cutoff};
        let voice = if VERSION == 0 {
            let f = (cutoff * splat(6.283 * k.tau)).max(zero);
            let (first, second) = (f.min(splat(k.limit)), f.min(splat(k.limit2)));
            let high = mixed - s.saturated - (s.band * splat(k.damping) + s.low);
            s.band = s.band + high * first;
            s.low = s.low + s.band * first + splat(1.0e-7);
            let notch = if k.high_pass {high - s.band2} else {s.low - s.band2};
            let high = notch * splat(k.damping2) - s.low2;
            s.band2 = s.band2 + high * second;
            s.low2 = s.low2 + s.band2 * second;
            let filtered = if k.high_pass {high} else {s.low2};
            let held = filtered.min(splat(4.0)).max(splat(-4.0));
            s.saturated = held * (splat(0.13335) - held.abs() * splat(0.125 * 0.13335));
            let high = filtered - s.rumble;
            s.rumble = s.rumble + high * splat(k.rumble);
            zero - high
        } else {
            let g = tangent((cutoff.max(one) * splat(core::f32::consts::PI * k.tau)).min(splat(1.5)));
            let resonance = splat(k.resonance);
            let norm = one / (one + g);
            let step = g * norm;
            let square = step * step;
            let fourth = square * square;
            let loops = fourth * resonance;
            let x = (mixed * splat(2.0 / 3.0) + splat(1.0e-5)) * splat(1.0 + k.resonance * 0.1);
            let (second, third, last) = if VERSION == 2 {
                let previous = s.input;
                s.input = x;
                let x = (x + previous) * half;
                let (g2, step2) = (g + g, (g + g) * norm);
                let sum = s.s0 - step2 * s.s0;
                let sum = ((sum + s.x1) * g + s.s1) * norm;
                let sum = ((sum + s.x2) * g + s.s2) * norm;
                let sum = ((sum + s.x3) * g + s.s3) * norm;
                let sum = (fourth * (x + x) + sum - loops * s.x4) / (one + loops);
                let x = x - smooth_saturate(sum, &mut s.x4, &mut s.area4) * resonance;
                s.s0 = s.s0 + (x - s.s0) * step2;
                let into = (s.s0 - s.s1 - s.x1 * g) * norm;
                s.s1 = s.s1 + smooth_saturate(into, &mut s.x1, &mut s.area1) * g2;
                let into = (s.s1 - s.s2 - s.x2 * g) * norm;
                s.s2 = s.s2 + smooth_saturate(into, &mut s.x2, &mut s.area2) * g2;
                let into = (s.s2 - s.s3 - s.x3 * g) * norm;
                s.s3 = s.s3 + smooth_saturate(into, &mut s.x3, &mut s.area3) * g2;
                (s.s1, s.s2, s.s3)
            } else {
                let sum = s.s0 - step * s.s0;
                let sum = step * (sum - s.s1) + s.s1;
                let sum = step * (sum - s.s2) + s.s2;
                let sum = step * (sum - s.s3) + s.s3;
                let x = (x - saturate(sum) * resonance) / (one + loops);
                let stage = |x: F4, state: &mut F4| {
                    let u = saturate(x - *state) * step;
                    let x = *state + u;
                    *state = u + x;
                    x
                };
                let x = stage(x, &mut s.s0);
                let second = stage(x, &mut s.s1);
                let third = stage(second, &mut s.s2);
                (second, third, stage(third, &mut s.s3))
            };
            let x = if k.high_pass {second - two * third + last} else {last};
            x * splat(3.0)
        };
        alive.keep(voice * s.amp)
    }

    fn run<const VERSION: i32, const N: usize>(homes: &mut [Self; N], signals: &Signals, k: &Settings, table: &Table, range: core::ops::Range<usize>, alive: &mut [U4; N], output: &mut [F4; FRAMES]) {
        let mut states = *homes;
        for index in range.start..range.end.min(FRAMES) {
            let mut sum = output[index];
            for ((state, home), lanes) in states.iter_mut().zip(homes.iter_mut()).zip(alive.iter_mut()) {
                sum = sum + state.step::<VERSION>(home, signals, k, table, index, lanes);
            }
            output[index] = sum;
        }
        for ((state, home), lanes) in states.iter_mut().zip(homes).zip(alive) {home.take(*lanes, state)}
    }

    /// Adds the voices of as many groups to `output`, a lane each. `alive` tells which of them sound. Two groups at once
    /// take little longer than one: each waits for its own filter most of the time.
    pub fn render<const N: usize>(groups: &mut [Self; N], signals: &Signals, settings: &Settings, table: &Table, range: core::ops::Range<usize>, alive: &mut [U4; N], output: &mut [F4; FRAMES]) {
        match settings.version {
            0 => Self::run::<0, N>(groups, signals, settings, table, range, alive, output),
            1 => Self::run::<1, N>(groups, signals, settings, table, range, alive, output),
            _ => Self::run::<2, N>(groups, signals, settings, table, range, alive, output)
        }
    }
}
