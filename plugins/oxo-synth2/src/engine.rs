//! Notes to voices, the arpeggiator, the LFOs and the way from the voices through the effects.
use crate::effects::{Chorus, Delay, Effect, Equalizer};
use crate::filter::FilterTables;
use crate::lfo::{self, AmplitudeShaper, Lfo};
use crate::params::*;
use crate::tables::{AMP_GAIN, UNISON_DETUNE_CENTS, VOLUME_GAIN};
use crate::voice::{destination, Ramp, Shared, Start, Voice, CHUNK, TO_PAN};
use crate::wave::Waves;

pub const VOICES: usize = 32;
/// The block of the host.
pub const QUANTUM: usize = 128;
const KEYS: usize = 128;
const HELD: usize = 32;
/// Notes that start within as many samples belong to one chord.
const CHORD: u64 = 16;
const CUTOFF_SECONDS: f64 = 0.05;
const GAIN_SECONDS: f64 = 0.02;
/// So many values at once are a preset, not a knob: the sound fades out, changes and comes back.
const PRESET: usize = 24;
const FADE_OUT_SECONDS: f64 = 0.025;
const FADE_IN_SECONDS: f64 = 0.25;
const HOLD_SECONDS: f64 = 0.01;

const POLY: i32 = 0;
const MONO: i32 = 1;

/// How far the wheel moves its destination, by the knob of its amount.
fn wheel_offset(wheel: i32, amount: i32) -> i32 {
    let amount = if amount >= 64 {amount - 64} else {(amount - 63).min(0)};
    libm::round(wheel as f64 * amount as f64 * 128.0 / (63.0 * 127.0)) as i32
}

/// Goes to a new value in a fixed time.
struct Glide {
    value: f64,
    target: f64,
    rate: f64
}

impl Glide {
    fn ramp(&mut self, target: f64, count: usize, samples: f64, sounding: bool) -> Ramp {
        if target != self.target {
            self.target = target;
            self.rate = (target - self.value).abs() / samples;
        }
        if !sounding {self.value = target}
        let (start, left) = (self.value, target - self.value);
        let count = count as f64;
        if left.abs() <= self.rate * count {
            self.value = target;
            return Ramp {start, step: left / count};
        }
        let step = libm::copysign(self.rate, left);
        self.value += step * count;
        Ramp {start, step}
    }
    fn snap(&mut self, value: f64) {
        self.value = value;
        self.target = value;
    }
}

#[derive(Clone, Copy)]
struct Key {
    id: u32,
    down: bool,
    velocity: i32,
    pitch: f64
}

/// A new preset: the old one fades out, silence, the new one fades in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {None, Out, Hold, In}

pub struct Engine {
    sample_rate: f64,
    waves: Waves,
    filter: FilterTables,
    voices: [Voice; VOICES],
    /// Where the search for a free voice starts: behind the last one.
    next_voice: usize,
    /// What the knobs say, what is played and what is played with the wheel in it.
    wanted: Values,
    base: Values,
    values: Values,
    fresh: bool,
    changed: bool,
    wheel: i32,
    bend: f64,
    tempo: f64,
    reference: f64,
    keys: [Key; KEYS],
    /// The keys that are down, the last one last.
    held: [i32; HELD],
    held_count: usize,
    chord: [i32; HELD],
    chord_count: usize,
    arp_keys: [i32; HELD],
    arp_count: usize,
    arp_step: i32,
    arp_direction: i32,
    arp_velocity: i32,
    arp_playing: Option<i32>,
    arp_countdown: i32,
    arp_gate: i32,
    arp_rest: f64,
    random: u32,
    now: u64,
    /// The place in the block of the host.
    at: usize,
    lfos: [Lfo; 2],
    shapers: [AmplitudeShaper; 2],
    lfo_values: [[f64; CHUNK]; 2],
    lfo_steps: [[i32; CHUNK]; 2],
    pan: [[f32; QUANTUM]; 2],
    cutoff: Glide,
    gain: Glide,
    heard: bool,
    volume: f64,
    volume_target: f64,
    change: Change,
    fade: f64,
    change_held: usize,
    effect: Effect,
    equalizer: Equalizer,
    delay: Delay,
    chorus: Chorus,
    echoes: [[f32; QUANTUM]; 2]
}

impl Engine {
    /// What `init` wants behind the engine, in bytes.
    pub fn memory(sample_rate: f64) -> usize {
        Waves::memory(sample_rate) + (Delay::floats(sample_rate) + Chorus::floats(sample_rate)) * size_of::<f32>()
    }

    /// # Safety
    /// `memory` points to `Engine::memory(sample_rate)` zeros, aligned to 8, that stay where they are.
    pub unsafe fn init(&mut self, sample_rate: f64, memory: *mut u8) {
        self.sample_rate = sample_rate;
        self.waves.init(sample_rate, memory);
        let lines = memory.add(Waves::memory(sample_rate)) as *mut f32;
        self.delay.init(sample_rate, lines);
        self.chorus.init(sample_rate, lines.add(Delay::floats(sample_rate)));
        self.effect.init(sample_rate);
        self.equalizer.init(sample_rate);
        self.filter.init(sample_rate);
        for (slot, voice) in self.voices.iter_mut().enumerate() {*voice = Voice::new(slot)}
        self.next_voice = 0;
        self.wanted = INIT;
        self.base = INIT;
        self.values = INIT;
        self.fresh = true;
        self.changed = true;
        self.wheel = 0;
        self.bend = 0.0;
        self.tempo = 120.0;
        self.reference = 0.0;
        self.keys = [Key {id: 0, down: false, velocity: 0, pitch: 0.0}; KEYS];
        self.random = 0x9E3779B9;
        self.arp_rest = 0.0;
        self.now = 0;
        self.at = 0;
        for lfo in &mut self.lfos {lfo.init()}
        for shaper in &mut self.shapers {shaper.init()}
        self.cutoff.snap(0.0);
        self.gain.snap(0.0);
        self.volume_target = 1.0;
        self.volume = 1.0;
        self.change = Change::None;
        self.fade = 1.0;
        self.change_held = 0;
        self.silence();
    }

    pub fn set(&mut self, id: usize, value: i32) {
        self.wanted[id] = clamp(id, value);
        self.changed = true;
    }
    pub fn set_volume(&mut self, knob: i32) {self.volume_target = VOLUME_GAIN[knob.clamp(0, 127) as usize] as f64}
    pub fn set_wheel(&mut self, wheel: i32) {
        self.wheel = wheel.clamp(0, 127);
        self.route_wheel();
    }
    /// -1 to 1
    pub fn set_bend(&mut self, bend: f64) {self.bend = bend.clamp(-1.0, 1.0)}
    pub fn set_tempo(&mut self, bpm: f64) {if bpm > 0.0 {self.tempo = bpm}}
    /// In semitones, how far the tuning is from 440 Hz.
    pub fn set_reference(&mut self, semitones: f64) {self.reference = semitones}

    /// Everything ends at once.
    pub fn silence(&mut self) {
        for voice in &mut self.voices {voice.kill()}
        for key in &mut self.keys {key.down = false}
        self.held_count = 0;
        self.chord_count = 0;
        self.arp_count = 0;
        self.arp_playing = None;
        self.arp_step = -1;
        self.arp_direction = 1;
        self.arp_velocity = 100;
        self.arp_countdown = 0;
        self.arp_gate = 0;
        self.heard = false;
        self.delay.reset();
        self.chorus.reset();
        self.equalizer.reset();
        self.effect.reset();
        self.change = Change::None;
        self.fade = 1.0;
    }

    /// Every voice fades within a few milliseconds.
    pub fn choke(&mut self) {
        self.chord_count = 0;
        for voice in &mut self.voices {if voice.active() {voice.choke(self.sample_rate)}}
        for key in &mut self.keys {key.down = false}
        self.held_count = 0;
        self.arp_count = 0;
        self.arp_playing = None;
    }

    fn route_wheel(&mut self) {
        self.values = self.base;
        for (target, amount) in [(CTRL_ASSIGN1, WHEEL_SPEED_SENS), (CTRL_ASSIGN2, WHEEL_AMOUNT_SENS)] {
            let target = self.base[target];
            if target < 0 || target as usize >= COUNT || RANGES[target as usize] != (0, 127) {continue}
            let target = target as usize;
            self.values[target] = clamp(target, self.values[target] + wheel_offset(self.wheel, self.base[amount]));
        }
    }

    /// Takes over what the knobs say. A preset waits for silence.
    fn settle(&mut self) {
        if !self.changed || self.change == Change::Out {return}
        self.changed = false;
        let differs = self.wanted.iter().zip(&self.base).filter(|(wanted, base)| wanted != base).count();
        if !self.fresh && self.heard && self.change != Change::Hold && differs >= PRESET {
            self.change = Change::Out;
            self.changed = true;
            self.delay.clear();
            return;
        }
        self.play_chord();
        let arpeggiated = self.values[ARP_ON] != 0;
        self.base = self.wanted;
        self.route_wheel();
        if self.fresh {
            self.fresh = false;
            self.cutoff.snap(self.values[FILTER_FREQ] as f64);
        }
        if arpeggiated != (self.values[ARP_ON] != 0) {self.arp_switched()}
    }

    pub fn note_on(&mut self, id: u32, pitch: usize, cent: f64, velocity: f64) {
        self.settle();
        let key = pitch.min(KEYS - 1);
        let velocity = (libm::round(velocity * 127.0) as i32).clamp(1, 127);
        self.keys[key] = Key {id, down: true, velocity, pitch: key as f64 + cent / 100.0 + self.reference};
        let key = key as i32;
        if self.values[ARP_ON] != 0 {return self.arp_note_on(key, velocity)}
        if self.values[PLAY_MODE] != POLY || self.chord_count == HELD {self.play_chord()}
        if self.values[PLAY_MODE] != POLY {return self.start(key, self.keys[key as usize].pitch, velocity, true)}
        self.chord[self.chord_count] = key;
        self.chord_count += 1;
    }

    pub fn note_off(&mut self, id: u32) {
        self.settle();
        self.play_chord();
        // a key that was pressed again belongs to the later note
        let Some(key) = self.keys.iter().position(|key| key.down && key.id == id) else {return};
        self.keys[key].down = false;
        let key = key as i32;
        let arpeggiated = self.arp_keys[..self.arp_count].contains(&key);
        if arpeggiated {self.arp_note_off(key)}
        if self.values[ARP_ON] != 0 && (arpeggiated || self.arp_playing == Some(key)) {return}
        self.stop(key);
    }

    /// The notes of a chord take their voices from the last to the first.
    fn play_chord(&mut self) {
        while self.chord_count > 0 {
            self.chord_count -= 1;
            let key = self.chord[self.chord_count];
            let Key {pitch, velocity, ..} = self.keys[key as usize];
            self.start(key, pitch, velocity, true);
        }
    }

    fn restart_lfos(&mut self) {
        for (index, sync) in [LFO1_KEY_SYNC, LFO2_KEY_SYNC].into_iter().enumerate() {
            if self.values[sync] == 0 {continue}
            self.lfos[index].restart();
            self.shapers[index].snap();
        }
    }

    fn remove_held(&mut self, key: i32) {self.held_count = remove(&mut self.held, self.held_count, key)}

    fn start(&mut self, key: i32, pitch: f64, velocity: i32, key_sync: bool) {
        let gated = self.voices.iter().any(Voice::sounding);
        if key_sync && !gated {self.restart_lfos()}
        let mode = self.values[PLAY_MODE];
        let gliding = self.values[PORTA_TIME] > 0;
        let automatic = self.values[PORTA_AUTO] != 0;
        self.remove_held(key);
        self.held_count = (self.held_count + 1).min(HELD);
        self.held[self.held_count - 1] = key;
        if mode == POLY {
            for voice in &mut self.voices {if voice.sounding() && voice.key == key {voice.release()}}
        } else if gated {
            for voice in &mut self.voices {if voice.active() {voice.change_note(key, pitch, Some(velocity), mode == MONO, gliding)}}
            if mode == MONO {self.restart_phases()}
            return;
        }
        let start = Start {
            key, pitch, velocity, glide: gliding && !automatic, age: self.now, detune: 0.0, pan: 0.0, index: 0, shift: 0.0
        };
        if self.values[UNISON_ON] == 0 {
            let voice = if mode == POLY {self.allocate(true)} else {Some(0)};
            if let Some(voice) = voice {
                self.next_voice = voice + 1;
                self.voices[voice].start(&start, &self.values, self.sample_rate);
            }
            return;
        }
        let count = self.values[UNISON_VOICES] as usize;
        let cents = UNISON_DETUNE_CENTS[self.values[UNISON_DETUNE] as usize] as f64;
        let spread = (self.values[UNISON_PAN] - 64) as f64 / 64.0;
        let shift = self.values[UNISON_PHASE] as f64 / 127.0;
        for index in 0..count.min(self.values[POLYPHONY] as usize) {
            let voice = if mode == POLY {self.allocate(false).unwrap_or(0)} else {index};
            self.next_voice = voice + 1;
            // the place in the stack belongs to the voice
            let place = voice % count;
            let side = 2.0 * place as f64 / (count - 1) as f64 - 1.0;
            let pitch = if place % 2 == 1 {(self.values[UNISON_PITCH] - 24) as f64} else {0.0};
            self.voices[voice].start(&Start {detune: side * cents / 100.0 + pitch, pan: side * spread, index, shift, ..start},
                &self.values, self.sample_rate);
        }
    }

    fn restart_phases(&mut self) {
        for voice in &mut self.voices {if voice.sounding() {voice.start_phases(&self.values, true)}}
    }

    fn stop(&mut self, key: i32) {
        self.remove_held(key);
        let mode = self.values[PLAY_MODE];
        if mode == POLY {
            for voice in &mut self.voices {if voice.sounding() && voice.key == key {voice.release()}}
            return;
        }
        if self.held_count == 0 {
            for voice in &mut self.voices {if voice.sounding() {voice.release()}}
            return;
        }
        // back to the key that is still down
        let back = self.held[self.held_count - 1];
        let pitch = self.keys.get(back as usize).map_or(back as f64 + self.reference, |key| key.pitch);
        let mut changed = false;
        for voice in &mut self.voices {
            if !voice.active() || voice.key != key {continue}
            voice.change_note(back, pitch, None, mode == MONO, self.values[PORTA_TIME] > 0);
            changed = true;
        }
        if changed && mode == MONO {self.restart_phases()}
    }

    /// The next free voice after the last one, or the oldest that is released, or the oldest. The notes of a chord do not take
    /// voices from each other.
    fn allocate(&self, spare_chord: bool) -> Option<usize> {
        let limit = (self.values[POLYPHONY] as usize).clamp(1, VOICES);
        let (mut held, mut released): (Option<usize>, Option<usize>) = (None, None);
        for step in 0..limit {
            let index = (self.next_voice + step) % limit;
            let voice = &self.voices[index];
            if !voice.active() {return Some(index)}
            if spare_chord && voice.age / CHORD == self.now / CHORD {continue}
            let oldest = if voice.gate {&mut held} else {&mut released};
            if oldest.is_none_or(|other| voice.age < self.voices[other].age) {*oldest = Some(index)}
        }
        released.or(held)
    }

    fn arp_switched(&mut self) {
        if self.values[ARP_ON] != 0 {
            for voice in &mut self.voices {if voice.sounding() {voice.release()}}
            self.held_count = 0;
            for key in 0..KEYS {
                if self.keys[key].down {self.arp_note_on(key as i32, self.keys[key].velocity)}
            }
            return;
        }
        if let Some(key) = self.arp_playing.take() {self.stop(key)}
        let (keys, count) = (self.arp_keys, self.arp_count);
        self.arp_count = 0;
        for &key in &keys[..count] {
            let Key {pitch, velocity, ..} = self.keys[key as usize];
            self.start(key, pitch, velocity, true);
        }
    }

    fn arp_note_on(&mut self, key: i32, velocity: i32) {
        if self.arp_count == 0 {
            self.arp_step = -1;
            self.arp_countdown = 0;
            self.arp_direction = 1;
            self.restart_lfos();
        }
        if self.arp_keys[..self.arp_count].contains(&key) || self.arp_count == HELD {return}
        self.arp_keys[self.arp_count] = key;
        self.arp_count += 1;
        self.arp_keys[..self.arp_count].sort_unstable();
        self.arp_velocity = velocity;
    }

    fn arp_note_off(&mut self, key: i32) {
        self.arp_count = remove(&mut self.arp_keys, self.arp_count, key);
        if self.arp_count > 0 {return}
        if let Some(key) = self.arp_playing.take() {self.stop(key)}
    }

    /// The key that is down and how many octaves above it.
    fn arp_next(&mut self) -> (i32, i32) {
        let count = self.arp_count as i32;
        let total = count * (self.values[ARP_OCT_RANGE] + 1);
        self.arp_step = match self.values[ARP_TYPE] {
            4 => {
                self.random ^= self.random << 13;
                self.random ^= self.random >> 17;
                self.random ^= self.random << 5;
                (self.random % total as u32) as i32
            }
            3 => if self.arp_step <= 0 {total - 1} else {self.arp_step - 1},
            2 => (self.arp_step + 1) % total,
            _ if total == 1 => 0,
            _ => {
                let next = self.arp_step + self.arp_direction;
                if next >= total || next < 0 {self.arp_direction = -self.arp_direction}
                (self.arp_step + self.arp_direction).clamp(0, total - 1)
            }
        };
        (self.arp_keys[(self.arp_step % count) as usize], self.arp_step / count)
    }

    /// Returns the samples until something happens.
    fn arp_advance(&mut self, elapsed: usize) -> usize {
        if self.values[ARP_ON] == 0 || (self.arp_count == 0 && self.arp_playing.is_none()) {return usize::MAX}
        self.arp_countdown -= elapsed as i32;
        self.arp_gate -= elapsed as i32;
        let gate = self.values[ARP_GATE];
        if self.arp_gate <= 0 && gate < 127 {
            if let Some(key) = self.arp_playing.take() {self.stop(key)}
        }
        if self.arp_countdown <= 0 && self.arp_count > 0 {
            self.arp_rest += ARP_BEATS[self.values[ARP_BEAT] as usize] * 60.0 / self.tempo * self.sample_rate;
            let step = (self.arp_rest as i32).max(1);
            self.arp_rest -= step as f64;
            if let Some(key) = self.arp_playing.take() {self.stop(key)}
            let (key, octave) = self.arp_next();
            if gate > 0 {
                let playing = key + 12 * octave;
                self.arp_playing = Some(playing);
                self.start(playing, self.keys[key as usize].pitch + 12.0 * octave as f64, self.arp_velocity, false);
            }
            self.arp_countdown += step;
            self.arp_gate = ((step as f64 * gate as f64 / 127.0) as i32).max(1);
        }
        let mut next = self.arp_countdown;
        if self.arp_playing.is_some() && self.arp_gate > 0 {next = next.min(self.arp_gate)}
        next.max(1) as usize
    }

    /// Overwrites the output, which lies within a block of the host.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len();
        debug_assert!(self.at + frames <= QUANTUM && right.len() == frames);
        self.settle();
        self.play_chord();
        left.fill(0.0);
        right.fill(0.0);
        let mut until = self.arp_advance(0);
        let mut pans = false;
        let mut from = 0;
        while from < frames {
            let to = from + CHUNK.min(frames - from).min(until);
            let part = from..to;
            self.render_voices(&mut left[part.clone()], &mut right[part], self.at + from);
            pans = self.pan_by_lfos(from, to);
            until = self.arp_advance(to - from);
            from = to;
        }
        self.render_effects(left, right, pans);
        self.heard = self.voices.iter().any(Voice::active);
        self.now += frames as u64;
        self.at += frames;
    }

    /// The block of the host is done.
    pub fn end_block(&mut self) {
        self.at = 0;
        self.waves.build_ahead();
    }

    fn render_voices(&mut self, left: &mut [f32], right: &mut [f32], at: usize) {
        let Self {values, sample_rate, tempo, ..} = self;
        let (values, sample_rate, count) = (&*values, *sample_rate, left.len());
        for (index, [on, wave, to, speed, depth, sync]) in [
            [LFO1_ON, LFO1_TYPE, LFO1_DEST, LFO1_SPEED, LFO1_DEPTH, LFO1_TEMPO_SYNC],
            [LFO2_ON, LFO2_TYPE, LFO2_DEST, LFO2_SPEED, LFO2_DEPTH, LFO2_TEMPO_SYNC]
        ].into_iter().enumerate() {
            let hertz = if values[sync] != 0 {*tempo / 60.0 / lfo::beats(values[speed])} else {lfo::hertz(values[speed])};
            let output = &mut self.lfo_values[index][..count];
            self.lfos[index].render(output, &mut self.lfo_steps[index][..count], values[wave], hertz / sample_rate,
                lfo::pitch_steps(values[depth]), values[to] == 4);
            if values[on] != 0 && values[to] == 4 && values[depth] > 0 {
                self.shapers[index].process(output, values[wave], hertz, at, QUANTUM);
            } else {
                self.shapers[index].snap();
            }
        }
        let sounding = self.voices.iter().any(Voice::active);
        let cutoff = self.cutoff.ramp(values[FILTER_FREQ] as f64, count, CUTOFF_SECONDS * sample_rate, sounding);
        let gain = self.gain.ramp(AMP_GAIN[values[AMP_GAIN_KNOB] as usize] as f64, count, GAIN_SECONDS * sample_rate, self.heard);
        if sounding {
            let still = gain.step == 0.0;
            let shared = Shared {
                sample_rate, values, filter: &self.filter, bend: self.bend * values[BEND_RANGE] as f64, cutoff,
                gain: if still {gain.start} else {1.0},
                lfo: [(values[LFO1_ON] != 0).then_some(&self.lfo_values[0]), (values[LFO2_ON] != 0).then_some(&self.lfo_values[1])],
                steps: [&self.lfo_steps[0], &self.lfo_steps[1]], at, end: QUANTUM
            };
            for voice in &mut self.voices {voice.render(left, right, &mut self.waves, &shared)}
            if !still {
                for (index, (left, right)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                    let gain = gain.start + gain.step * index as f64;
                    *left = (*left as f64 * gain) as f32;
                    *right = (*right as f64 * gain) as f32;
                }
            }
        }
        if self.change != Change::None {self.fade_change(left, right)}
    }

    fn fade_change(&mut self, left: &mut [f32], right: &mut [f32]) {
        let step = match self.change {
            Change::Out => -1.0 / (FADE_OUT_SECONDS * self.sample_rate),
            Change::In => 1.0 / (FADE_IN_SECONDS * self.sample_rate),
            _ => 0.0
        };
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            self.fade = (self.fade + step).clamp(0.0, 1.0);
            let gain = (self.fade * self.fade * (3.0 - 2.0 * self.fade)) as f32;
            *left *= gain;
            *right *= gain;
        }
        match self.change {
            Change::Out if self.fade <= 0.0 => {
                self.change = Change::Hold;
                self.change_held = 0;
                self.settle();
            }
            Change::Hold => {
                self.change_held += left.len();
                if (self.change_held as f64) < HOLD_SECONDS * self.sample_rate {return}
                for voice in &mut self.voices {voice.clear_filter()}
                self.cutoff.snap(self.values[FILTER_FREQ] as f64);
                self.gain.snap(AMP_GAIN[self.values[AMP_GAIN_KNOB] as usize] as f64);
                self.change = Change::In;
            }
            Change::In if self.fade >= 1.0 => self.change = Change::None,
            _ => {}
        }
    }

    /// The gains of the LFOs on the panorama. Returns whether there are any.
    fn pan_by_lfos(&mut self, from: usize, to: usize) -> bool {
        let scale = [(0, LFO1_DEPTH), (1, LFO2_DEPTH)].map(|(lfo, depth)|
            if destination(&self.values, lfo) == TO_PAN {self.values[depth] as f64 / 127.0} else {0.0});
        if scale == [0.0; 2] {return false}
        for index in 0..to - from {
            let side = scale[0] * self.lfo_values[0][index] + scale[1] * self.lfo_values[1][index];
            let rest = 1.0 - side.abs();
            let position = libm::copysign(1.0 - rest * rest * rest, side);
            let (near, far) = (1.0 + 0.5 * position.abs(), 1.0 - position.abs());
            let left = position >= 0.0;
            self.pan[0][from + index] = if left {near} else {far} as f32;
            self.pan[1][from + index] = if left {far} else {near} as f32;
        }
        true
    }

    fn render_effects(&mut self, left: &mut [f32], right: &mut [f32], pans: bool) {
        let frames = left.len();
        let values = &self.values;
        if values[EFFECT_ON] != 0 {self.effect.process(left, right, values)}
        let side = (values[PAN] - 64) as f64 / if values[PAN] < 64 {64.0} else {63.0};
        if pans || side != 0.0 {
            for (channel, data) in [&mut *left, &mut *right].into_iter().enumerate() {
                let gain = if channel == 0 {(1.0 - side).min(1.0)} else {(1.0 + side).min(1.0)};
                for (value, pan) in data.iter_mut().zip(&self.pan[channel]) {
                    *value = (*value as f64 * if pans {gain * *pan as f64} else {gain}) as f32;
                }
            }
        }
        self.equalizer.process(left, right, values);
        let chorus = values[CHORUS_ON] != 0;
        if values[DELAY_ON] != 0 {
            let [echo_left, echo_right] = &mut self.echoes;
            let (echo_left, echo_right) = (&mut echo_left[..frames], &mut echo_right[..frames]);
            self.delay.process(left, right, [&mut *echo_left, &mut *echo_right], values, self.tempo);
            if chorus {
                // the echoes are heard through the chorus alone
                self.chorus.process(left, right, Some([echo_left, echo_right]), values);
            } else {
                for (value, echo) in left.iter_mut().zip(echo_left) {*value += *echo}
                for (value, echo) in right.iter_mut().zip(echo_right) {*value += *echo}
            }
        } else {
            self.delay.clear_now();
            if chorus {self.chorus.process(left, right, None, values)}
        }
        if !chorus {self.chorus.advance(frames, values)}
        if self.volume != 1.0 || self.volume_target != 1.0 {
            let step = (self.volume_target - self.volume) / frames.max(1) as f64;
            for (left, right) in left.iter_mut().zip(right) {
                self.volume += step;
                *left = (*left as f64 * self.volume) as f32;
                *right = (*right as f64 * self.volume) as f32;
            }
            self.volume = self.volume_target;
        }
    }

    pub fn sounding_voices(&self) -> usize {self.voices.iter().filter(|voice| voice.active()).count()}
}

/// Returns how many are left.
fn remove(keys: &mut [i32; HELD], count: usize, key: i32) -> usize {
    let mut left = 0;
    for index in 0..count {
        if keys[index] == key {continue}
        keys[left] = keys[index];
        left += 1;
    }
    left
}
