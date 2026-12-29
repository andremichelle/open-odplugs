//! Which voice plays which key, as in the original: a key without a voice waits, and comes back once one is free.
use crate::group::LANES;

pub const VOICES: usize = 32;
const KEYS: usize = 128;
const HELD: usize = 128;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Priority {#[default] Last, Low, High}

#[derive(Clone, Copy, PartialEq)]
pub struct Mode {
    pub voices: usize,
    /// Voices a key plays.
    pub per_key: usize,
    pub priority: Priority,
    /// A key takes the voice it had before.
    pub same_voice: bool,
    /// Which envelopes start again when a voice goes on to another key: that of the volume, that of the filter.
    pub retrigger: [bool; 2]
}

#[derive(Clone, Copy, Default)]
pub struct Voice {pub key: u8, pub held: bool, pub sounds: bool}

/// What the voices do about it.
pub trait Player {
    fn start(&mut self, voice: usize, pitch: f32, velocity: Option<f32>, attacks: [bool; 2], sounds: bool);
    fn stop(&mut self, voice: usize);
    fn silence(&mut self, voice: usize);
}

pub struct Allocator {
    pub voices: [Voice; VOICES],
    pub mode: Mode,
    last: usize,
    clock: u32,
    // of every key: how many voices it lost, when it was pressed, its pitch
    waiting: [u8; KEYS],
    ages: [u32; KEYS],
    pitches: [f32; KEYS],
    // the notes that are down, by id
    notes: [(u32, u8); HELD],
    count: usize
}

impl Allocator {
    pub fn set_mode(&mut self, mode: Mode, player: &mut impl Player) {
        if mode.voices != self.mode.voices {
            for voice in mode.voices..VOICES {
                player.silence(voice);
                self.voices[voice] = Voice::default();
            }
            self.last = mode.voices - 1;
        }
        self.mode = mode;
    }

    pub fn clear(&mut self, player: &mut impl Player) {
        for voice in 0..VOICES {
            player.silence(voice);
            self.voices[voice] = Voice::default();
        }
        self.waiting = [0; KEYS];
        self.count = 0;
    }

    fn start(&mut self, voice: usize, key: usize, velocity: Option<f32>, player: &mut impl Player) {
        let state = &mut self.voices[voice];
        let attacks = self.mode.retrigger.map(|again| again || !state.held);
        player.start(voice, self.pitches[key], velocity, attacks, state.sounds);
        *state = Voice {key: key as u8, held: true, sounds: true};
    }

    fn stop(&mut self, voice: usize, player: &mut impl Player) {
        player.stop(voice);
        self.voices[voice].held = false;
    }

    fn held(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.voices[..self.mode.voices].iter().enumerate().filter(|(_, voice)| voice.held).map(|(index, voice)| (index, voice.key as usize))
    }

    fn to_steal(&self) -> Option<usize> {
        let voice = match self.mode.priority {
            Priority::Last => self.held().min_by_key(|&(_, key)| self.ages[key]),
            Priority::Low => self.held().max_by_key(|&(_, key)| key),
            Priority::High => self.held().min_by_key(|&(_, key)| key)
        };
        voice.map(|(voice, _)| voice)
    }

    fn may_steal(&self, key: usize) -> bool {
        match self.mode.priority {
            Priority::Last => true,
            Priority::Low => self.held().all(|(_, other)| key < other),
            Priority::High => self.held().all(|(_, other)| key > other)
        }
    }

    fn next_waiting(&self) -> Option<usize> {
        let mut waiting = (0..KEYS).filter(|&key| self.waiting[key] > 0);
        match self.mode.priority {
            Priority::Last => waiting.max_by_key(|&key| self.ages[key]),
            Priority::Low => waiting.next(),
            Priority::High => waiting.last()
        }
    }

    pub fn note_on(&mut self, id: u32, key: usize, cent: f32, velocity: f32, player: &mut impl Player) {
        let key = key.min(KEYS - 1);
        if self.count == HELD {
            self.notes.copy_within(1.., 0);
            self.count -= 1;
        }
        self.notes[self.count] = (id, key as u8);
        self.count += 1;
        self.clock += 1;
        self.ages[key] = self.clock;
        self.pitches[key] = key as f32 + cent * 0.01;
        let velocity = Some(velocity);
        let voices = self.mode.voices;
        let mut needed = self.mode.per_key.min(voices);
        let free = voices - self.held().count();
        let steals = self.may_steal(key);
        for voice in 0..voices {
            if needed > 0 && self.voices[voice].held && self.voices[voice].key as usize == key {
                self.start(voice, key, velocity, player);
                needed -= 1;
            }
        }
        if self.mode.same_voice {
            for voice in 0..voices {
                let Voice {key: other, held, ..} = self.voices[voice];
                if needed > 0 && !held && other as usize == key {
                    self.start(voice, key, velocity, player);
                    self.last = voice;
                    needed -= 1;
                }
            }
        }
        let free = free.min(voices - self.held().count());
        while steals && needed > free {
            let Some(voice) = self.to_steal() else {break};
            let other = self.voices[voice].key as usize;
            if other == key {break}
            self.waiting[other] = self.waiting[other].saturating_add(1);
            self.start(voice, key, velocity, player);
            needed -= 1;
        }
        if needed > free {
            self.waiting[key] = self.waiting[key].saturating_add((needed - free) as u8);
            needed = free;
        }
        // from the voice after the last one on
        for step in 1..=voices {
            let voice = (self.last + step) % voices;
            if needed == 0 {break}
            if !self.voices[voice].held {
                self.start(voice, key, velocity, player);
                needed -= 1;
                if needed == 0 {
                    self.last = voice;
                    break;
                }
            }
        }
    }

    pub fn note_off(&mut self, id: u32, player: &mut impl Player) {
        let Some(index) = self.notes[..self.count].iter().position(|&(other, _)| other == id) else {return};
        let key = self.notes[index].1;
        self.notes.copy_within(index + 1..self.count, index);
        self.count -= 1;
        // another note holds it
        if self.notes[..self.count].iter().any(|&(_, other)| other == key) {return}
        let key = key as usize;
        self.waiting[key] = 0;
        for _ in 0..self.mode.per_key {
            let Some(next) = self.next_waiting() else {break};
            let Some(voice) = self.held().find(|&(_, other)| other == key).map(|(voice, _)| voice) else {break};
            self.start(voice, next, None, player);
            self.waiting[next] -= 1;
        }
        for voice in 0..self.mode.voices {
            if self.voices[voice].held && self.voices[voice].key as usize == key {self.stop(voice, player)}
        }
    }

    pub fn all_off(&mut self, player: &mut impl Player) {
        self.waiting = [0; KEYS];
        self.count = 0;
        for voice in 0..VOICES {if self.voices[voice].held {self.stop(voice, player)}}
    }

    /// After a chunk: `sounds` says which voices of four still do.
    pub fn retire(&mut self, group: usize, sounds: [bool; LANES]) {
        for (voice, sounds) in self.voices[group * LANES..][..LANES].iter_mut().zip(sounds) {voice.sounds = sounds}
    }
}
