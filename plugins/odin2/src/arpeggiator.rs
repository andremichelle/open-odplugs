//! The arpeggiator, a clock of its own that starts with the first key.
const MOST_KEYS: usize = 24;
const MOST_OCTAVES: usize = 6;
const NOTES: usize = MOST_KEYS * MOST_OCTAVES;
const PLAYING: usize = 8;

#[derive(Clone, Copy, Default)]
pub struct Key {pub id: u32, pub key: f32, pub velocity: f32}

#[derive(Clone, Copy)]
pub struct Step {pub on: bool, pub transpose: f32, pub first: f32, pub second: f32}

#[derive(Clone, Copy)]
pub struct Settings {
    pub octaves: usize,
    pub direction: u32,
    pub steps: usize,
    pub gate: f32,
    /// Seconds from step to step.
    pub time: f32,
    pub one_shot: bool,
    pub pattern: [Step; 16]
}

pub enum Event {Start {id: u32, key: f32, velocity: f32, first: f32, second: f32}, End {id: u32}}

pub struct Arpeggiator {
    keys: [Key; MOST_KEYS],
    count: usize,
    /// Every key in every octave, in the order they are walked.
    notes: [Key; NOTES],
    length: usize,
    at: usize,
    pub step: usize,
    since: f32,
    fresh: bool,
    pub done: bool,
    playing: [(u32, f32); PLAYING],
    sounding: usize,
    next: u32
}

const UP: u32 = 10;
const DOWN: u32 = 20;
const UP_DOWN: u32 = 30;
const DOWN_UP: u32 = 40;
const RANDOM: u32 = 50;
const CRAWL_UP: u32 = 60;
const CRAWL_DOWN: u32 = 70;
const EXACT: f32 = 1e-5;

impl Arpeggiator {
    /// Whether a key is held or a note sounds.
    pub fn is_busy(&self) -> bool {self.count > 0 || self.sounding > 0}

    pub fn is_running(&self) -> bool {self.count > 0 && !self.done}

    pub fn press(&mut self, key: Key, settings: &Settings, random: impl FnMut() -> u32) {
        if self.count == MOST_KEYS {return}
        self.keys[self.count] = key;
        self.count += 1;
        if self.count == 1 {self.fresh = true}
        self.done = false;
        self.arrange(settings, random);
    }

    pub fn lift(&mut self, id: u32, settings: &Settings, random: impl FnMut() -> u32) {
        let Some(index) = self.keys[..self.count].iter().position(|key| key.id == id) else {return};
        self.keys.copy_within(index + 1..self.count, index);
        self.count -= 1;
        self.arrange(settings, random);
    }

    pub fn clear(&mut self) {
        self.count = 0;
        self.length = 0;
        self.sounding = 0;
        self.done = false;
    }

    /// Puts the notes in the order of the direction.
    pub fn arrange(&mut self, settings: &Settings, mut random: impl FnMut() -> u32) {
        let (keys, count) = (&mut self.keys, self.count);
        let down = matches!(settings.direction, DOWN | DOWN_UP | CRAWL_DOWN);
        keys[..count].sort_unstable_by(|a, b| if down {b.key.total_cmp(&a.key)} else {a.key.total_cmp(&b.key)});
        let octaves = settings.octaves.clamp(1, MOST_OCTAVES);
        self.length = count * octaves;
        for index in 0..self.length {
            let octave = if down {octaves - 1 - index / count} else {index / count};
            let key = keys[index % count];
            self.notes[index] = Key {key: key.key + 12.0 * octave as f32, ..key};
        }
        if settings.direction == RANDOM {
            for index in (1..self.length).rev() {self.notes.swap(index, random() as usize % (index + 1))}
        }
        // no key, no note goes on
        if count == 0 {for note in &mut self.playing[..self.sounding] {note.1 = f32::MAX}}
    }

    /// How many notes there are before it begins again.
    fn walk(&self, settings: &Settings) -> usize {
        match settings.direction {
            UP_DOWN | DOWN_UP => (self.length * 2).max(1) - 1,
            CRAWL_UP | CRAWL_DOWN => (self.length - self.count + 1) * self.count,
            _ => self.length
        }
    }

    fn note(&self, settings: &Settings) -> Key {
        let place = match settings.direction {
            UP_DOWN | DOWN_UP if self.at >= self.length => self.length * 2 - 2 - self.at,
            CRAWL_UP | CRAWL_DOWN => self.at / self.count + self.at % self.count,
            _ => self.at
        };
        self.notes[place.min(self.length - 1)]
    }

    fn gate(settings: &Settings, moved: f32) -> f32 {
        settings.time * if moved > 0.0 {settings.gate + moved} else {(settings.gate * (1.0 + moved)).max(0.0)}
    }

    /// How many samples until something happens. `speed` is seconds for each sample.
    pub fn wait(&self, settings: &Settings, speed: f32, gate: f32) -> usize {
        let mut seconds = f32::MAX;
        if self.is_running() {seconds = if self.fresh {0.0} else {settings.time - self.since}}
        let gate = Self::gate(settings, gate);
        for note in &self.playing[..self.sounding] {seconds = seconds.min(gate - note.1)}
        if seconds > 1.0 {1 << 16} else {(libm::ceilf(seconds.max(0.0) / speed) as usize).max(1)}
    }

    pub fn advance(&mut self, seconds: f32) {
        self.since += seconds;
        for note in &mut self.playing[..self.sounding] {note.1 += seconds}
    }

    /// The notes that start and end now, one call for each.
    pub fn poll(&mut self, settings: &Settings, gate: f32, mut random: impl FnMut() -> u32) -> Option<Event> {
        if self.is_running() && (self.fresh || self.since >= settings.time - EXACT) {
            if self.fresh {
                self.fresh = false;
                self.at = 0;
                self.step = 0;
            } else {
                self.at += 1;
                if self.at >= self.walk(settings) {
                    let turns = matches!(settings.direction, UP_DOWN | DOWN_UP) && self.walk(settings) > 1;
                    if settings.direction == RANDOM {self.arrange(settings, &mut random)}
                    self.at = turns as usize;
                }
                self.step += 1;
                if self.step >= settings.steps {
                    self.step = 0;
                    if settings.one_shot {
                        self.done = true;
                        return self.end(settings, gate);
                    }
                }
            }
            self.since = 0.0;
            let step = settings.pattern[self.step % 16];
            if step.on {
                let note = self.note(settings);
                if self.sounding == PLAYING {
                    // the oldest one makes room and the step comes with the next call
                    self.playing[0].1 = f32::MAX;
                    self.since = settings.time;
                    self.at = self.at.wrapping_sub(1);
                    self.step = self.step.wrapping_sub(1);
                    return self.end(settings, gate);
                }
                self.next = self.next.wrapping_add(1);
                self.playing[self.sounding] = (self.next, 0.0);
                self.sounding += 1;
                return Some(Event::Start {
                    id: self.next, key: note.key + step.transpose, velocity: note.velocity, first: step.first, second: step.second
                });
            }
        }
        self.end(settings, gate)
    }

    fn end(&mut self, settings: &Settings, gate: f32) -> Option<Event> {
        let gate = Self::gate(settings, gate);
        let index = self.playing[..self.sounding].iter().position(|note| note.1 >= gate - EXACT)?;
        let id = self.playing[index].0;
        self.playing.copy_within(index + 1..self.sounding, index);
        self.sounding -= 1;
        Some(Event::End {id})
    }
}

pub const DIRECTIONS: [u32; 7] = [UP, DOWN, UP_DOWN, DOWN_UP, RANDOM, CRAWL_UP, CRAWL_DOWN];
