//! Voices, what they share, and what comes after them.
use crate::arpeggiator::{self, Arpeggiator, Event, Key, Step};
use crate::effects::{Chorus, Delay, Echo, Flanger, Hall, Motion, Phaser, Reverb};
use crate::envelope::{Envelope, Lfo, Shape, Wave};
use crate::filter::{self, Filter, Notes};
use crate::functions::{Chunk, Fade, Random, CHUNK, ZERO};
use crate::group::{Bend, Distortion, Group, Mode, Shared, Start, LANES};
use crate::matrix::{self, moved_volume, target, Matrix, GLOBAL_SOURCES, GLOBAL_TARGETS};
use crate::oscillator::{self, Kind};
use crate::params::{amp, arp, chorus, delay, distortion, envelope, filter as fil, flanger, lfo, osc, phaser, play, reverb,
    AMP, ARP, CHORUS, COUNT, DELAY, DISTORTION, ENVELOPES, FILTERS, FLANGER, LFOS, OSCS, PHASER, PLAY, REVERB};
use crate::simd::{F4, U4};
use crate::tables::{Bank, Drawings, Shapes, Work, WAVE};
use crate::waves::{chip_of, wave_of, DRAWN, FAT_SAW, GROUPS, SINE, TRIANGLE};
use core::array::from_fn;

const GROUP_COUNT: usize = 6;
const VOICES: usize = GROUP_COUNT * LANES;
const MOST_KEYS: usize = 32;
/// The step of the arpeggiator, the sides, X and Y with their moves, and how many voices sound.
pub const SHOWN: usize = 1;
const SILENT: f32 = 1e-6;
const DENOMINATORS: [f32; 9] = [1.0, 2.0, 4.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0];
/// No drawing is longer.
const WAVE_DRAW: usize = 193;
const CHIP_DRAW: usize = 32;
const SPEC_DRAW: usize = 49;

/// A note by its id, one of the host or one of the arpeggiator.
#[derive(Clone, Copy, PartialEq, Default)]
struct Note {id: u32, inner: bool}

#[derive(Clone, Copy, Default)]
struct Voice {note: Note, busy: bool, releasing: bool}

#[derive(Clone, Copy, Default)]
struct Held {note: Note, key: f32, velocity: f32}

/// Values on the way to where the user put them.
struct Smooth {
    volumes: [f32; 3],
    gains: [f32; 3],
    frequencies: [f32; 3],
    widths: [f32; 3],
    /// Position, x and y of each oscillator.
    places: [[f32; 3]; 3],
    level: f32,
    pan: f32,
    threshold: f32,
    bend: f32,
    wheel: f32,
    pad: [f32; 2],
    master: f32
}

struct Rates {fast: Fade, middle: Fade, slow: Fade}

pub struct Engine {
    rate: f32,
    values: [f32; COUNT],
    changed: bool,
    /// Counts the changes of drawings.
    drawn: u32,
    bpm: f32,
    groups: [Group; GROUP_COUNT],
    voices: [Voice; VOICES],
    /// The voices, the one that began last is first.
    history: [u8; VOICES],
    newest: usize,
    held: [Held; MOST_KEYS],
    held_count: usize,
    last_key: Option<f32>,
    oscillators: [oscillator::Settings; 3],
    filters: [filter::Settings; 3],
    banks: [Bank; 3],
    shapes: [Shapes; 4],
    waves: [Wave; 4],
    envelopes: [Shape; 4],
    matrix: Matrix,
    needs_mod: bool,
    needs_lfos: [bool; 4],
    smooth: Smooth,
    rates: Rates,
    moves: [f32; GLOBAL_TARGETS],
    globals: [f32; GLOBAL_SOURCES],
    global_envelope: Envelope,
    global_lfo: Lfo,
    random: Random,
    arpeggiator: Arpeggiator,
    arp: arpeggiator::Settings,
    arp_on: bool,
    mode: u32,
    last_filter: Filter,
    last_gain: F4,
    master: F4,
    phaser: Phaser,
    flanger: Flanger,
    chorus: Chorus,
    delay: Delay,
    reverb: Reverb,
    hall: Hall,
    /// Which effects ran before.
    running: [bool; 5],
    quiet: usize,
    healed: u32,
    pub shown: bool,
    display: [f32; SHOWN],
    work: Work,
    room: [f32; WAVE]
}

fn gain(decibels: f32) -> f32 {if decibels <= -59.99 {0.0} else {libm::exp10f(decibels / 20.0)}}

fn kind_of(number: u32) -> Kind {
    match number {
        2 => Kind::Analog, 3 => Kind::Wavetable, 4 => Kind::Multi, 5 => Kind::Vector, 6 => Kind::Chiptune, 7 => Kind::Frequency,
        8 => Kind::Phase, 15 => Kind::Noise, 20..=22 => Kind::Drawn, _ => Kind::Off
    }
}

const UNISON: [(usize, f32, &[f32], &[u8]); 6] = [
    (1, 1.0, &[0.0], &[0]),
    (2, 0.86, &[-1.0, 1.0], &[0, 1]),
    (3, 0.75, &[-1.0, 0.0, 1.0], &[0, 1, 2]),
    (4, 0.65, &[-1.0, -0.33333, 0.33333, 1.0], &[2, 0, 3, 1]),
    (6, 0.53, &[-1.0, -0.6, -0.2, 0.2, 0.6, 1.0], &[1, 4, 2, 0, 5, 3]),
    (12, 0.45, &[-1.0, -0.8181, -0.6363, -0.45454, -0.2787, -0.0909, 0.0909, 0.2787, 0.45454, 0.6363, 0.8181, 1.0],
        &[3, 9, 6, 10, 7, 4, 0, 11, 5, 1, 8, 2])
];

macro_rules! shared {
    ($self:ident, $glide:expr, $threshold:expr) => {{
        let values = &$self.values;
        let on = |index: usize| values[index] != 0.0;
        Shared {
            rate: $self.rate,
            oscillators: &$self.oscillators,
            filters: &$self.filters,
            banks: &$self.banks,
            matrix: &$self.matrix,
            envelopes: &$self.envelopes,
            waves: &$self.waves,
            shapes: &$self.shapes,
            lfo_reset: from_fn(|index| on(LFOS[index] + lfo::RESET)),
            needs_mod: $self.needs_mod,
            needs_lfos: from_fn(|index| $self.needs_lfos[index]),
            volumes: $self.smooth.volumes,
            gains: from_fn(|index| $self.smooth.gains[index]),
            inputs: from_fn(|index| from_fn(|osc| on(FILTERS[index] + fil::OSC1 + osc))),
            chained: on(FILTERS[1] + fil::FILTER1),
            outputs: [on(AMP + amp::FILTER1), on(AMP + amp::FILTER2)],
            level: $self.smooth.level,
            velocity: values[AMP + amp::VELOCITY],
            pan: $self.smooth.pan,
            width: values[PLAY + play::WIDTH],
            detune: values[PLAY + play::DETUNE],
            distortion: Distortion {
                on: on(DISTORTION + distortion::ON),
                bend: match values[DISTORTION + distortion::ALGORITHM] as u32 {2 => Bend::Fold, 3 => Bend::Zero, _ => Bend::Clamp},
                threshold: $threshold,
                mix: values[DISTORTION + distortion::MIX]
            },
            bend: $self.smooth.bend * values[PLAY + play::BEND_RANGE],
            glide: $glide,
            globals: $self.globals
        }
    }};
}

impl Engine {
    pub fn init(&mut self, rate: f32) {
        self.rate = rate;
        self.bpm = 120.0;
        self.work.init();
        self.random = Random::new(99);
        self.rates = Rates {fast: Fade::new(0.995), middle: Fade::new(0.998), slow: Fade::new(0.999)};
        for (index, group) in self.groups.iter_mut().enumerate() {group.init(index as u32 + 1)}
        self.history = from_fn(|index| index as u8);
        self.global_lfo.hold(self.random.bipolar().lane(0));
        self.phaser.align();
        self.flanger.restart();
        self.chorus.align();
        self.changed = true;
        self.mode = 1;
        self.healed = u32::MAX;
    }

    pub fn set(&mut self, index: usize, value: f32) {
        if self.values[index] == value {return}
        self.values[index] = value;
        self.changed = true;
        for start in OSCS {
            if (start + osc::WAVE_DRAW..start + osc::SPEC_DRAW + SPEC_DRAW).contains(&index) {self.drawn = self.drawn.wrapping_add(1)}
        }
    }

    pub fn tempo(&mut self, bpm: f32) {
        if bpm > 0.0 && self.bpm != bpm {
            self.bpm = bpm;
            self.changed = true;
        }
    }

    /// Seconds of the time that is in sync.
    fn synced(&self, numerator: usize, denominator: usize) -> f32 {
        let under = DENOMINATORS[(self.values[denominator] as usize).min(8)];
        (self.values[numerator] + 1.0) / under * 240.0 / self.bpm
    }

    /// Works out everything that follows from the values.
    fn refresh(&mut self) {
        self.changed = false;
        let values = &self.values;
        let rate = self.rate;
        let part = |start: usize, length: usize| &values[start..start + length];
        let drawings = Drawings {
            waves: OSCS.map(|start| part(start + osc::WAVE_DRAW, WAVE_DRAW)),
            chips: OSCS.map(|start| part(start + osc::CHIP_DRAW, CHIP_DRAW)),
            spectra: OSCS.map(|start| part(start + osc::SPEC_DRAW, SPEC_DRAW)),
            version: self.drawn
        };
        for (index, start) in OSCS.into_iter().enumerate() {
            let value = |offset: usize| values[start + offset];
            let on = |offset: usize| values[start + offset] != 0.0;
            let number = value(osc::TYPE) as u32;
            let kind = kind_of(number);
            let settings = &mut self.oscillators[index];
            let wave = value(osc::WAVE) as u32;
            let steps = [value(osc::STEP1), value(osc::STEP2), value(osc::STEP3)];
            *settings = oscillator::Settings {
                kind,
                reset: on(osc::RESET),
                sync: index > 0 && on(osc::SYNC),
                ratio: libm::exp2f(value(osc::OCTAVE) + (value(osc::SEMITONE) + value(osc::FINE) * 0.01) / 12.0),
                pulse: wave == 1,
                drift: value(osc::DRIFT),
                position_mod: value(osc::POSITION_MOD),
                from_lfo: value(osc::POSITION_SOURCE) == 10.0,
                multi_position: value(osc::MULTI_POSITION),
                detune: value(osc::DETUNE) * value(osc::DETUNE),
                spread: value(osc::SPREAD),
                noise: on(osc::CHIP_NOISE),
                arp: on(osc::ARP_ON),
                arp_speed: value(osc::ARP_SPEED),
                steps,
                step_count: if on(osc::STEP3_ON) {3} else {2},
                fm: value(osc::FM),
                exponential: on(osc::FM_EXPONENTIAL),
                modulator: value(osc::MODULATOR_RATIO).max(1.0) / value(osc::CARRIER_RATIO).max(1.0),
                low_pass: value(osc::LOWPASS),
                high_pass: value(osc::HIGHPASS),
                ..*settings
            };
            let bank = &mut self.banks[index];
            let mut load = |slot: usize, wave: u8| bank.load(slot, wave, &drawings, &mut self.work);
            match kind {
                Kind::Analog => load(0, match wave {2 => TRIANGLE, 3 => SINE, _ => FAT_SAW}),
                Kind::Wavetable | Kind::Multi => {
                    let group = GROUPS[(value(osc::WAVETABLE) as usize).clamp(1, GROUPS.len()) - 1];
                    for (slot, wave) in group.into_iter().enumerate() {load(slot, wave)}
                }
                Kind::Vector => for slot in 0..4 {load(slot, wave_of(value(osc::VECTOR_A + slot) as u16))},
                Kind::Chiptune => load(0, chip_of(value(osc::CHIP_WAVE) as u16)),
                Kind::Frequency | Kind::Phase => {
                    let carrier = wave_of(value(osc::CARRIER_WAVE) as u16);
                    load(0, carrier);
                    if kind == Kind::Phase {load(1, (carrier + 1).min(DRAWN + 8))}
                    load(oscillator::MODULATOR, wave_of(value(osc::MODULATOR_WAVE) as u16));
                }
                Kind::Drawn => load(0, DRAWN + index as u8 + (number as u8 - 20) * 3),
                Kind::Off | Kind::Noise => {}
            }
        }
        for (index, start) in FILTERS.into_iter().enumerate() {
            let value = |offset: usize| values[start + offset];
            self.filters[index] = filter::Settings {
                kind: filter::Kind::of(value(fil::TYPE) as u32),
                frequency: self.smooth.frequencies[index],
                resonance: value(fil::RESONANCE),
                velocity: value(fil::VELOCITY),
                envelope: value(fil::ENVELOPE),
                keyboard: value(fil::KEYBOARD),
                saturation: value(fil::SATURATION),
                transition: value(fil::TRANSITION),
                vowels: value(fil::VOWELS),
                curves: filter::vowel_curves(value(fil::VOWEL_LEFT) as usize, value(fil::VOWEL_RIGHT) as usize),
                negative: value(fil::POLARITY) != 0.0,
                ring: value(fil::RING_AMOUNT)
            };
        }
        self.envelopes = ENVELOPES.map(|start| Shape::new(part(start, envelope::LOOP + 1), rate));
        self.matrix.update(values);
        let from_mod = |lfo: bool| self.oscillators.iter().any(|settings| settings.kind == Kind::Wavetable && settings.from_lfo == lfo);
        self.needs_mod = self.matrix.envelopes[0] || from_mod(false);
        self.needs_lfos = self.matrix.lfos;
        self.needs_lfos[0] |= from_mod(true);
        for index in 0..4 {
            let start = LFOS[index];
            let wave = values[start + lfo::WAVE] as usize;
            if self.needs_lfos[index] && wave != 7 {
                self.shapes[index].load(wave - (wave > 7) as usize, &drawings, &mut self.work, &mut self.room);
            }
            let frequency = if values[start + lfo::SYNC] != 0.0 {
                1.0 / self.synced(start + lfo::NUMERATOR, start + lfo::DENOMINATOR)
            } else {values[start + lfo::FREQUENCY]};
            self.waves[index] = Wave {step: frequency / rate, random: wave == 7};
        }
        self.arp = arpeggiator::Settings {
            octaves: values[ARP + arp::OCTAVES] as usize,
            direction: values[ARP + arp::DIRECTION] as u32,
            steps: values[ARP + arp::STEPS] as usize,
            gate: values[ARP + arp::GATE] * 0.01,
            time: self.synced(ARP + arp::NUMERATOR, ARP + arp::DENOMINATOR),
            one_shot: values[ARP + arp::ONE_SHOT] != 0.0,
            pattern: from_fn(|index| {
                let start = ARP + arp::ON1 + index * 4;
                Step {on: values[start] != 0.0, transpose: values[start + 1], first: values[start + 2], second: values[start + 3]}
            })
        };
        let hall = Hall([values[REVERB + reverb::DELAY] * 0.001, values[REVERB + reverb::HALL], values[REVERB + reverb::DAMPING],
            values[REVERB + reverb::EQ_GAIN], values[REVERB + reverb::EQ_FREQUENCY], values[REVERB + reverb::MIX]]);
        if hall != self.hall {
            self.hall = hall;
            self.reverb.set(hall, rate);
        }
        let mode = self.values[PLAY + play::MODE] as u32;
        if mode != self.mode {
            self.mode = mode;
            self.stop();
        }
        let arp_on = self.values[ARP + arp::ON] != 0.0;
        if arp_on != self.arp_on {
            self.arp_on = arp_on;
            self.arpeggiator.clear();
            self.release_all();
        } else if arp_on && self.arpeggiator.is_busy() {
            let random = &mut self.random;
            self.arpeggiator.arrange(&self.arp, || random.next().array()[0]);
        }
    }

    /// Moves everything that glides, straight to its place at first.
    fn glide(&mut self, length: usize, at_once: bool) -> [f32; 2] {
        let (values, smooth) = (&self.values, &mut self.smooth);
        let Rates {fast, middle, slow} = &self.rates;
        let go = |fade: &Fade, value: &mut f32, target: f32| {
            if at_once {*value = target}
            fade.follow(value, target, length)
        };
        for (index, start) in OSCS.into_iter().enumerate() {
            let settings = &mut self.oscillators[index];
            go(fast, &mut smooth.volumes[index], gain(values[start + osc::VOLUME]));
            settings.width = go(middle, &mut smooth.widths[index], values[start + osc::PULSE_WIDTH].clamp(0.02, 0.98));
            let places = &mut smooth.places[index];
            settings.position = go(slow, &mut places[0], values[start + osc::POSITION]);
            settings.x = go(slow, &mut places[1], values[start + osc::X]);
            settings.y = go(slow, &mut places[2], values[start + osc::Y]);
        }
        for (index, start) in FILTERS.into_iter().enumerate() {
            go(fast, &mut smooth.gains[index], gain(values[start + fil::GAIN]));
            go(middle, &mut smooth.frequencies[index], values[start + fil::FREQUENCY]);
            self.filters[index].frequency = smooth.frequencies[index];
        }
        go(fast, &mut smooth.level, libm::exp10f(values[AMP + amp::GAIN] / 20.0));
        go(middle, &mut smooth.pan, values[AMP + amp::PAN]);
        go(fast, &mut smooth.master, libm::exp10f(values[PLAY + play::MASTER] / 20.0));
        go(middle, &mut smooth.bend, values[PLAY + play::BEND]);
        go(middle, &mut smooth.wheel, values[PLAY + play::WHEEL]);
        go(middle, &mut smooth.pad[0], values[PLAY + play::X]);
        go(middle, &mut smooth.pad[1], values[PLAY + play::Y]);
        let boost = 1.0 - values[DISTORTION + distortion::BOOST];
        go(middle, &mut smooth.threshold, boost * boost * boost)
    }

    pub fn note_on(&mut self, id: u32, key: f32, velocity: f32) {
        if self.changed {self.prepare()}
        if self.arp_on {
            let random = &mut self.random;
            self.arpeggiator.press(Key {id, key, velocity}, &self.arp, || random.next().array()[0]);
            self.quiet = 0;
        } else {
            self.press(Held {note: Note {id, inner: false}, key, velocity}, [0.0; 2], true);
        }
    }

    pub fn note_off(&mut self, id: u32) {
        if self.changed {self.prepare()}
        if self.arp_on {
            let random = &mut self.random;
            self.arpeggiator.lift(id, &self.arp, || random.next().array()[0]);
        } else {
            self.lift(Note {id, inner: false});
        }
    }

    fn prepare(&mut self) {
        self.refresh();
        if self.healed == u32::MAX {
            self.healed = 0;
            self.glide(0, true);
        }
    }

    fn mode(&self) -> Mode {match self.mode {0 => Mode::Legato, 2 => Mode::Retrigger, _ => Mode::Poly}}

    /// Starts a note, `keep` puts it on the stack of a single voice.
    fn press(&mut self, held: Held, mods: [f32; 2], keep: bool) {
        self.quiet = 0;
        let mode = self.mode();
        if mode != Mode::Poly && keep {
            if self.held_count == MOST_KEYS {
                self.held.copy_within(1.., 0);
                self.held_count -= 1;
            }
            self.held[self.held_count] = held;
            self.held_count += 1;
        }
        self.global_envelope.resume(mode == Mode::Retrigger);
        let on = |index: usize| self.values[index] != 0.0;
        if on(LFOS[3] + lfo::RESET) {self.global_lfo.restart()}
        if on(PHASER + phaser::RESET) {self.phaser.restart()}
        if on(FLANGER + flanger::RESET) {self.flanger.restart()}
        if on(CHORUS + chorus::RESET) {self.chorus.restart()}
        let wanted = self.values[PLAY + play::UNISON] as usize;
        let (count, quieter, places, order) = UNISON.into_iter().find(|entry| entry.0 == wanted).unwrap_or(UNISON[0]);
        let last_key = self.last_key.unwrap_or(held.key);
        for index in 0..count {
            let voice = if mode == Mode::Poly {self.find()} else {index};
            self.history_first(voice);
            self.voices[voice] = Voice {note: held.note, busy: true, releasing: false};
            let start = Start {
                key: held.key, last_key, velocity: held.velocity, place: places[index], detune_place: places[order[index] as usize],
                quieter, unison: count > 1, mods, mode
            };
            let shared = shared!(self, [0.0; 2], [0.0; 2]);
            self.groups[voice / LANES].start(voice % LANES, &start, &shared);
            self.newest = voice;
        }
        self.last_key = Some(held.key);
    }

    /// A voice that is free, or the oldest that was released, or the oldest.
    fn find(&self) -> usize {
        if let Some(free) = self.voices.iter().position(|voice| !voice.busy) {return free}
        let old = self.history.iter().rev().find(|&&voice| self.voices[voice as usize].releasing);
        *old.unwrap_or(&self.history[VOICES - 1]) as usize
    }

    fn history_first(&mut self, voice: usize) {
        let place = self.history.iter().position(|&other| other as usize == voice).unwrap_or(VOICES - 1);
        self.history.copy_within(0..place, 1);
        self.history[0] = voice as u8;
    }

    fn lift(&mut self, note: Note) {
        if self.mode() != Mode::Poly {
            if let Some(index) = self.held[..self.held_count].iter().position(|held| held.note == note) {
                let was_last = index + 1 == self.held_count;
                self.held.copy_within(index + 1..self.held_count, index);
                self.held_count -= 1;
                if was_last && self.held_count > 0 {self.press(self.held[self.held_count - 1], [0.0; 2], false)}
            }
        }
        let shared = shared!(self, [0.0; 2], [0.0; 2]);
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if voice.busy && !voice.releasing && voice.note == note {
                voice.releasing = true;
                self.groups[index / LANES].release(index % LANES, &shared);
            }
        }
        self.end_global();
    }

    fn end_global(&mut self) {
        let is_held = |index: usize| self.groups[index / LANES].envelopes[0][index % LANES].is_held();
        if !(0..VOICES).any(is_held) {self.global_envelope.release(&self.envelopes[3], self.global_moves())}
    }

    fn global_moves(&self) -> [f32; 4] {from_fn(|part| self.moves[matrix::GLOBAL_ENVELOPE + part])}

    fn release_all(&mut self) {
        self.held_count = 0;
        let shared = shared!(self, [0.0; 2], [0.0; 2]);
        for (index, voice) in self.voices.iter_mut().enumerate() {
            if voice.busy && !voice.releasing {
                voice.releasing = true;
                self.groups[index / LANES].release(index % LANES, &shared);
            }
        }
        self.end_global();
    }

    /// Every voice ends right now.
    fn stop(&mut self) {
        for group in &mut self.groups {group.silence()}
        self.voices = [Voice::default(); VOICES];
        self.held_count = 0;
        self.arpeggiator.clear();
        self.global_envelope = Envelope::default();
    }

    pub fn all_off(&mut self) {
        self.arpeggiator.clear();
        self.release_all();
    }

    pub fn silence(&mut self) {
        self.stop();
        self.last_key = None;
        self.running = [false; 5];
        self.last_filter.start(U4::splat(u32::MAX));
        self.quiet = usize::MAX;
        self.moves = [0.0; GLOBAL_TARGETS];
    }

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.changed {self.prepare()}
        let length = left.len();
        let echoing = self.running.iter().any(|&on| on);
        let patience = (self.rate * if echoing {4.5} else {0.5}) as usize;
        if self.quiet > patience && self.groups.iter().all(|group| group.active == 0) && !self.arpeggiator.is_busy() {
            left.fill(0.0);
            right.fill(0.0);
            // the knobs go on
            for _ in 0..length / CHUNK {self.glide(CHUNK, false);}
            self.running = [false; 5];
            return;
        }
        let mut from = 0;
        while from < length {
            let mut count = CHUNK.min(length - from);
            if self.matrix.fast_globals {count = 1}
            if self.arp_on {count = count.min(self.walk(count))}
            self.chunk(&mut left[from..from + count], &mut right[from..from + count]);
            from += count;
        }
        self.healed += 1;
        if self.healed >= 256 {
            self.healed = 0;
            for group in &mut self.groups {group.heal()}
            self.last_filter.heal();
        }
    }

    /// Plays what the arpeggiator has now, and says how many samples come before its next note.
    fn walk(&mut self, most: usize) -> usize {
        let speed = libm::exp2f(self.moves[matrix::ARP]) / self.rate;
        let gate = self.moves[matrix::ARP + 1];
        for _ in 0..16 {
            let random = &mut self.random;
            match self.arpeggiator.poll(&self.arp, gate, || random.next().array()[0]) {
                Some(Event::Start {id, key, velocity, first, second}) =>
                    self.press(Held {note: Note {id, inner: true}, key, velocity}, [first, second], true),
                Some(Event::End {id}) => self.lift(Note {id, inner: true}),
                None => break
            }
        }
        let count = self.arpeggiator.wait(&self.arp, speed, gate).min(most);
        self.arpeggiator.advance(speed * count as f32);
        count
    }

    fn chunk(&mut self, left: &mut [f32], right: &mut [f32]) {
        let length = left.len();
        let threshold = self.glide(length, false);
        let (newest, lane) = (self.newest / LANES, self.newest % LANES);
        self.matrix.move_globals(&self.groups[newest].sources, lane, &mut self.moves);
        let pad: [f32; 2] = from_fn(|axis| (self.smooth.pad[axis] + self.moves[matrix::PAD + axis]).clamp(0.0, 1.0));
        if self.matrix.envelopes[1] {
            let moves = self.global_moves();
            self.globals[0] = self.global_envelope.advance(&self.envelopes[3], moves, length);
        }
        if self.needs_lfos[3] {
            let random = &mut self.random;
            self.globals[1] = self.global_lfo.advance(&self.waves[3], &self.shapes[3], self.moves[matrix::GLOBAL_LFO], length,
                || random.bipolar().lane(0));
        }
        self.globals[2..].copy_from_slice(&[pad[0], pad[1], self.smooth.wheel, self.smooth.bend, 1.0]);
        let glide = libm::powf(self.values[PLAY + play::GLIDE], 44800.0 / self.rate) + self.moves[matrix::GLIDE];
        let glide = if glide < 0.01 {0.0} else {0.9985 + 0.0014 * glide.min(1.0)};
        let glide = [glide, libm::powf(glide, length as f32)];
        let shared = shared!(self, glide, threshold);
        let (mut lefts, mut rights) = ([ZERO; CHUNK], [ZERO; CHUNK]);
        let mut playing = false;
        for (index, group) in self.groups.iter_mut().enumerate() {
            if group.active == 0 {continue}
            playing = true;
            let ended = group.render(length, &shared, &mut lefts, &mut rights);
            crate::simd::each_lane(ended, |lane| self.voices[index * LANES + lane] = Voice::default());
        }
        let mut sound = [ZERO; CHUNK];
        for index in 0..length {sound[index] = F4::from([lefts[index].sum(), rights[index].sum(), 0.0, 0.0])}
        let chunk = Chunk {length, step: 1.0 / length as f32, fresh: U4::splat(0)};
        let moves: [F4; matrix::FILTER] = from_fn(|index| F4::splat(self.moves[matrix::LAST_FILTER + index]));
        if self.filters[2].kind != filter::Kind::Off {
            let sources = &self.groups[newest].sources;
            let notes = Notes {
                key: F4::splat(self.last_key.unwrap_or(0.0)),
                velocity: F4::splat(sources[matrix::FROM_VELOCITY].lane(lane)),
                envelope: F4::splat(sources[matrix::FROM_ENVELOPES + 1].lane(lane))
            };
            self.last_filter.render(&chunk, &self.filters[2], &notes, &moves, self.rate, &mut sound);
            let mut gain = chunk.line(&mut self.last_gain, moved_volume(self.smooth.gains[2], moves[target::GAIN]));
            for value in &mut sound[..length] {*value = *value * gain.next()}
        }
        for place in 0..5 {
            for effect in 0..5 {
                let start = [DELAY, PHASER, FLANGER, CHORUS, REVERB][effect];
                if self.values[start + delay::POSITION] as usize != place {continue}
                let on = self.values[start + delay::ON] != 0.0;
                let first = on && !self.running[effect];
                self.running[effect] = on;
                if on {self.effect(effect, first, &chunk, &mut sound)}
            }
        }
        let master = moved_volume(self.smooth.master, F4::splat(self.moves[matrix::MASTER]));
        let mut master = chunk.line(&mut self.master, master);
        let mut peaks = [0.0_f32; 2];
        for index in 0..length {
            let [a, b, ..] = (sound[index] * master.next()).array();
            (left[index], right[index]) = (a, b);
            peaks = [peaks[0].max(a.abs()), peaks[1].max(b.abs())];
        }
        self.quiet = if playing || peaks[0].max(peaks[1]) > SILENT {0} else {self.quiet.saturating_add(length)};
    }

    /// What an effect with an LFO is told, its first moves are for rate and amount.
    fn motion(&self, start: usize, sync: usize, moves: usize, right: f32) -> Motion {
        let frequency = if self.values[start + sync] != 0.0 {1.0 / self.synced(start + sync + 1, start + sync + 2)} else {
            self.values[start + phaser::RATE]
        };
        let faster = self.moves[moves];
        Motion {
            steps: [right, 2.0].map(|octaves| frequency / self.rate * if faster == 0.0 {1.0} else {libm::exp2f(2.0 * octaves * faster)}),
            amount: self.values[start + phaser::AMOUNT],
            ..Motion::default()
        }
    }

    fn effect(&mut self, effect: usize, first: bool, chunk: &Chunk, sound: &mut crate::functions::Buffer) {
        let chunk = &Chunk {fresh: if first {U4::splat(u32::MAX)} else {U4::splat(0)}, ..*chunk};
        let rate = self.rate;
        match effect {
            0 => {
                let (value, moved) = (|index: usize| self.values[DELAY + index], |index: usize| self.moves[matrix::DELAY + index]);
                let synced = value(delay::SYNC) != 0.0;
                let time = if synced {self.synced(DELAY + delay::NUMERATOR, DELAY + delay::DENOMINATOR)} else {value(delay::TIME)};
                let echo = Echo {
                    time,
                    stretch: if moved(0) == 0.0 {1.0} else {libm::powf(3.0, moved(0))},
                    feedback: value(delay::FEEDBACK) + moved(1),
                    high_pass: value(delay::HIGHPASS) * if moved(2) == 0.0 {1.0} else {libm::exp2f(moved(2) * 64.0 / 12.0)},
                    ducking: value(delay::DUCKING),
                    dry: value(delay::DRY) + moved(3),
                    wet: value(delay::WET) + moved(4),
                    ping_pong: value(delay::PING_PONG) != 0.0
                };
                if first {self.delay.clear(time)}
                self.delay.render(chunk, &echo, rate, sound);
            }
            1 => {
                let moved = |index: usize| self.moves[matrix::PHASER + index];
                let value = |index: usize| self.values[PHASER + index];
                let motion = Motion {
                    amount: value(phaser::AMOUNT) + moved(1),
                    frequency: value(phaser::FREQUENCY) + moved(2) * 2000.0,
                    feedback: value(phaser::FEEDBACK) * 0.97 + moved(3),
                    mix: value(phaser::MIX) + moved(4),
                    ..self.motion(PHASER, phaser::SYNC, matrix::PHASER, 1.0)
                };
                if first {self.phaser.clear()}
                self.phaser.render(chunk, &motion, rate, sound);
            }
            2 => {
                let moved = |index: usize| self.moves[matrix::FLANGER + index];
                let value = |index: usize| self.values[FLANGER + index];
                let motion = Motion {
                    amount: value(flanger::AMOUNT) + moved(1),
                    feedback: value(flanger::FEEDBACK).clamp(-0.98, 0.98) + moved(2),
                    mix: value(flanger::MIX) + moved(3),
                    ..self.motion(FLANGER, flanger::SYNC, matrix::FLANGER, 2.0)
                };
                if first {self.flanger.clear()}
                self.flanger.render(chunk, &motion, rate, sound);
            }
            3 => {
                let moved = |index: usize| self.moves[matrix::CHORUS + index];
                let value = |index: usize| self.values[CHORUS + index];
                let motion = Motion {
                    feedback: value(chorus::FEEDBACK) + moved(2),
                    mix: value(chorus::MIX) + moved(3),
                    ..self.motion(CHORUS, chorus::SYNC, matrix::CHORUS, 2.0)
                };
                let moved = moved(1);
                if first {self.chorus.clear()}
                self.chorus.render(chunk, &motion, moved, rate, sound);
            }
            _ => {
                if first {self.reverb.clear()}
                self.reverb.render(chunk.length, sound);
            }
        }
    }

    /// What the editor shows.
    pub fn display(&mut self) -> &[f32; SHOWN] {
        self.display[0] = if self.arp_on && self.arpeggiator.is_running() {self.arpeggiator.step as f32} else {-1.0};
        &self.display
    }
}
