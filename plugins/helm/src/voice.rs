use crate::curves::{Frames, Glide, Line, Memo, Random, BLOCK, db_to_gain, midi_to_hz, parabola};
use crate::envelope::{Envelope, Shape};
use crate::lfo::Lfo;
use crate::notes::{Event, Order};
use crate::params::*;
use crate::routes::*;
use crate::simd::{F4, U4};
use crate::waves::{read, Waves};

pub const UNISON: usize = 15;
const FEEDBACK: usize = 8192;
/// A turn of the phase.
const TURN: f64 = u32::MAX as f64;

/// What every voice reads in a part of a block.
pub struct Shared<'a> {
    pub frames: usize,
    pub sample_rate: f64,
    pub beats_per_second: f64,
    pub values: &'a Values,
    pub routes: &'a Routes,
    pub waves: &'a Waves
}

/// An oscillator and its unison.
struct Oscillator {
    phases: [u32; UNISON],
    /// Those of a new note.
    next_phases: [u32; UNISON],
    /// What the unison's phases move a frame beside the oscillator's.
    detunes: [i32; UNISON],
    ratios: [f64; UNISON],
    spread: (f32, usize, bool),
    increment: i32,
    line: Glide,
    level: Glide,
    /// The phase its own modulation reads.
    cross: u32,
    hz: Memo
}

/// Phases from the start of a part of a block, one past its end.
type Phases = [u32; BLOCK + 4];

/// The state of a filter, its coefficients and what it moves to over the part of the block.
#[derive(Clone, Copy)]
pub struct Filter {
    pub integrators: [f32; 4],
    pub mix: [f32; 3],
    pub mix_to: [f32; 3],
    pub drive: f32,
    pub drive_to: f32,
    pub coefficients: [f32; 3]
}

pub struct Voice {
    amp: Envelope,
    filter_envelope: Envelope,
    modulation: Envelope,
    lfo: Lfo,
    was_on: bool,
    key: f32,
    velocity: f32,
    random: f32,
    glide: f64,
    /// The sources as the last block left them.
    pub sources: [f32; SOURCES],
    oscillators: [Oscillator; 2],
    sub_phase: u32,
    sub_level: Glide,
    sub_hz: Memo,
    noise: f64,
    feedback_level: Glide,
    feedback_time: Glide,
    feedback_hz: Memo,
    feedback_at: usize,
    feedback: [f32; FEEDBACK],
    cutoff_hz: Memo,
    tangent: Memo,
    pub filter: Filter,
    pub stutter: crate::stutter::Stutter,
    pub formant: crate::formant::Formant,
    pub formant_at: [f32; 2],
    level: Glide,
    /// Its level over this part of a block.
    pub gain: Line,
    /// A note began.
    pub started: bool
}

impl Oscillator {
    fn tune(&mut self, spread: (f32, usize, bool), increment: i32) {
        let changed = self.spread != spread || self.ratios[0] == 0.0;
        if changed {
            self.spread = spread;
            let (detune, voices, harmonize) = spread;
            for (index, ratio) in self.ratios.iter_mut().enumerate() {
                let cents = detune as f64 * index.div_ceil(2) as f64 / voices.div_ceil(2) as f64;
                let cents = if index % 2 == 1 {-cents} else {cents}.clamp(-100.0, 100.0);
                *ratio = if harmonize {index as f64} else {0.0} + libm::exp2(cents / 1200.0);
            }
        }
        if changed || self.increment != increment {
            self.increment = increment;
            let increment = increment as f64;
            for (detune, ratio) in self.detunes.iter_mut().zip(&self.ratios) {*detune = (ratio * increment - increment) as i32}
        }
    }

    // where the phase goes from the start of the part of the block
    fn advance(&mut self, step: f64, jump: bool, frames: usize, phases: &mut Phases) -> i32 {
        let (first, slope) = self.line.to(step, jump, frames);
        if slope == 0.0 {
            let step = (TURN * first) as i32 as u32;
            for (index, phases) in phases.chunks_exact_mut(4).enumerate().take(frames.div_ceil(4)) {
                let start = step.wrapping_mul(index as u32 * 4);
                let [a, b, c] = [1, 2, 3].map(|n: u32| start.wrapping_add(step.wrapping_mul(n)));
                U4::from([a, b, c, start.wrapping_add(step.wrapping_mul(4))]).store(phases);
            }
            return step as i32;
        }
        let mut phase = 0u32;
        for (index, target) in phases[..frames].iter_mut().enumerate() {
            phase = phase.wrapping_add((TURN * (first + slope * index as f64)) as i32 as u32);
            *target = phase;
        }
        phases[0] as i32
    }

    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, shared: &Shared, wave: usize, voices: usize, level: Line, phases: &Phases, first: &Phases, others: &Phases,
        out: &mut Frames) {
        let groups = shared.frames.div_ceil(4);
        let mut sum: Frames = [0.0; BLOCK + 4];
        let table_of = |detune: i32| shared.waves.table(wave, detune.saturating_add(phases[0] as i32));
        let (table, sign) = table_of(0);
        let start = U4::splat(self.phases[0]);
        for ((sum, phases), cross) in sum.chunks_exact_mut(4).zip(phases.chunks_exact(4)).zip(first.chunks_exact(4)).take(groups) {
            read(table, start.add(U4::load(phases)).add(U4::load(cross))).store(sum);
        }
        // two of the unison at a time
        let ahead = |detune: i32| (U4::from([0, 1, 2, 3].map(|index| (detune as u32).wrapping_mul(index))), U4::splat((detune as u32).wrapping_mul(4)));
        let mut index = 1;
        while index + 1 < voices {
            let [(a, a_step), (b, b_step)] = [ahead(self.detunes[index]), ahead(self.detunes[index + 1])];
            let [(table_a, _), (table_b, _)] = [table_of(self.detunes[index]), table_of(self.detunes[index + 1])];
            let mut a = a.add(U4::splat(self.phases[index]));
            let mut b = b.add(U4::splat(self.phases[index + 1]));
            for ((sum, phases), cross) in sum.chunks_exact_mut(4).zip(phases.chunks_exact(4)).zip(others.chunks_exact(4)).take(groups) {
                let phase = U4::load(phases).add(U4::load(cross));
                (F4::load(sum) + read(table_a, a.add(phase)) + read(table_b, b.add(phase))).store(sum);
                a = a.add(a_step);
                b = b.add(b_step);
            }
            index += 2;
        }
        if index < voices {
            let (a, a_step) = ahead(self.detunes[index]);
            let (table, _) = table_of(self.detunes[index]);
            let mut a = a.add(U4::splat(self.phases[index]));
            for ((sum, phases), cross) in sum.chunks_exact_mut(4).zip(phases.chunks_exact(4)).zip(others.chunks_exact(4)).take(groups) {
                (F4::load(sum) + read(table, a.add(U4::load(phases)).add(U4::load(cross)))).store(sum);
                a = a.add(a_step);
            }
        }
        let scale = sign / libm::sqrtf((voices / 2 + 1) as f32);
        let level = Line {first: level.first * scale, step: level.step * scale};
        for (index, (out, sum)) in out.chunks_exact_mut(4).zip(sum.chunks_exact(4)).take(groups).enumerate() {
            (F4::load(out) + F4::load(sum) * level.four(index * 4)).store(out);
        }
    }

    fn finish(&mut self, frames: usize, moved: u32, started: Option<usize>) {
        if let Some(count) = started {self.phases[1..count].copy_from_slice(&self.next_phases[1..count])}
        for (phase, detune) in self.phases.iter_mut().zip(&self.detunes) {
            *phase = phase.wrapping_add(moved).wrapping_add((*detune as u32).wrapping_mul(frames as u32));
        }
    }
}

/// A rate, or a part of the tempo.
pub fn rate(values: &Values, frequency: usize, sync: usize, tempo: usize, beats_per_second: f64) -> f64 {
    let factor = match values[sync] as i32 {
        0 => return libm::exp2(values[frequency] as f64),
        1 => 1.0,
        2 => 2.0 / 3.0,
        _ => 1.5
    };
    libm::exp2((values[tempo] as i32).clamp(0, 11) as f64 - 7.0) * factor * beats_per_second
}

pub fn square(value: f32) -> f64 {value as f64 * value as f64}

impl Voice {
    /// Of the three envelopes, for the editor.
    pub fn stages(&self) -> [f32; 3] {[&self.amp, &self.filter_envelope, &self.modulation].map(Envelope::stage)}

    pub fn lfo_phase(&self) -> f32 {self.lfo.phase()}

    /// Computes the sources and the controls, then renders everything up to the filter.
    pub fn render(&mut self, shared: &Shared, order: &mut Order, random: &mut Random, out: &mut Frames) {
        let (frames, sample_rate) = (shared.frames, shared.sample_rate);
        let event = core::mem::take(&mut order.new).then_some(order.event);
        // a legato note goes on
        let stays = event == Some(Event::On) && self.was_on && shared.values[LEGATO] != 0.0;
        if let Some(event) = event {self.was_on = event == Event::On}
        let started = event == Some(Event::On) && !stays;
        self.started = started;
        match event {
            Some(Event::On) if started => [&mut self.amp, &mut self.filter_envelope, &mut self.modulation].into_iter().for_each(Envelope::start),
            Some(Event::Off) => [&mut self.amp, &mut self.filter_envelope, &mut self.modulation].into_iter().for_each(Envelope::release),
            Some(Event::Kill) => self.amp.kill(),
            _ => {}
        }
        if event == Some(Event::On) {
            self.key = order.key.key;
            self.velocity = order.key.velocity;
        }

        let mut values = *shared.values;
        let routes = shared.routes;
        for route in routes.all() {
            if route.late && !is_global(route.target) {values[route.target] += self.sources[route.source] * route.amount}
        }
        let now = |route: &Route| !route.late && !is_global(route.target);
        let [velocity, note] = [self.velocity, self.key / 127.0];
        self.sources[VELOCITY] = velocity;
        self.sources[NOTE] = note;
        for source in [VELOCITY, NOTE] {routes.apply(&mut values, source, self.sources[source], now)}

        if started {
            // the order in which the original draws them: a source that moves something comes first
            let [lfo_first, random_first] = [POLY_LFO, RANDOM].map(|source| routes.all().iter().any(|route| route.source == source));
            if random_first {self.random = random.bipolar()}
            if lfo_first {self.lfo.restart(random)}
            if values[NOISE_VOLUME] != 0.0 {self.noise = random.unipolar()}
            self.scatter(&values, random);
            if !lfo_first {self.lfo.restart(random)}
            if !random_first {self.random = random.bipolar()}
        }
        self.sources[RANDOM] = self.random;
        routes.apply(&mut values, RANDOM, self.random, now);
        for source in routes.voice_order {
            let shape = |[attack, decay, sustain, release]: [usize; 4]|
                Shape {attack: values[attack], decay: values[decay], sustain: values[sustain], release: values[release]};
            let value = match source {
                AMP_ENVELOPE => self.amp.next(shape([AMP_ATTACK, AMP_DECAY, AMP_SUSTAIN, AMP_RELEASE]), frames, sample_rate),
                FILTER_ENVELOPE => self.filter_envelope.next(shape([FIL_ATTACK, FIL_DECAY, FIL_SUSTAIN, FIL_RELEASE]), frames, sample_rate),
                MOD_ENVELOPE => self.modulation.next(shape([MOD_ATTACK, MOD_DECAY, MOD_SUSTAIN, MOD_RELEASE]), frames, sample_rate),
                _ => {
                    let hz = rate(&values, POLY_LFO_FREQUENCY, POLY_LFO_SYNC, POLY_LFO_TEMPO, shared.beats_per_second);
                    self.lfo.next(values[POLY_LFO_WAVEFORM] as usize, hz / sample_rate, frames, random) * values[POLY_LFO_AMPLITUDE]
                }
            };
            self.sources[source] = value;
            routes.apply(&mut values, source, value, now);
        }

        let tracked = 1.0 + values[VELOCITY_TRACK] * (velocity - 1.0);
        self.gain = self.level.line((self.sources[AMP_ENVELOPE] * tracked) as f64, started, frames);
        let key = self.portamento(&values, event == Some(Event::On), order, shared);
        *out = [0.0; BLOCK + 4];
        self.oscillate(&values, shared, key, out);
        self.sub(&values, shared, key, out);
        self.hiss(values[NOISE_VOLUME], frames, out);
        self.feed_back(&values, shared, key, out);
        if values[FILTER_ON] != 0.0 {self.set_filter(&values, shared)}
        self.formant_at = [values[FORMANT_X], values[FORMANT_Y]];
        if values[STUTTER_ON] != 0.0 {
            let [stutter, resample] = [(STUTTER_FREQUENCY, STUTTER_SYNC, STUTTER_TEMPO), (STUTTER_RESAMPLE_FREQUENCY, STUTTER_RESAMPLE_SYNC, STUTTER_RESAMPLE_TEMPO)]
                .map(|(frequency, sync, tempo)| sample_rate / rate(&values, frequency, sync, tempo, shared.beats_per_second));
            self.stutter.set(stutter, resample, values[STUTTER_SOFTNESS]);
        }
    }

    // the unison's phases are left to chance, they take effect a part of a block later, as in the original
    fn scatter(&mut self, values: &Values, random: &mut Random) {
        self.sub_phase = 0;
        let counts = [OSC_1_UNISON_VOICES, OSC_2_UNISON_VOICES].map(|target| (values[target] as i32).clamp(1, UNISON as i32) as usize);
        for (oscillator, count) in self.oscillators.iter_mut().zip(counts) {
            oscillator.phases[0] = 0;
            oscillator.cross = 0;
            for phase in &mut oscillator.next_phases[1..count] {*phase = random.next().wrapping_mul(2)}
        }
    }

    // the key it plays now
    fn portamento(&mut self, values: &Values, pressed: bool, order: &Order, shared: &Shared) -> f64 {
        let target = self.key as f64;
        let mode = values[PORTAMENTO_TYPE] as i32;
        if mode == 0 {
            self.glide = target;
            return target;
        }
        if pressed {self.glide = if mode == 1 && order.pressed <= 1 {target} else {order.before as f64}}
        if self.glide == target {return target}
        let seconds = libm::exp2(values[PORTAMENTO] as f64) * shared.sample_rate;
        let mut first = target;
        for index in 0..shared.frames {
            let step = 0.4 / seconds;
            self.glide = if target <= self.glide {(self.glide - step).max(target)} else {(self.glide + step).min(target)};
            let distance = target - self.glide;
            self.glide += distance * distance.abs() * 0.07 / seconds;
            if index == 0 {first = self.glide}
        }
        first
    }

    fn oscillate(&mut self, values: &Values, shared: &Shared, key: f64, out: &mut Frames) {
        let frames = shared.frames;
        let mut phases: [Phases; 2] = [[0; BLOCK + 4]; 2];
        let mut levels = [Line::default(); 2];
        let mut counts = [1; 2];
        let started = self.started;
        for (index, oscillator) in self.oscillators.iter_mut().enumerate() {
            let [transpose, tune, count, detune, volume, harmonize] = if index == 0 {
                [OSC_1_TRANSPOSE, OSC_1_TUNE, OSC_1_UNISON_VOICES, OSC_1_UNISON_DETUNE, OSC_1_VOLUME, UNISON_1_HARMONIZE]
            } else {
                [OSC_2_TRANSPOSE, OSC_2_TUNE, OSC_2_UNISON_VOICES, OSC_2_UNISON_DETUNE, OSC_2_VOLUME, UNISON_2_HARMONIZE]
            }.map(|target| values[target]);
            let hz = oscillator.hz.get(key + transpose as f64 + tune as f64, midi_to_hz);
            let increment = oscillator.advance(hz / shared.sample_rate, started, frames, &mut phases[index]);
            counts[index] = (count as i32).clamp(1, UNISON as i32) as usize;
            oscillator.tune((detune, counts[index], harmonize != 0.0), increment);
            levels[index] = oscillator.level.line(square(volume), started, frames);
        }
        let mut crossed: [Phases; 2] = [[0; BLOCK + 4]; 2];
        let depth = values[CROSS_MODULATION] * i32::MAX as f32;
        let [first, second] = &mut self.oscillators;
        if depth != 0.0 {
            let mut now = [first.cross, second.cross];
            let starts = [first.phases[0], second.phases[0]];
            for index in 0..frames {
                crossed[0][index] = now[0];
                crossed[1][index] = now[1];
                let turn = |which: usize| {
                    let phase = now[1 - which].wrapping_add(starts[which]).wrapping_add(phases[which][index]);
                    (parabola(phase as i32 as f32 * (1.0 / TURN as f32)) * depth) as i32 as u32
                };
                now = [turn(0), turn(1)];
            }
            [first.cross, second.cross] = now;
        } else {
            [first.cross, second.cross] = [0; 2];
        }
        let waves = [values[OSC_1_WAVEFORM], values[OSC_2_WAVEFORM]].map(|wave| (wave + 0.5).clamp(0.0, 10.0) as usize);
        for (index, oscillator) in self.oscillators.iter_mut().enumerate() {
            if !levels[index].silent() {
                // the unison is moved by its own modulation, the first by that of the other: as in the original
                oscillator.render(shared, waves[index], counts[index], levels[index], &phases[index], &crossed[1 - index], &crossed[index], out);
            }
            oscillator.finish(frames, phases[index][frames - 1], started.then_some(counts[index]));
        }
    }

    fn sub(&mut self, values: &Values, shared: &Shared, key: f64, out: &mut Frames) {
        let frames = shared.frames;
        let level = self.sub_level.line(square(values[SUB_VOLUME]), self.started, frames);
        let hz = self.sub_hz.get(key - 24.0, midi_to_hz);
        let mut step = (TURN * (hz / shared.sample_rate)) as i32;
        if values[SUB_OCTAVE] != 0.0 {step /= 2}
        if level.silent() {
            self.sub_phase = self.sub_phase.wrapping_add((step as u32).wrapping_mul(frames as u32));
            return;
        }
        // the two halves of a turn, each with a whole wave
        let first = (1.0 - values[SUB_SHUFFLE] as f64).clamp(0.0, 1.0);
        let half = U4::splat((i32::MAX as f64 * first) as u32);
        let [first_scale, second_scale] = [if first > 0.0 {2.0 / first} else {0.0}, 1.0 / (1.0 - 0.5 * first)].map(|scale| F4::splat(scale as f32));
        let wave = (values[SUB_WAVEFORM] + 0.5).clamp(0.0, 10.0) as usize;
        let (table, sign) = shared.waves.table(wave, step.saturating_mul(2));
        let level = Line {first: level.first * sign, step: level.step * sign};
        let step = step as u32;
        let mut before = U4::splat(self.sub_phase).add(U4::from([0, 1, 2, 3].map(|index| step.wrapping_mul(index))));
        for (index, out) in out.chunks_exact_mut(4).take(frames.div_ceil(4)).enumerate() {
            let phase = before.add(U4::splat(step));
            let scaled = before.below(half).select(phase.to_f32() * first_scale, phase.sub(half).to_f32() * second_scale);
            (F4::load(out) + read(table, scaled.to_u32()) * level.four(index * 4)).store(out);
            before = before.add(U4::splat(step.wrapping_mul(4)));
        }
        self.sub_phase = self.sub_phase.wrapping_add(step.wrapping_mul(frames as u32));
    }

    fn hiss(&mut self, volume: f32, frames: usize, out: &mut Frames) {
        let level = square(volume) as f32;
        if level == 0.0 {return}
        for out in &mut out[..frames] {
            let squared = self.noise * self.noise;
            let value = squared - libm::floor(squared);
            *out += level * (2.0 * value - 1.0) as f32;
            self.noise = value + 9.0;
        }
    }

    // a comb tuned to the key
    fn feed_back(&mut self, values: &Values, shared: &Shared, key: f64, out: &mut Frames) {
        let frames = shared.frames;
        let hz = self.feedback_hz.get(key + values[OSC_FEEDBACK_TRANSPOSE] as f64 + values[OSC_FEEDBACK_TUNE] as f64, midi_to_hz);
        let (first, slope) = self.feedback_time.to((shared.sample_rate / hz).min(FEEDBACK as f64 - 8.0), self.started, frames);
        let level = self.feedback_level.line(values[OSC_FEEDBACK_AMOUNT].clamp(-1.0, 1.0) as f64, self.started, frames);
        const MASK: usize = FEEDBACK - 1;
        let start = self.feedback_at;
        if level.silent() {
            for (index, &value) in out[..frames].iter().enumerate() {self.feedback[(start + index) & MASK] = value}
        } else {
            if self.started {
                let clear = (first as usize + 1).min(5000);
                for index in 1..=clear {self.feedback[start.wrapping_sub(index) & MASK] = 0.0}
            }
            let whole = (first as usize).max(1);
            let from = start.wrapping_sub(whole) & MASK;
            if slope == 0.0 && whole > 4 && from >= 4 && from + frames + 4 < FEEDBACK && start + frames + 4 < FEEDBACK {
                let part = F4::splat((first - whole as f64) as f32);
                for (index, out) in out.chunks_exact_mut(4).take(frames.div_ceil(4)).enumerate() {
                    let at = from + index * 4;
                    let (near, far) = (F4::load(&self.feedback[at..at + 4]), F4::load(&self.feedback[at - 1..at + 3]));
                    let value = F4::load(out) + (near + part * (far - near)) * level.four(index * 4);
                    value.store(out);
                    value.store(&mut self.feedback[start + index * 4..start + index * 4 + 4]);
                }
            } else {
                for (index, out) in out[..frames].iter_mut().enumerate() {
                    let past = first + slope * index as f64;
                    let whole = (past as usize).max(1);
                    let at = start + index;
                    let (near, far) = (self.feedback[at.wrapping_sub(whole) & MASK], self.feedback[at.wrapping_sub(whole + 1) & MASK]);
                    *out += (near + (past - whole as f64) as f32 * (far - near)) * (level.first + level.step * index as f32);
                    self.feedback[at & MASK] = *out;
                }
            }
        }
        self.feedback_at = (start + frames) & MASK;
    }

    fn set_filter(&mut self, values: &Values, shared: &Shared) {
        let key = values[CUTOFF] + (self.key - 64.0) * values[KEYTRACK] + self.sources[FILTER_ENVELOPE] * values[FIL_ENV_DEPTH];
        let hz = self.cutoff_hz.get(key as f64, midi_to_hz).clamp(1.0, shared.sample_rate);
        let g = self.tangent.get((hz / shared.sample_rate).min(0.5), |turns| libm::tan(core::f64::consts::PI * turns));
        let style = values[FILTER_STYLE] as usize;
        let resonance = values[RESONANCE] as f64;
        self.filter.drive_to = db_to_gain(values[FILTER_DRIVE] as f64) as f32;
        let (g, k, mix) = if style == 2 {
            let gain = libm::sqrt(db_to_gain(48.0 * resonance - 24.0));
            match values[FILTER_SHELF] as usize {
                0 => (g / libm::sqrt(gain), 1.0, [1.0, gain - 1.0, gain * gain - 1.0]),
                1 => (g, 1.0 / gain, [1.0, (gain * gain - 1.0) / gain, 0.0]),
                _ => (g * libm::sqrt(gain), 1.0, [gain * gain, gain * (1.0 - gain), 1.0 - gain * gain])
            }
        } else {
            let q = libm::exp2(5.0 * resonance.clamp(0.0, 1.0) - 1.0).clamp(0.1, 16.0);
            let k = 1.0 / if style == 1 {libm::sqrt(q)} else {q};
            let blend = values[FILTER_BLEND] as f64;
            let [low, band, high] = [1.0 - blend, 1.0 - (blend - 1.0).abs(), blend - 1.0].map(|part| libm::sqrt(part.clamp(0.0, 1.0)));
            (g, k, [high, band - k * high, low - high])
        };
        self.filter.mix_to = mix.map(|value| value as f32);
        let a = 1.0 / (1.0 + g * (g + k));
        self.filter.coefficients = [a, g * a, g * g * a].map(|value| value as f32);
    }
}
