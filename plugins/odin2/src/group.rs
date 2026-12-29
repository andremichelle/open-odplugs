//! Four voices, from their envelopes to both sides.
use crate::envelope::{Envelope, Lfo, Shape, Stage, Wave};
use crate::filter::{self, Filter, Notes};
use crate::functions::{clamp, exp2, Buffer, Chunk, Random, Third, CHUNK, ZERO};
use crate::matrix::{self, moved_volume, target, Matrix, SOURCES, VOICE_TARGETS};
use crate::oscillator::{self, Kind, Oscillator, Pitch, Starts};
use crate::simd::{each_lane, mask, F4, U4};
use crate::tables::{Bank, Shapes};

pub const LANES: usize = 4;

/// What a voice is told when it begins.
#[derive(Clone, Copy)]
pub struct Start {
    pub key: f32,
    pub last_key: f32,
    pub velocity: f32,
    pub place: f32,
    pub detune_place: f32,
    /// How much quieter each voice of a unison is.
    pub quieter: f32,
    pub unison: bool,
    pub mods: [f32; 2],
    pub mode: Mode
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {Legato, Poly, Retrigger}

#[derive(Clone, Copy, PartialEq)]
pub enum Bend {Clamp, Fold, Zero}

#[derive(Clone, Copy)]
pub struct Distortion {pub on: bool, pub bend: Bend, pub threshold: [f32; 2], pub mix: f32}

/// What all voices share in a chunk.
pub struct Shared<'a> {
    pub rate: f32,
    pub oscillators: &'a [oscillator::Settings; 3],
    pub filters: &'a [filter::Settings; 3],
    pub banks: &'a [Bank; 3],
    pub matrix: &'a Matrix,
    pub envelopes: &'a [Shape; 4],
    pub waves: &'a [Wave; 4],
    pub shapes: &'a [Shapes; 4],
    pub lfo_reset: [bool; 3],
    /// The mod envelope and the LFOs that something listens to.
    pub needs_mod: bool,
    pub needs_lfos: [bool; 3],
    /// Gains where the chunk ends.
    pub volumes: [f32; 3],
    pub gains: [f32; 2],
    /// Which oscillators go into each filter, and whether filter 1 goes into filter 2.
    pub inputs: [[bool; 3]; 2],
    pub chained: bool,
    pub outputs: [bool; 2],
    pub level: f32,
    pub velocity: f32,
    pub pan: f32,
    pub width: f32,
    pub detune: f32,
    pub distortion: Distortion,
    pub bend: f32,
    /// What is left of a glide after one sample and after the chunk.
    pub glide: [f32; 2],
    pub globals: [f32; matrix::GLOBAL_SOURCES]
}

pub struct Group {
    oscillators: [Oscillator; 3],
    filters: [Filter; 2],
    pub envelopes: [[Envelope; LANES]; 3],
    lfos: [[Lfo; LANES]; 3],
    pub sources: [F4; SOURCES],
    moves: [F4; VOICE_TARGETS],
    key: F4,
    target: F4,
    detune_place: F4,
    quieter: F4,
    volumes: [F4; 3],
    gains: [F4; 2],
    level: F4,
    sides: [F4; 2],
    crushed: [Third; 2],
    entries: [F4; 2],
    mix: F4,
    random: Random,
    pub active: u8,
    fresh: u8
}

pub fn frequency_of(key: f32) -> f32 {440.0 * libm::exp2f((key - 69.0) / 12.0)}

impl Group {
    pub fn init(&mut self, seed: u32) {
        self.random = Random::new(seed);
        for oscillator in &mut self.oscillators {oscillator.init(&mut self.random)}
        self.quieter = F4::splat(1.0);
        self.silence();
    }

    pub fn silence(&mut self) {
        self.active = 0;
        self.fresh = 0;
        self.envelopes = [[Envelope::default(); LANES]; 3];
        for oscillator in &mut self.oscillators {oscillator.restart()}
        for filter in &mut self.filters {filter.start(U4::splat(u32::MAX))}
        self.crushed = [Third::new(); 2];
        self.entries = [ZERO; 2];
        self.sources = [ZERO; SOURCES];
        self.level = ZERO;
    }

    fn moves_of(&self, envelope: usize, lane: usize) -> [f32; 4] {
        core::array::from_fn(|part| self.moves[matrix::ENVELOPES + envelope * 4 + part].lane(lane))
    }

    pub fn start(&mut self, lane: usize, start: &Start, shared: &Shared) {
        let lanes = mask(1 << lane);
        let off = self.envelopes[0][lane].stage == Stage::Off;
        let free = if off {lanes} else {U4::splat(0)};
        let shuffle = if start.unison {free} else {U4::splat(0)};
        let last = F4::splat(frequency_of(start.last_key));
        for (oscillator, settings) in self.oscillators.iter_mut().zip(shared.oscillators) {
            oscillator.start(lanes, settings, last, shuffle, free, &mut self.random);
        }
        let poly = start.mode == Mode::Poly;
        if poly {
            for filter in &mut self.filters {filter.start(lanes)}
            for third in &mut self.crushed {third.clear(lanes)}
            for entry in &mut self.entries {*entry = lanes.select(ZERO, *entry)}
            self.level = self.level.with(lane, 0.0);
        }
        for envelope in &mut self.envelopes {
            if poly {envelope[lane].start()} else {envelope[lane].resume(start.mode == Mode::Retrigger)}
        }
        for (lfo, &reset) in self.lfos.iter_mut().zip(&shared.lfo_reset) {
            if reset {lfo[lane].restart()}
            if off {lfo[lane].hold(self.random.bipolar().lane(lane))}
        }
        if off || poly {self.fresh |= 1 << lane}
        self.active |= 1 << lane;
        self.key = self.key.with(lane, start.key);
        self.target = self.target.with(lane, frequency_of(start.key));
        self.detune_place = self.detune_place.with(lane, start.detune_place);
        self.quieter = self.quieter.with(lane, start.quieter);
        for (source, value) in [(matrix::FROM_KEY, start.key / 127.0), (matrix::FROM_VELOCITY, start.velocity),
            (matrix::FROM_RANDOM, self.random.bipolar().lane(lane)), (matrix::FROM_UNISON, start.place),
            (matrix::FROM_ARP, start.mods[0]), (matrix::FROM_ARP + 1, start.mods[1])] {
            self.sources[source] = self.sources[source].with(lane, value);
        }
    }

    pub fn release(&mut self, lane: usize, shared: &Shared) {
        for index in 0..3 {
            let moves = self.moves_of(index, lane);
            self.envelopes[index][lane].release(&shared.envelopes[index], moves);
        }
    }

    /// Adds the four voices to both sides, a lane each. The lanes that ended come back.
    pub fn render(&mut self, length: usize, shared: &Shared, left: &mut Buffer, right: &mut Buffer) -> u8 {
        if !shared.matrix.fast {return self.part(0, length, shared, left, right)}
        // each sample moves the next one
        (0..length).fold(0, |ended, at| ended | self.part(at, 1, shared, left, right))
    }

    fn part(&mut self, at: usize, length: usize, shared: &Shared, left: &mut Buffer, right: &mut Buffer) -> u8 {
        let fresh = mask(core::mem::take(&mut self.fresh));
        let chunk = Chunk {length, step: 1.0 / length as f32, fresh};
        let matrix = shared.matrix;
        let mut ended = 0;
        for (slot, &value) in self.sources[matrix::FROM_GLOBALS..].iter_mut().zip(&shared.globals) {*slot = F4::splat(value)}
        if fresh.any() {
            // a new voice begins with its own velocity and key, not with those of the last one
            for index in matrix::FROM_OSCILLATORS..matrix::FROM_ENVELOPES {self.sources[index] = fresh.select(ZERO, self.sources[index])}
            matrix.move_voices(&self.sources, &mut self.moves);
        }
        for index in 0..3 {
            if index == 2 && !shared.needs_mod {continue}
            let mut levels = [0.0; LANES];
            each_lane(self.active, |lane| {
                let moves = self.moves_of(index, lane);
                levels[lane] = self.envelopes[index][lane].advance(&shared.envelopes[index], moves, length);
                if index == 0 && self.envelopes[0][lane].stage == Stage::Off {ended |= 1 << lane}
            });
            self.sources[matrix::FROM_ENVELOPES + index] = F4::from(levels);
        }
        for index in 0..3 {
            if !shared.needs_lfos[index] {continue}
            let moves = self.moves[matrix::LFOS + index].array();
            let mut values = self.sources[matrix::FROM_LFOS + index].array();
            each_lane(self.active, |lane| {
                let random = &mut self.random;
                values[lane] = self.lfos[index][lane].advance(&shared.waves[index], &shared.shapes[index], moves[lane], length,
                    || random.bipolar().lane(lane));
            });
            self.sources[matrix::FROM_LFOS + index] = F4::from(values);
        }
        matrix.move_voices(&self.sources, &mut self.moves);
        let moves = &self.moves;
        let pitch = Pitch {
            sample_rate: shared.rate, target: self.target, bend: shared.bend, glide: shared.glide[(length > 1) as usize],
            detune: exp2(self.detune_place * F4::splat(shared.detune / 12.0))
        };
        let mut sounds = [[ZERO; CHUNK]; 3];
        let mut starts = Starts {over: [U4::splat(0); CHUNK], at: [U4::splat(0); CHUNK]};
        let leads = shared.oscillators[1..].iter().any(|settings| settings.sync);
        for (index, settings) in shared.oscillators.iter().enumerate() {
            if settings.kind == Kind::Off {continue}
            let moves = &moves[index * matrix::OSCILLATOR..][..matrix::OSCILLATOR];
            let position = self.sources[if settings.from_lfo {matrix::FROM_LFOS} else {matrix::FROM_ENVELOPES + 2}];
            let sound = &mut sounds[index];
            let (lead, own) = if index == 0 {(None, if leads {Some(&mut starts)} else {None})} else {(Some(&starts), None)};
            self.oscillators[index].render(&chunk, settings, &pitch, moves, position, &shared.banks[index].data, lead, own,
                &mut self.random, sound);
            let mut volume = chunk.line(&mut self.volumes[index], moved_volume(shared.volumes[index], moves[target::VOLUME]));
            for value in &mut sound[..length] {*value = *value * volume.next()}
        }
        let raised = (self.key - F4::splat(21.0)).max(ZERO);
        let notes = Notes {key: raised, velocity: self.sources[matrix::FROM_VELOCITY], envelope: self.sources[matrix::FROM_ENVELOPES + 1]};
        let mut filtered = [[ZERO; CHUNK]; 2];
        for index in 0..2 {
            let used = shared.outputs[index] || (index == 0 && shared.chained && shared.outputs[1]) || matrix.fast;
            if !used {continue}
            for (sound, &on) in sounds.iter().zip(&shared.inputs[index]) {
                if on {for (sum, &value) in filtered[index][..length].iter_mut().zip(sound) {*sum = *sum + value}}
            }
            if index == 1 && shared.chained {
                let (first, second) = filtered.split_at_mut(1);
                for (sum, &value) in second[0][..length].iter_mut().zip(&first[0]) {*sum = *sum + value}
            }
            let settings = &shared.filters[index];
            if settings.kind == filter::Kind::Off {continue}
            let moves = &moves[matrix::FILTERS + index * matrix::FILTER..][..matrix::FILTER];
            self.filters[index].render(&chunk, settings, &notes, moves, shared.rate, &mut filtered[index]);
            let mut gain = chunk.line(&mut self.gains[index], moved_volume(shared.gains[index], moves[target::GAIN]));
            for value in &mut filtered[index][..length] {*value = *value * gain.next()}
        }
        if matrix.fast {
            for index in 0..3 {self.sources[matrix::FROM_OSCILLATORS + index] = sounds[index][length - 1]}
            for index in 0..2 {self.sources[matrix::FROM_FILTERS + index] = filtered[index][length - 1]}
        }
        // the amplifier
        let one = F4::splat(1.0);
        let touch = clamp(F4::splat(shared.velocity) + moves[matrix::AMP + 2], 0.0, 1.0);
        let gain = moved_volume(shared.level, moves[matrix::AMP]) * self.quieter
            * (one - touch + touch * self.sources[matrix::FROM_VELOCITY]);
        let pan = clamp(F4::splat(shared.pan) + moves[matrix::AMP + 1] + self.sources[matrix::FROM_UNISON] * F4::splat(shared.width), -1.0, 1.0);
        let mut sides = [chunk.line(&mut self.sides[0], gain * (one - pan.max(ZERO))), chunk.line(&mut self.sides[1], gain * (one + pan.min(ZERO)))];
        let held = Chunk {fresh: U4::splat(0), ..chunk};
        let mut level = held.line(&mut self.level, self.sources[matrix::FROM_ENVELOPES]);
        let [first, second] = &filtered;
        let sum = |index: usize| match shared.outputs {
            [true, true] => first[index] + second[index],
            [true, false] => first[index],
            [false, true] => second[index],
            _ => ZERO
        };
        if shared.distortion.on {
            let distortion = &shared.distortion;
            let moved = moves[matrix::DISTORTION];
            let mut threshold = chunk.between(distortion.threshold);
            let mix = clamp(F4::splat(distortion.mix) + moves[matrix::DISTORTION + 1], 0.0, 1.0);
            let mut mix = chunk.line(&mut self.mix, mix);
            for index in 0..length {
                let dry = sum(index);
                let level = level.next();
                let threshold = clamp((threshold.next() - moved) * F4::splat(0.95) + F4::splat(0.05), 0.05, 1.0);
                let mix = mix.next();
                for (side, target) in [&mut *left, &mut *right].into_iter().enumerate() {
                    let dry = dry * sides[side].next();
                    let wet = crush(&mut self.crushed[side], &mut self.entries[side], dry, threshold, distortion.bend);
                    target[at + index] = target[at + index] + (dry + (wet - dry) * mix) * level;
                }
            }
        } else {
            let [mut a, mut b] = sides;
            for index in 0..length {
                let value = sum(index) * level.next();
                left[at + index] = left[at + index] + value * a.next();
                right[at + index] = right[at + index] + value * b.next();
            }
        }
        self.active &= !ended;
        ended
    }

    pub fn heal(&mut self) {for filter in &mut self.filters {filter.heal()}}
}

/// Three samples for one through the bend, and back.
#[inline(always)]
fn crush(third: &mut Third, last: &mut F4, input: F4, threshold: F4, bend: Bend) -> F4 {
    let step = (input - *last) * F4::splat(1.0 / 3.0);
    let threshold = if bend == Bend::Zero {threshold * F4::splat(0.5) + F4::splat(0.5)} else {threshold};
    let mut value = *last;
    let mut output = ZERO;
    for _ in 0..3 {
        value = value + step;
        output = third.next(match bend {
            Bend::Clamp => value.min(threshold).max(ZERO - threshold),
            Bend::Zero => value.abs().above(threshold).select(ZERO, value),
            Bend::Fold => {
                // a triangle that is straight between both thresholds
                let turns = (value + threshold) / (threshold * F4::splat(4.0));
                let part = (turns - turns.floor()) * F4::splat(4.0);
                (F4::splat(1.0) - (part - F4::splat(2.0)).abs()) * threshold
            }
        });
    }
    *last = input;
    output / threshold
}
