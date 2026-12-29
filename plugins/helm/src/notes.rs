//! Which voice plays which key, and the arpeggiator.
use crate::curves::{Random, KILL_SECONDS};

pub const VOICES: usize = 33;
const HELD: usize = 64;

#[derive(Clone, Copy)]
pub struct Key {pub id: u32, pub key: f32, pub velocity: f32}

/// Keys that are down, the first one first.
pub struct Held {keys: [Key; HELD], count: usize}

impl Held {
    pub fn len(&self) -> usize {self.count}

    pub fn all(&self) -> &[Key] {&self.keys[..self.count]}

    pub fn clear(&mut self) {self.count = 0}

    pub fn push(&mut self, key: Key) {
        if self.count == HELD {self.remove(self.keys[0].id)}
        self.keys[self.count] = key;
        self.count += 1;
    }

    pub fn remove(&mut self, id: u32) {
        let mut kept = 0;
        for index in 0..self.count {
            if self.keys[index].id != id {
                self.keys[kept] = self.keys[index];
                kept += 1;
            }
        }
        self.count = kept;
    }
}

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum Event {Off, On, Kill}

/// What a voice was last told.
#[derive(Clone, Copy)]
pub struct Order {
    pub event: Event,
    /// Not yet passed on to the voice.
    pub new: bool,
    pub released: bool,
    pub key: Key,
    /// The key before it, a glide starts there.
    pub before: f32,
    /// How many keys were down with it.
    pub pressed: usize
}

pub struct Allocator {
    pub orders: [Order; VOICES],
    active: [u8; VOICES],
    active_count: usize,
    free: [u8; VOICES],
    free_count: usize,
    held: Held,
    last: Option<f32>,
    pub polyphony: usize,
    pub legato: bool,
    /// The LFOs and the steps start again at this frame.
    pub restart: Option<usize>
}

impl Allocator {
    pub fn init(&mut self) {
        self.free = core::array::from_fn(|index| index as u8);
        self.free_count = VOICES;
        self.active_count = 0;
        self.held.clear();
        self.last = None;
        self.restart = None;
    }

    pub fn active(&self) -> &[u8] {&self.active[..self.active_count]}

    pub fn is_idle(&self) -> bool {self.active_count == 0 && self.held.len() == 0}

    pub fn note_on(&mut self, key: Key, offset: usize) {
        if self.held.len() < self.polyphony || !self.legato {self.restart = Some(offset)}
        let voice = self.grab();
        self.held.remove(key.id);
        self.held.push(key);
        self.start(voice, key, self.held.len());
    }

    pub fn note_off(&mut self, id: u32, offset: usize) {
        let mut playing = [0; VOICES];
        let mut count = 0;
        for &voice in self.active() {
            if self.orders[voice as usize].key.id == id {
                playing[count] = voice as usize;
                count += 1;
            }
        }
        if self.held.len() > self.polyphony && count > 0 && !self.legato {self.restart = Some(offset)}
        self.held.remove(id);
        for &voice in &playing[..count] {
            let order = self.orders[voice];
            if self.held.len() > 0 && self.polyphony <= self.held.len() && order.event != Event::Kill {
                // the key that is down longest gets the voice
                self.tell(voice, Event::Kill);
                let voice = self.grab();
                let oldest = self.held.all()[0];
                self.held.remove(oldest.id);
                self.held.push(oldest);
                self.start(voice, Key {velocity: order.key.velocity, ..oldest}, self.held.len() + 1);
            } else {
                self.tell(voice, Event::Off);
                self.orders[voice].released = true;
            }
        }
    }

    pub fn all_off(&mut self) {
        self.held.clear();
        for index in 0..self.active_count {
            let voice = self.active[index] as usize;
            self.tell(voice, Event::Off);
            self.orders[voice].released = true;
        }
    }

    /// Fades out the voices there are too many of.
    pub fn limit(&mut self, polyphony: usize) {
        self.polyphony = polyphony;
        for _ in polyphony..self.active_count {
            let mut excess = self.active_count as i32 - polyphony as i32;
            let (mut released, mut held) = (None, None);
            for &voice in self.active() {
                let order = &self.orders[voice as usize];
                if order.event == Event::Kill {
                    excess -= 1;
                } else if released.is_none() && order.released {
                    released = Some(voice);
                } else if held.is_none() {
                    held = Some(voice);
                }
            }
            if excess <= 0 {return}
            if let Some(voice) = released.or(held) {self.tell(voice as usize, Event::Kill)}
        }
    }

    /// Voices that have become silent, by their place among the active ones.
    pub fn retire(&mut self, silent: &[bool; VOICES]) {
        let mut kept = 0;
        for index in 0..self.active_count {
            let voice = self.active[index];
            if silent[index] {
                self.free[self.free_count] = voice;
                self.free_count += 1;
            } else {
                self.active[kept] = voice;
                kept += 1;
            }
        }
        self.active_count = kept;
    }

    fn tell(&mut self, voice: usize, event: Event) {
        self.orders[voice].event = event;
        self.orders[voice].new = true;
    }

    fn start(&mut self, voice: usize, key: Key, pressed: usize) {
        self.orders[voice] = Order {event: Event::On, new: true, released: false, key, before: self.last.unwrap_or(key.key), pressed};
        self.active[self.active_count] = voice as u8;
        self.active_count += 1;
        self.last = Some(key.key);
    }

    // a free voice, or else a released one, or else the oldest
    fn grab(&mut self) -> usize {
        if self.free_count > 0 && (!self.legato || self.held.len() < self.polyphony || self.active_count < self.polyphony) {
            let voice = self.free[0];
            self.free.copy_within(1..self.free_count, 0);
            self.free_count -= 1;
            return voice as usize;
        }
        let place = self.active().iter().position(|&voice| self.orders[voice as usize].released).unwrap_or(0);
        let voice = self.active[place];
        self.active.copy_within(place + 1..self.active_count, place);
        self.active_count -= 1;
        voice as usize
    }
}

pub struct Settings {pub step: f64, pub gate: f64, pub octaves: usize, pub pattern: usize}

pub struct Arpeggiator {played: Held, phase: f64, index: i32, octave: usize, up: bool, sounding: Option<u32>, ids: u32}

impl Arpeggiator {
    pub fn init(&mut self) {
        self.clear();
        self.phase = 1.0;
        self.index = -1;
        self.up = true;
    }

    pub fn clear(&mut self) {
        self.played.clear();
        self.sounding = None;
    }

    pub fn is_idle(&self) -> bool {self.played.len() == 0}

    pub fn note_on(&mut self, key: Key) {
        if self.played.all().iter().any(|other| other.key == key.key) {return}
        if self.played.len() == 0 {
            self.index = -1;
            self.octave = 0;
            self.phase = 1.0;
        }
        self.played.push(key);
    }

    pub fn note_off(&mut self, id: u32) {self.played.remove(id)}

    pub fn next(&mut self, settings: Settings, frames: usize, sample_rate: f64, voices: &mut Allocator, random: &mut Random) {
        let step = settings.step;
        let shortest = (0.01 + KILL_SECONDS) * step * sample_rate;
        let gate = shortest + settings.gate * (1.0 - shortest);
        let next = self.phase + frames as f64 * step;
        let offset = |phase: f64, from: f64| (((phase - from) / step) as i32).clamp(0, frames as i32 - 1) as usize;
        if next >= gate {
            if let Some(id) = self.sounding.take() {voices.note_off(id, offset(gate, self.phase))}
        }
        if self.played.len() > 0 && next >= 1.0 {
            let key = self.pick(settings.octaves, settings.pattern, random);
            // apart from the ids of the engine's notes
            self.ids = self.ids.wrapping_add(1) | 1 << 31;
            voices.note_on(Key {id: self.ids, ..key}, offset(1.0, self.phase));
            self.sounding = Some(self.ids);
            self.phase = next - 1.0;
        } else {
            self.phase = next;
        }
    }

    fn pick(&mut self, octaves: usize, pattern: usize, random: &mut Random) -> Key {
        let count = self.played.len();
        self.index += 1;
        let (up, down) = (0, 1);
        let order = match pattern {
            0 => {self.up = true; up}
            1 => {self.up = false; down}
            2 => {
                if self.index >= count as i32 - 1 && ((self.octave == 0 && !self.up) || (self.octave + 1 >= octaves && self.up)) {
                    self.index = 0;
                    self.up = !self.up;
                }
                if self.up {up} else {down}
            }
            3 => 2,
            _ => {
                self.index = random.next() as i32 % count as i32;
                self.octave = random.next() as usize % octaves;
                up
            }
        };
        if self.index >= count as i32 {
            self.index = 0;
            self.octave = (self.octave + if self.up {1} else {octaves - 1}) % octaves;
        }
        let place = self.index as usize;
        let keys = self.played.all();
        let rank = |key: &Key| keys.iter().filter(|other| other.key < key.key).count();
        let key = match order {
            0 => keys.iter().find(|key| rank(key) == place),
            1 => keys.iter().find(|key| rank(key) == count - 1 - place),
            _ => keys.get(place)
        }.unwrap_or(&keys[0]);
        Key {key: key.key + 12.0 * self.octave as f32, ..*key}
    }
}
