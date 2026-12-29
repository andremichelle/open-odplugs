//! Notes, voices and time.
use crate::group::{Again, Bus, Group, Peaks, Start, LANES};
use crate::noise::Tables;
use crate::output::Output;
use crate::params::{main, MAIN};
use crate::patch::{Patch, OPS};
use crate::simd::F4;
use crate::waves::{self, Wave, WAVES};
use crate::BLOCK;

const GROUPS: usize = 16;
pub const VOICES: usize = GROUPS * LANES;
const KEYS: usize = 32;
/// Operators, both sides, voices.
pub const SHOWN: usize = OPS + 3;
/// What is left of a peak after a block that is quieter.
const FALL: f32 = 0.999;

/// The parameter's least value is no glide at all.
const GLIDE_LEAST: f32 = 3.907;

const HOLDS: usize = 1;
const GOES_ON: usize = 2;

#[derive(Clone, Copy)]
struct Voice {id: u32, key: f32, held: bool, age: u32}

#[derive(Clone, Copy)]
struct Key {id: u32, key: f32, velocity: f32}

/// A glide that the last voice did not finish.
#[derive(Clone, Copy)]
struct Glide {on: bool, key: f32, left: f32, step: f32}

pub struct Engine {
    pub patch: Patch,
    host: f32,
    waves: [Wave; WAVES],
    tables: Tables,
    groups: [Group; GROUPS],
    voices: [Voice; VOICES],
    /// Keys held while one voice plays, the last one is heard.
    keys: [Key; KEYS],
    key_count: usize,
    glide: Glide,
    age: u32,
    changed: bool,
    sounds: bool,
    output: Output,
    peaks: [f32; SHOWN],
    pub shown: bool
}

/// Every voice that sounds and is not fading, if it fits. How many there are.
fn each_voice(groups: &mut [Group], voices: &mut [Voice], fits: impl Fn(&Voice) -> bool, mut action: impl FnMut(&mut Group, usize, &mut Voice)) -> usize {
    let mut count = 0;
    for (index, voice) in voices.iter_mut().enumerate() {
        let (group, lane) = (&mut groups[index / LANES], index % LANES);
        if group.active >> lane & 1 == 0 || group.is_fading(lane) || !fits(voice) {continue}
        action(group, lane, voice);
        count += 1;
    }
    count
}

impl Engine {
    pub fn init(&mut self, sample_rate: f32) {
        self.host = sample_rate;
        waves::fill(&mut self.waves);
        for (index, group) in self.groups.iter_mut().enumerate() {group.init(index)}
        self.set_rate();
    }

    fn set_rate(&mut self) {
        if !self.output.choose(self.host, self.patch.choice(MAIN, main::OVERSAMPLING), self.patch.choice(MAIN, main::RESAMPLER)) {return}
        self.silence();
        self.tables = Tables::new(self.output.rate);
        self.patch.prepare(self.output.rate);
        self.output.follow(&self.patch);
    }

    pub fn set(&mut self, index: usize, value: f32, smooth: bool) {self.patch.set(index, value, smooth && self.sounds)}

    pub fn silence(&mut self) {
        for group in &mut self.groups {group.silence()}
        self.key_count = 0;
        self.glide.on = false;
        self.sounds = false;
        self.output.clear();
    }

    pub fn all_off(&mut self) {
        self.key_count = 0;
        each_voice(&mut self.groups, &mut self.voices, |_| true, |group, lane, _| group.fade(lane));
    }

    fn refresh(&mut self) {
        if !self.sounds {self.changed |= self.patch.settle()}
        self.changed |= self.patch.advance();
    }

    pub fn note_on(&mut self, id: u32, pitch: f32, velocity: f32) {
        self.set_rate();
        self.refresh();
        let velocity = velocity.clamp(0.0, 1.0);
        if self.patch.choice(MAIN, main::PLAY_MODE) == 1 {return self.mono_on(Key {id, key: pitch, velocity})}
        self.key_count = 0;
        if self.patch.is_on(MAIN, main::PIANO_MODE) {
            // a string that is struck again
            let count = each_voice(&mut self.groups, &mut self.voices, |voice| voice.key == pitch && !voice.held, |group, lane, voice| {
                (voice.id, voice.held) = (id, true);
                group.velocity(lane, velocity);
                group.again(lane, Again::Struck, &self.patch);
            });
            if count > 0 {return}
        }
        let count = self.patch.choice(MAIN, main::UNISON).clamp(1, 5);
        let limit = self.patch.choice(MAIN, main::POLY_LIMIT).clamp(1, VOICES);
        while each_voice(&mut self.groups, &mut self.voices, |_| true, |_, _, _| {}) + count > limit.max(count) {
            if !self.steal() {break}
        }
        self.begin(Key {id, key: pitch, velocity}, None);
    }

    /// The note that was let go first, else the oldest, fades.
    fn steal(&mut self) -> bool {
        let now = self.age;
        let mut best: Option<(bool, u32, u32)> = None;
        each_voice(&mut self.groups, &mut self.voices, |_| true, |_, _, voice| {
            let rank = (!voice.held, now.wrapping_sub(voice.age), voice.id);
            if best.is_none_or(|best| (rank.0, rank.1) > (best.0, best.1)) {best = Some(rank)}
        });
        let Some((_, _, id)) = best else {return false};
        each_voice(&mut self.groups, &mut self.voices, |voice| voice.id == id, |group, lane, _| group.fade(lane)) > 0
    }

    fn free_lane(&mut self) -> usize {
        let free = (0..VOICES).find(|index| self.groups[index / LANES].active >> (index % LANES) & 1 == 0);
        // all sound: the oldest of those that fade
        free.unwrap_or_else(|| {
            let fades = |index: &usize| self.groups[index / LANES].is_fading(index % LANES);
            (0..VOICES).max_by_key(|index| (fades(index), self.age.wrapping_sub(self.voices[*index].age))).unwrap_or(0)
        })
    }

    fn begin(&mut self, key: Key, glide: Option<Glide>) {
        let count = self.patch.choice(MAIN, main::UNISON).clamp(1, 5);
        self.age = self.age.wrapping_add(1);
        for index in 0..count {
            let slot = self.free_lane();
            self.voices[slot] = Voice {id: key.id, key: key.key, held: true, age: self.age};
            let (glide, glide_step) = glide.map_or((0.0, 0.0), |glide| {
                let distance = glide.key - key.key;
                (distance, distance / (glide.left * self.glide_blocks()).max(1.0))
            });
            let start = Start {
                key: key.key,
                velocity: key.velocity,
                place: if count > 1 {2.0 * index as f32 / (count - 1) as f32 - 1.0} else {0.0},
                has_center: count > 1 && count % 2 == 1,
                random_phase: index > 0 && self.patch.is_on(MAIN, main::UNISON_RANDOM_PHASE),
                seed: self.age.wrapping_mul(0x9e37_79b9),
                glide,
                glide_step
            };
            self.groups[slot / LANES].start(slot % LANES, &start, &self.patch);
        }
        self.sounds = true;
    }

    /// How many blocks a glide takes, 0 for none.
    fn glide_blocks(&self) -> f32 {
        let milliseconds = libm::exp2f(self.patch.value(MAIN, main::GLIDE));
        if milliseconds < GLIDE_LEAST {0.0} else {milliseconds * 0.001 * self.patch.clock.rate}
    }

    fn mono_on(&mut self, key: Key) {
        if self.key_count == KEYS {
            self.keys.copy_within(1.., 0);
            self.key_count -= 1;
        }
        self.keys[self.key_count] = key;
        self.key_count += 1;
        if self.play(key) {return}
        let glide = core::mem::replace(&mut self.glide.on, false);
        let glide = (glide && self.glide_blocks() > 0.0).then_some(self.glide);
        self.begin(key, glide);
    }

    /// Takes the voices that sound to another key.
    fn play(&mut self, key: Key) -> bool {
        let blocks = self.glide_blocks();
        let count = each_voice(&mut self.groups, &mut self.voices, |_| true, |group, lane, voice| {
            let how = if voice.held {Again::Moved} else {Again::Struck};
            (voice.id, voice.key, voice.held) = (key.id, key.key, true);
            group.move_to(lane, key.key, key.velocity, blocks);
            group.again(lane, how, &self.patch);
        });
        count > 0
    }

    pub fn note_off(&mut self, id: u32) {
        self.refresh();
        if self.patch.choice(MAIN, main::PLAY_MODE) == 1 {
            let Some(at) = self.keys[..self.key_count].iter().position(|key| key.id == id) else {return self.release(id)};
            self.keys.copy_within(at + 1..self.key_count, at);
            self.key_count -= 1;
            if at < self.key_count {return}
            if self.key_count > 0 {
                self.play(self.keys[self.key_count - 1]);
                return;
            }
        }
        self.release(id);
    }

    fn release(&mut self, id: u32) {
        each_voice(&mut self.groups, &mut self.voices, |voice| voice.id == id && voice.held, |group, lane, voice| {
            voice.held = false;
            group.release(lane);
        });
    }

    pub fn tempo(&mut self, bpm: f32) {self.patch.tempo(bpm)}

    /// The song is at so many quarter notes.
    pub fn follow(&mut self, beats: f64) {self.patch.clock.song = beats * self.patch.clock.beat as f64}

    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.sounds {
            self.set_rate();
            if self.output.is_quiet() {
                // the output stage hears of it with the next block
                self.changed |= self.patch.settle();
                self.patch.clock.song += left.len() as f64 / self.host as f64;
                self.peaks.fill(0.0);
                left.fill(0.0);
                right.fill(0.0);
                return;
            }
        }
        for (left, right) in left.iter_mut().zip(right) {
            while self.output.wants() {self.block()}
            [*left, *right] = self.output.pull();
        }
    }

    fn block(&mut self) {
        let was = self.sounds;
        self.changed |= if was {self.patch.advance()} else {self.patch.settle()};
        if self.changed {self.output.follow(&self.patch)}
        let seconds = BLOCK as f64 / self.output.rate as f64;
        self.patch.clock.song += seconds;
        if self.glide.on && self.patch.choice(MAIN, main::GLIDE_CONTINUES) == GOES_ON {
            let share = 1.0 / self.glide_blocks().max(1.0);
            self.glide.left -= share;
            self.glide.key -= self.glide.step;
            self.glide.on = self.glide.left > 0.0;
        }
        let zero = F4::splat(0.0);
        let mut bus = Bus {left: [zero; BLOCK], right: [zero; BLOCK]};
        let mut peaks = Peaks {wanted: self.shown, ops: [0.0; OPS]};
        let keeps = self.patch.choice(MAIN, main::PLAY_MODE) == 1 && self.patch.choice(MAIN, main::GLIDE_CONTINUES) >= HOLDS;
        let mut voices = 0;
        for index in 0..GROUPS {
            let before = self.groups[index].active;
            if before == 0 {continue}
            let last = before.trailing_zeros() as usize;
            let gliding = self.groups[index].gliding(last);
            self.groups[index].render(&self.patch, self.changed, &self.waves, &self.tables, &mut bus, &mut peaks);
            voices += self.groups[index].active.count_ones();
            if keeps && self.groups[index].active == 0 && gliding.1 != 0.0 {
                let left = gliding.1 / gliding.2 / self.glide_blocks().max(1.0);
                self.glide = Glide {on: true, key: gliding.0 + gliding.1, left, step: gliding.2};
            }
        }
        self.sounds = voices > 0;
        self.changed = false;
        if self.shown {
            let loudest = |signal: &[F4; BLOCK]| signal.iter().fold(0.0f32, |most, value| most.max(value.sum().abs()));
            let [mut main_left, mut main_right] = [loudest(&bus.left), loudest(&bus.right)];
            let gain = self.patch.value(MAIN, main::OUTPUT_GAIN);
            (main_left, main_right) = (main_left * gain, main_right * gain);
            let now = peaks.ops.into_iter().chain([main_left, main_right]);
            for (peak, now) in self.peaks.iter_mut().zip(now) {*peak = now.max(*peak * FALL)}
            self.peaks[SHOWN - 1] = voices as f32;
        }
        self.output.push(&bus.left, &bus.right, was, &self.patch);
    }

    pub fn peaks(&self) -> &[f32; SHOWN] {&self.peaks}
}
