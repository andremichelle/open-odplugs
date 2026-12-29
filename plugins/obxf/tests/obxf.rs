//! What is easy to break: who gets a voice, that four voices at once are as one alone, that the curves are exact, that nothing runs away.
use opendaw_obxf::decimator::Decimator;
use opendaw_obxf::engine::Engine;
use opendaw_obxf::envelope::{Envelope, Stage, Times};
use opendaw_obxf::functions::{atan, exp2, ln, sin_pi, tan_pi};
use opendaw_obxf::group::CHUNK;
use opendaw_obxf::params::*;
use opendaw_obxf::simd::F4;
use opendaw_obxf::voices::{Allocator, Mode, Player, Priority, VOICES};

fn zeroed<T>() -> Box<T> {
    // SAFETY: only used for what the engine zeroes too
    unsafe { Box::new_zeroed().assume_init() }
}

struct Silent;

impl Player for Silent {
    fn start(&mut self, _voice: usize, _pitch: f32, _velocity: Option<f32>, _attacks: [bool; 2], _sounds: bool) {}
    fn stop(&mut self, _voice: usize) {}
    fn silence(&mut self, _voice: usize) {}
}

fn allocator(voices: usize, per_key: usize, priority: Priority) -> Box<Allocator> {
    let mut allocator: Box<Allocator> = zeroed();
    allocator.set_mode(Mode {voices, per_key, priority, same_voice: false, retrigger: [false; 2]}, &mut Silent);
    allocator
}

fn keys(allocator: &Allocator) -> Vec<u8> {
    let mut keys: Vec<u8> = allocator.voices.iter().filter(|voice| voice.held).map(|voice| voice.key).collect();
    keys.sort();
    keys
}

fn press(allocator: &mut Allocator, key: usize) {allocator.note_on(key as u32, key, 0.0, 0.8, &mut Silent)}

#[test]
fn a_key_without_a_voice_comes_back() {
    let mut last = allocator(2, 1, Priority::Last);
    for key in [60, 62, 64] {press(&mut last, key)}
    assert_eq!(keys(&last), [62, 64]);
    last.note_off(64, &mut Silent);
    assert_eq!(keys(&last), [60, 62]);
    for key in [60, 62] {last.note_off(key, &mut Silent)}
    assert!(keys(&last).is_empty());
}

#[test]
fn the_lowest_and_the_highest_keys_come_first() {
    let mut low = allocator(2, 1, Priority::Low);
    for key in [60, 62, 64, 50] {press(&mut low, key)}
    assert_eq!(keys(&low), [50, 60]);
    let mut high = allocator(2, 1, Priority::High);
    for key in [60, 62, 50, 64] {press(&mut high, key)}
    assert_eq!(keys(&high), [62, 64]);
}

#[test]
fn unison_shares_the_voices() {
    let mut unison = allocator(8, 4, Priority::Last);
    for key in [60, 62, 64] {press(&mut unison, key)}
    assert_eq!(keys(&unison), [62, 62, 62, 62, 64, 64, 64, 64]);
    unison.note_off(64, &mut Silent);
    assert_eq!(keys(&unison), [60, 60, 60, 60, 62, 62, 62, 62]);
}

#[test]
fn two_notes_of_one_key_need_both_to_end() {
    let mut notes = allocator(8, 1, Priority::Last);
    notes.note_on(1, 60, 0.0, 0.8, &mut Silent);
    notes.note_on(2, 60, 0.0, 0.8, &mut Silent);
    notes.note_off(1, &mut Silent);
    assert_eq!(keys(&notes), [60]);
    notes.note_off(2, &mut Silent);
    assert!(keys(&notes).is_empty());
}

#[test]
fn every_voice_comes_free_again() {
    for priority in [Priority::Last, Priority::Low, Priority::High] {
        let mut notes = allocator(VOICES, 5, priority);
        for round in 0..50 {
            for key in 0..40 {press(&mut notes, (key * 7 + round) % 128)}
            for key in 0..40 {notes.note_off(((key * 7 + round) % 128) as u32, &mut Silent)}
            assert!(keys(&notes).is_empty(), "{priority:?} round {round}");
        }
    }
}

#[test]
fn the_curves_are_exact() {
    for index in 0..4000 {
        let part = index as f32 / 4000.0;
        let near = |name: &str, value: F4, exact: f64, error: f64| {
            let off = (value.lane(2) as f64 - exact).abs();
            assert!(off <= error * exact.abs().max(1e-3), "{name} at {part}: {} instead of {exact}", value.lane(2));
        };
        let x = part * 30.0 - 20.0;
        near("exp2", exp2(F4::splat(x)), (x as f64).exp2(), 6e-7);
        let x = 1e-5 + part;
        near("ln", ln(F4::splat(x)), (x as f64).ln(), 1e-6);
        let x = part * 0.4975;
        near("tan", tan_pi(F4::splat(x)), (x as f64 * std::f64::consts::PI).tan(), 2e-5);
        let x = part * 20.0 - 10.0;
        near("atan", atan(F4::splat(x)), (x as f64).atan(), 1e-6);
        let x = part * 2.0 - 1.0;
        let off = (sin_pi(F4::splat(x)).lane(1) as f64 - (x as f64 * std::f64::consts::PI).sin()).abs();
        assert!(off < 1e-6);
    }
}

#[test]
fn an_envelope_goes_through_its_stages() {
    let mut envelope: Box<Envelope> = zeroed();
    envelope.init();
    envelope.set(Times {attack: 10.0, decay: 20.0, sustain: 0.5, release: 30.0, curve: 0.0}, [1.0; 4], 48000.0);
    envelope.attack(1);
    let mut top = 0.0f32;
    for _ in 0..48000 {top = top.max(envelope.next().lane(1))}
    assert!(top > 0.89 && top < 1.0);
    assert_eq!(envelope.stage(1), Stage::Sustain);
    assert!((envelope.next().lane(1) - 0.5).abs() < 1e-3);
    envelope.release(1);
    for _ in 0..48000 {envelope.next();}
    assert!(envelope.is_silent());
}

#[test]
fn half_the_rate_keeps_what_is_low() {
    let mut decimator: Box<Decimator> = zeroed();
    let mut peak = [0.0f32; 2];
    for (index, hertz) in [1000.0, 40000.0].into_iter().enumerate() {
        for block in 0..40 {
            let mut values: [f32; CHUNK] = std::array::from_fn(|frame| ((block * CHUNK + frame) as f32 * hertz / 96000.0 * std::f32::consts::TAU).sin());
            decimator.process(&mut values, CHUNK / 2);
            if block > 4 {peak[index] = values[..CHUNK / 2].iter().fold(peak[index], |peak, value| peak.max(value.abs()))}
        }
    }
    assert!((peak[0] - 1.0).abs() < 0.01 && peak[1] < 0.01, "{peak:?}");
}

fn engine(change: impl Fn(&mut Engine)) -> Box<Engine> {
    let mut engine: Box<Engine> = zeroed();
    engine.init(48000.0);
    for (index, value) in [
        (VOLUME, 1.0), (POLYPHONY, 8.0), (UNISON_VOICES, 8.0), (OSC1_SAW, 1.0), (OSC2_SAW, 1.0), (OSC_PW, 0.5), (OSC_BRIGHTNESS, 1.0), (OSC1_VOLUME, 1.0),
        (OSC2_KEYTRACK, 1.0), (OSC2_DETUNE, 0.1), (VIBRATO_RATE, 5.0), (CUTOFF, 33488.0), (LFO1_RATE, 4.0), (LFO2_RATE, 4.0), (LFO1_PW, 0.5), (LFO2_PW, 0.5),
        (FILTER_ATTACK, 1.0), (FILTER_DECAY, 1.0), (FILTER_SUSTAIN, 1.0), (FILTER_RELEASE, 1.0), (AMP_ATTACK, 4.0), (AMP_DECAY, 4.0), (AMP_SUSTAIN, 1.0), (AMP_RELEASE, 8.0)
    ] {engine.set(index, value)}
    change(&mut engine);
    engine
}

fn peak(engine: &mut Engine, blocks: usize) -> f32 {
    let mut peak = 0.0f32;
    for _ in 0..blocks {
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        engine.render(&mut left, &mut right);
        for value in left.iter().chain(&right) {
            assert!(value.is_finite());
            peak = peak.max(value.abs());
        }
    }
    peak
}

#[test]
fn a_note_sounds_and_ends() {
    for hq in [0.0, 1.0] {
        let mut engine = engine(|engine| engine.set(HQ_MODE, hq));
        engine.note_on(1, 60, 0.0, 0.8);
        assert!(peak(&mut engine, 100) > 0.02);
        engine.note_off(1);
        peak(&mut engine, 200);
        assert!(engine.is_silent());
        assert_eq!(peak(&mut engine, 10), 0.0);
    }
}

#[test]
fn parts_of_a_block_are_as_the_whole() {
    let render = |parts: &[usize]| {
        let mut engine = engine(|engine| {
            engine.set(OSC1_PULSE, 1.0);
            engine.set(OSC_SYNC, 1.0);
            engine.set(OSC2_VOLUME, 1.0);
        });
        engine.note_on(1, 50, 0.0, 0.8);
        let (mut left, mut right) = (vec![0.0; 6400], vec![0.0; 6400]);
        let (mut from, mut part) = (0, parts.iter().cycle());
        while from < 6400 {
            let to = (from + part.next().unwrap()).min(6400);
            engine.render(&mut left[from..to], &mut right[from..to]);
            from = to;
        }
        left
    };
    let whole = render(&[128]);
    let parts = render(&[3, 17, 40, 1, 64, 5]);
    // the noise is drawn in another order, the wave is the same
    let level = |values: &[f32]| (values.iter().map(|value| value * value).sum::<f32>() / values.len() as f32).sqrt();
    let off: Vec<f32> = whole.iter().zip(&parts).map(|(a, b)| a - b).collect();
    assert!(level(&off) < level(&whole) * 0.2, "{} of {}", level(&off), level(&whole));
}

#[test]
fn nothing_runs_away() {
    let mut seed = 7u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        (seed >> 8) as f32 / 16777216.0
    };
    for round in 0..120 {
        let values: Vec<f32> = MAPPINGS.iter().map(|mapping| {
            // the ends more often than what is between
            let at = ((random() * 1.6) - 0.3).clamp(0.0, 1.0);
            match *mapping {
                Mapping::Linear(min, max) => min + (max - min) * at,
                Mapping::Exponential(min, max) => min * (max / min).powf(at),
                Mapping::Level(_, _, max) => at * 10f32.powf(max / 20.0),
                Mapping::Whole(min, max) => (min as f32 + (max - min) as f32 * at).round(),
                Mapping::Switch => at.round()
            }
        }).collect();
        let mut engine = engine(|engine| for (index, &value) in values.iter().enumerate() {engine.set(index, value)});
        for id in 0..6 {engine.note_on(id, 24 + (id as usize * 17 + round) % 90, 0.0, 1.0)}
        let peak = peak(&mut engine, 60);
        assert!(peak < 60.0, "round {round}: {peak} {values:?}");
        for id in 0..6 {engine.note_off(id)}
    }
}

#[test]
fn an_lfo_stands_still_at_its_lowest_rate() {
    let crossings = |change: &dyn Fn(&mut Engine)| {
        let mut engine = engine(|engine| {
            engine.set(LFO1_WAVE2, -1.0);
            engine.set(LFO1_OSC1_PITCH, 1.0);
            change(engine);
        });
        engine.note_on(1, 60, 0.0, 0.8);
        let (mut left, mut right) = (vec![0.0; 48000], vec![0.0; 48000]);
        for (left, right) in left.chunks_mut(128).zip(right.chunks_mut(128)) {engine.render(left, right)}
        left[4800..].windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
    };
    let plain = crossings(&|_| {});
    let stands = crossings(&|engine| {engine.set(LFO1_AMOUNT1, 0.7); engine.set(LFO1_RATE, 0.01)});
    let goes_on = crossings(&|engine| {engine.set(LFO1_AMOUNT1, 0.7); engine.set(LFO1_RATE, 0.02)});
    assert!(stands > plain && goes_on < plain, "{stands} {plain} {goes_on}");
}
