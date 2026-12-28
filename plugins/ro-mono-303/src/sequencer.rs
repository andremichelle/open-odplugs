//! The patterns: sixteen steps with a note, an octave, a gate, an accent and a slide, played in time with openDAW's
//! transport. This is not the original's sequencer, which is the program in the ROM of the TB-303's CPU.

use abi::{BlockFlags, EventRecord, GrooveFollower, EVENT_NOTE_OFF, EVENT_NOTE_ON};

pub const PATTERNS: usize = 8;
pub const STEPS: usize = 16;
pub const LISTS: usize = 5;
pub const ROOT: f64 = 36.0; // the key C, a held note transposes from here
pub const RATES: [f64; 4] = [480.0, 320.0, 240.0, 120.0]; // 1/8, 1/8 triplet, 1/16, 1/32 in pulses
const ACCENTED: f32 = 1.0;
const PLAIN: f32 = 0.6;
const GATE: f64 = 0.5; // the part of a step its note is held
const OVERLAP: f64 = 0.1; // the part of the next step a sliding note reaches into
const OWN: u32 = 1 << 31; // marks the ids of the notes made here

#[derive(Clone, Copy)]
pub struct Pattern {
    pub length: i32,
    pub lists: [[i32; STEPS]; LISTS] // notes, octaves, gates, accents, slides
}

impl Pattern {
    const EMPTY: Self = Self {length: STEPS as i32, lists: [[0; STEPS]; LISTS]};

    fn steps(&self) -> i64 {self.length.clamp(1, STEPS as i32) as i64}
    fn gate(&self, step: usize) -> bool {self.lists[2][step] != 0}
    fn accent(&self, step: usize) -> bool {self.lists[3][step] != 0}
    fn slide(&self, step: usize) -> bool {self.lists[4][step] != 0}

    fn pitch(&self, step: usize) -> i32 {
        ROOT as i32 + self.lists[0][step].clamp(0, 12) + self.lists[1][step].clamp(-1, 1) * 12
    }
}

#[derive(Clone, Copy)]
struct Sounding {
    id: u32, // 0 is none
    pitch: u32,
    end: f64
}

impl Sounding {
    const NONE: Self = Self {id: 0, pitch: 0, end: 0.0};
}

pub struct Sequencer {
    pub patterns: [Pattern; PATTERNS],
    pub groove: GrooveFollower,
    pub selected: i32, // 0 is off
    pub rate: usize,
    sounding: [Sounding; 2], // a note and the one it slides into
    count: u32,
    playing: bool
}

pub fn is_own(id: u32) -> bool {id & OWN != 0}

impl Sequencer {
    pub fn new(groove: GrooveFollower) -> Self {
        Self {patterns: [Pattern::EMPTY; PATTERNS], groove, selected: 0, rate: 2, sounding: [Sounding::NONE; 2], count: 0, playing: false}
    }

    /// whether the pattern plays, notes from outside transpose it then
    pub fn playing(&self) -> bool {self.playing}

    pub fn silence(&mut self) {self.sounding = [Sounding::NONE; 2]}

    /// the step at `position` for the lamps, -1 while nothing plays
    pub fn step_at(&self, position: f64) -> i32 {
        if !self.playing {return -1}
        let Some(pattern) = self.pattern() else {return -1};
        (libm::floor(position / RATES[self.rate]) as i64).rem_euclid(pattern.steps()) as i32
    }

    fn pattern(&self) -> Option<&Pattern> {self.patterns.get(self.selected.checked_sub(1)? as usize)}

    pub fn generate(&mut self, from: f64, to: f64, flags: BlockFlags, out: &mut [EventRecord]) -> usize {
        let mut writer = Writer {out, count: 0};
        self.playing = flags.transporting() && self.pattern().is_some();
        if !self.playing || flags.discontinuous() {self.release(from, f64::INFINITY, &mut writer)}
        if !self.playing || to <= from {return writer.count}
        let rate = RATES[self.rate];
        let (straight_from, straight_to) = self.groove.straight(from, to, flags.discontinuous());
        let mut index = libm::ceil(straight_from / rate) as i64;
        while (index as f64) * rate < straight_to {
            let position = self.groove.warp(index as f64 * rate).clamp(from, to);
            self.start(index, position, &mut writer);
            index += 1;
        }
        self.release(from, to, &mut writer);
        writer.count
    }

    fn start(&mut self, index: i64, position: f64, writer: &mut Writer) {
        let rate = RATES[self.rate];
        let Some(pattern) = self.pattern().copied() else {return};
        let steps = pattern.steps();
        let step = index.rem_euclid(steps) as usize;
        if !pattern.gate(step) {return}
        let next = (index + 1).rem_euclid(steps) as usize;
        let slides = pattern.slide(step) && pattern.gate(next);
        let at = |steps: f64| self.groove.warp((index as f64 + steps) * rate);
        let end = at(if slides {1.0 + OVERLAP} else {GATE}).max(position + 1.0);
        // what still sounds and does not slide into this note ends first, a slide leaves at most one
        let limit = position + OVERLAP * rate * 2.0;
        for slot in self.sounding.iter_mut() {
            if slot.id != 0 && slot.end > limit {slot.end = position}
        }
        let slot = if self.sounding[0].id == 0 {0} else {1};
        if self.sounding[slot].id != 0 {
            let Sounding {id, pitch, ..} = self.sounding[slot];
            writer.note(EVENT_NOTE_OFF, id, pitch, position, 0.0, 0.0);
        }
        self.count = (self.count + 1) & (OWN - 1);
        let id = self.count | OWN;
        let pitch = pattern.pitch(step) as u32;
        self.sounding[slot] = Sounding {id, pitch, end};
        writer.note(EVENT_NOTE_ON, id, pitch, position, if pattern.accent(step) {ACCENTED} else {PLAIN}, end - position);
    }

    // ends the notes due before `to`, all of them for an infinite one
    fn release(&mut self, from: f64, to: f64, writer: &mut Writer) {
        for slot in self.sounding.iter_mut() {
            if slot.id == 0 || slot.end >= to {continue}
            writer.note(EVENT_NOTE_OFF, slot.id, slot.pitch, if to.is_finite() {slot.end.max(from)} else {from}, 0.0, 0.0);
            *slot = Sounding::NONE;
        }
    }
}

struct Writer<'a> {
    out: &'a mut [EventRecord],
    count: usize
}

impl Writer<'_> {
    fn note(&mut self, kind: u32, id: u32, pitch: u32, position: f64, velocity: f32, duration: f64) {
        let Some(slot) = self.out.get_mut(self.count) else {return};
        *slot = EventRecord {position, offset: 0, kind, id, pitch, velocity, cent: 0.0, duration};
        self.count += 1;
    }
}
