mod original;

use abi::{Block, BlockFlags, EventRecord, Instrument, ParamValue, EVENT_CHOKE, EVENT_NOTE_OFF, EVENT_NOTE_ON};
use opendaw_ro_mono_101::circuit::{LfoWave, PortamentoMode, PwmSource, Trigger};
use opendaw_ro_mono_101::keys::{Keys, Switches};
use opendaw_ro_mono_101::voice::{Controls, Performance, Voice};
use opendaw_ro_mono_101::{RoMono101, State};

const TUNE: u16 = 10;
const LFO_WAVE: u16 = 12;
const RANGE: u16 = 14;
const SAW: u16 = 18;
const SUB: u16 = 19;
const NOISE: u16 = 21;
const FREQ: u16 = 22;
const RES: u16 = 23;
const VCF_ENV: u16 = 24;
const VCF_MOD: u16 = 25;
const KYBD: u16 = 26;
const VCA: u16 = 27;
const TRIGGER: u16 = 28;
const SUSTAIN: u16 = 31;
const VOLUME: u16 = 33;
const PORTAMENTO: u16 = 34;
const PORTA_MODE: u16 = 35;
const TRANSPOSE: u16 = 36;
const BEND_VCO: u16 = 37;
const BEND: u16 = 40;
const PUSH: u16 = 41;

struct Synth(Box<State>);

impl Synth {
    fn new(rate: f32) -> Self {
        let mut state: Box<State> = unsafe {Box::new(core::mem::zeroed())};
        RoMono101::init(&mut state, rate);
        Self(state)
    }

    // a plain saw, held
    fn plain(rate: f32) -> Self {
        let mut synth = Self::new(rate);
        for (key, value) in [(SUB, 0.0), (SUSTAIN, 10.0), (FREQ, 6.0), (VCF_ENV, 0.0), (RES, 0.0)] {synth.set(key, value)}
        synth
    }

    fn event(&mut self, kind: u32, id: u32, pitch: u32) {
        RoMono101::handle_event(&mut self.0, &EventRecord {position: 0.0, offset: 0, kind, id, pitch, velocity: 0.8, cent: 0.0, duration: 0.0})
    }

    fn on(&mut self, id: u32, pitch: u32) {self.event(EVENT_NOTE_ON, id, pitch)}
    fn off(&mut self, id: u32) {self.event(EVENT_NOTE_OFF, id, 0)}
    fn set(&mut self, key: u16, value: f32) {RoMono101::parameter_changed(&mut self.0, abi::native_parameter_id(&[key]), ParamValue::Float(value))}
    fn choose(&mut self, key: u16, value: i32) {RoMono101::parameter_changed(&mut self.0, abi::native_parameter_id(&[key]), ParamValue::Int(value))}

    fn play(&mut self, frames: usize) -> Vec<f32> {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        let block = Block {index: 0, flags: BlockFlags(0), p0: 0.0, p1: 0.0, anchor: 0.0, anchor_frame: 0, s0: 0, s1: frames as u32, bpm: 120.0};
        RoMono101::process_audio(&mut self.0, [&mut left, &mut right], &block);
        assert_eq!(left, right);
        left
    }
}

fn level(samples: &[f32]) -> f32 {
    assert!(samples.iter().all(|sample| sample.is_finite() && sample.abs() < 8.0));
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

fn decibel(ratio: f32) -> f32 {20.0 * ratio.log10()}

// eight periods with the best autocorrelation, in Hz
fn pitch(samples: &[f32], rate: f32, near: f32) -> f32 {
    let score = |lag: usize| samples.iter().zip(&samples[lag..]).map(|(a, b)| (a * b) as f64).sum::<f64>() / (samples.len() - lag) as f64;
    let (from, to) = ((rate / near * 7.6) as usize, (rate / near * 8.4) as usize);
    let best = (from..to).max_by(|a, b| score(*a).partial_cmp(&score(*b)).unwrap()).unwrap();
    let (a, b, c) = (score(best - 1), score(best), score(best + 1));
    8.0 * rate / (best as f32 + (0.5 * (a - c) / (a - 2.0 * b + c)) as f32)
}

fn cents(hertz: f32, wanted: f32) -> f32 {1200.0 * (hertz / wanted).log2()}

#[test]
fn matches_the_original() {
    const LINE: [i32; 16] = [48, 48, 60, 51, -1, 53, 48, 55, 58, 48, 72, 46, -1, 50, 62, 43];
    const LEGATO: [bool; 16] = [false, false, true, false, false, true, false, false, true, true, false, false, false, false, true, false];
    let default = Controls {bend_vco: 0.2, ..Controls::DEFAULT};
    let rest = Performance {bend: 0.0, push: 0.0};
    let line = || {
        let mut events = Vec::new();
        for (index, note) in LINE.into_iter().enumerate().filter(|(_, note)| *note > 0) {
            let time = 0.05 + index as f64 * 0.11;
            events.push((time, note));
            events.push((time + if LEGATO[index] {1.2} else {0.5} * 0.11, -note));
        }
        events.sort_by(|a, b| a.partial_cmp(b).unwrap());
        events
    };
    let note = |length: f64| vec![(0.05, 48), (0.05 + length, -48)];
    let scenes = [
        ("default", default, 1, rest, line(), original::DEFAULT),
        ("bass", Controls {sub_level: 1.0, vcf_res: 0.8, vcf_env: 0.7, vcf_freq: 0.2, pulse_level: 0.5, ..default}, 0, rest, line(), original::BASS),
        ("bend", Controls {bend_vco: 0.8, bend_vcf: 0.6, lfo_mod_depth: 0.8, sustain: 1.0, ..default}, 1, Performance {bend: 0.7, push: 1.0},
            note(1.0), original::BEND),
        ("random", Controls {lfo_wave: LfoWave::Random, vcf_mod: 0.8, vco_mod: 0.3, lfo_rate: 0.7, sustain: 1.0, ..default}, 1, rest,
            note(1.7), original::RANDOM),
        ("glideauto", Controls {portamento: 0.5, portamento_mode: PortamentoMode::Auto, trigger: Trigger::Gate, ..default}, 1, rest, line(),
            original::GLIDEAUTO),
        ("pwmenv", Controls {saw_level: 0.0, pulse_level: 1.0, pulse_width: 0.9, pwm_source: PwmSource::Envelope, vcf_freq: 0.8, decay: 0.6,
            ..default}, 1, rest, note(1.0), original::PWMENV)
    ];
    for (name, controls, range, performance, events, expected) in scenes {
        let mut voice = Voice::new(48_000.0);
        voice.set_controls(controls);
        voice.set_performance(performance);
        voice.reset(); // but not settled
        let mut keys = Keys::new(48_000.0);
        keys.switches = Switches {range, transpose: 1, trigger: controls.trigger};
        let mut events = events.into_iter().peekable();
        let sound: Vec<f32> = (0..3_000 + 1_511 * expected.len()).map(|frame| {
            while let Some((_, note)) = events.next_if(|(time, _)| (time * 48_000.0 + 0.5) as usize <= frame) {
                if note > 0 {keys.on(note as u32, note as f64)} else {keys.off(-note as u32)}
            }
            if let Some(lines) = keys.next() {voice.set_lines(lines)}
            voice.next()
        }).collect();
        for (index, (mine, expected)) in sound[3_000..].iter().step_by(1_511).zip(expected).enumerate() {
            assert!((mine - expected).abs() < 2e-6, "{name} {index}: {mine} instead of {expected}");
        }
    }
}

#[test]
fn silent_without_notes_and_after_them() {
    let mut synth = Synth::new(48_000.0);
    assert!(level(&synth.play(48_000)) < 2e-5);
    synth.on(1, 48);
    assert!(level(&synth.play(9_600)) > 0.01);
    synth.off(1);
    synth.play(48_000 * 6);
    assert!(synth.play(4_800).iter().all(|sample| *sample == 0.0));
    synth.on(2, 48);
    assert!(level(&synth.play(9_600)) > 0.01);
}

#[test]
fn every_rate_plays_the_same_pitch_and_level() {
    let render = |rate: f32| {
        let mut synth = Synth::plain(rate);
        synth.on(1, 45);
        let sound = synth.play(rate as usize / 2);
        (pitch(&sound[sound.len() / 2..], rate, 110.0), level(&sound))
    };
    let (_, reference) = render(48_000.0);
    for rate in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let (hz, loudness) = render(rate);
        assert!(cents(hz, 110.0).abs() < 2.0, "{rate}: {hz} Hz");
        assert!(decibel(loudness / reference).abs() < 0.1, "{rate}: {loudness}");
    }
}

#[test]
fn every_key_is_in_tune() {
    for note in (21..=96).step_by(5) {
        let wanted = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
        let mut synth = Synth::plain(48_000.0);
        synth.on(1, note);
        synth.play(9_600);
        let hz = pitch(&synth.play(24_000), 48_000.0, wanted);
        assert!(cents(hz, wanted).abs() < 6.0, "{note}: {hz} instead of {wanted}");
    }
}

#[test]
fn range_transpose_and_tune_move_the_pitch() {
    let hertz = |near: f32, set: &dyn Fn(&mut Synth)| {
        let mut synth = Synth::plain(48_000.0);
        set(&mut synth);
        synth.on(1, 57);
        synth.play(9_600);
        pitch(&synth.play(9_600), 48_000.0, near)
    };
    for (range, wanted) in [110.0, 220.0, 440.0, 880.0].into_iter().enumerate() {
        assert!(cents(hertz(wanted, &|synth| synth.choose(RANGE, range as i32)), wanted).abs() < 6.0);
    }
    for (transpose, wanted) in [110.0, 220.0, 440.0].into_iter().enumerate() {
        assert!(cents(hertz(wanted, &|synth| synth.choose(TRANSPOSE, transpose as i32)), wanted).abs() < 6.0);
    }
    for tune in [-64.0, -32.0, -10.0, 10.0, 32.0, 64.0] {
        let wanted = 220.0 * 2f32.powf(tune / 1200.0);
        let error = cents(hertz(wanted, &|synth| synth.set(TUNE, tune)), wanted);
        assert!(error.abs() < 1.0, "{tune} ct is {error} off");
    }
}

#[test]
fn blocks_split_anywhere_and_fresh_instances_sound_the_same() {
    let render = |parts: &[usize]| {
        let mut synth = Synth::new(48_000.0);
        synth.choose(LFO_WAVE, 2);
        synth.set(VCF_MOD, 7.0);
        let mut sound = Vec::new();
        for (id, pitch) in [(1, 36), (2, 48), (3, 39)] {
            synth.on(id, pitch);
            for _ in 0..40 {for part in parts {sound.extend(synth.play(*part))}}
            synth.off(id);
            // long enough to fall asleep in between
            for _ in 0..2_000 {for part in parts {sound.extend(synth.play(*part))}}
        }
        sound
    };
    let whole = render(&[128]);
    assert!(level(&whole[..5_000]) > 0.01);
    assert!(whole == render(&[128]));
    assert!(whole == render(&[1, 60, 3, 64]));
}

#[test]
fn reset_silences_and_starts_afresh() {
    let mut synth = Synth::new(48_000.0);
    synth.set(NOISE, 5.0);
    synth.on(1, 36);
    let first = synth.play(9_600);
    assert!(level(&first) > 0.01);
    RoMono101::reset(&mut synth.0);
    assert!(level(&synth.play(4_800)) < 2e-5);
    RoMono101::reset(&mut synth.0);
    synth.on(2, 36);
    assert!(first == synth.play(9_600));
}

#[test]
fn a_settled_voice_plays_like_a_warm_one() {
    let render = |warm: bool, pulse: f64, width: f64| {
        let mut synth = Voice::new(48_000.0);
        synth.set_controls(Controls {pulse_level: pulse, pulse_width: width, sub_level: 1.0, ..Controls::DEFAULT});
        synth.reset();
        synth.settle();
        let mut keys = Keys::new(48_000.0);
        // a note that is too quiet to hear keeps it awake
        if warm {for _ in 0..48_000 * 4 {if let Some(lines) = keys.next() {synth.set_lines(lines)} synth.set_lines(opendaw_ro_mono_101::circuit::Lines::REST); synth.next();}}
        keys.on(1, 48.0);
        (0..734 * 12).map(|_| {
            if let Some(lines) = keys.next() {synth.set_lines(lines)}
            synth.next()
        }).collect::<Vec<f32>>()
    };
    for (pulse, width) in [(0.0, 0.0), (1.0, 0.0), (1.0, 0.8)] {
        let (warm, settled) = (render(true, pulse, width), render(false, pulse, width));
        for (index, (warm, settled)) in warm.chunks(734 * 2).zip(settled.chunks(734 * 2)).enumerate() {
            let difference = decibel(level(settled) / level(warm));
            assert!(difference.abs() < 2.0, "pulse {pulse} {width}, period {index}: {difference} dB");
        }
    }
}

#[test]
fn a_note_off_ends_its_own_note_and_a_choke_all() {
    let mut synth = Synth::plain(48_000.0);
    synth.on(1, 45);
    synth.on(2, 57);
    synth.play(4_800);
    assert!(cents(pitch(&synth.play(9_600), 48_000.0, 220.0), 220.0).abs() < 6.0); // the newest
    synth.off(2);
    synth.play(4_800);
    assert!(cents(pitch(&synth.play(9_600), 48_000.0, 110.0), 110.0).abs() < 6.0);
    synth.choose(TRIGGER, 1); // the lowest
    synth.on(3, 57);
    synth.play(4_800);
    assert!(cents(pitch(&synth.play(9_600), 48_000.0, 110.0), 110.0).abs() < 6.0);
    synth.event(EVENT_CHOKE, 0, 0);
    synth.play(24_000);
    assert!(level(&synth.play(4_800)) < 1e-3);
}

#[test]
fn glides_and_starts_on_its_first_pitch() {
    let render = |mode: i32, overlap: bool| {
        let mut synth = Synth::plain(48_000.0);
        synth.set(PORTAMENTO, 6.0);
        synth.choose(PORTA_MODE, mode);
        synth.on(1, 45);
        let first = pitch(&synth.play(9_600)[2_400..], 48_000.0, 110.0);
        if !overlap {
            synth.off(1);
            synth.play(480);
        }
        synth.on(2, 57);
        (first, synth.play(48_000 * 2))
    };
    let arrived = |sound: &[f32]| cents(pitch(&sound[1_200..6_000], 48_000.0, 220.0), 220.0).abs() < 20.0;
    let (auto, off, on) = (0, 1, 2);
    for (mode, overlap, glides) in [(auto, false, false), (auto, true, true), (off, true, false), (on, false, true)] {
        let (first, second) = render(mode, overlap);
        assert!(cents(first, 110.0).abs() < 6.0, "mode {mode}: starts with {first} Hz");
        assert_eq!(arrived(&second), !glides, "{} Hz, mode {mode}, overlap {overlap}", pitch(&second[1_200..6_000], 48_000.0, 220.0));
        assert!(cents(pitch(&second[84_000..], 48_000.0, 220.0), 220.0).abs() < 8.0);
    }
}

#[test]
fn the_bender_bends_and_its_push_wobbles() {
    let mut synth = Synth::plain(48_000.0);
    synth.set(BEND_VCO, 10.0);
    synth.on(1, 57);
    synth.play(9_600);
    let straight = synth.play(9_600);
    synth.set(BEND, 1.0);
    synth.play(9_600);
    let up = cents(pitch(&synth.play(9_600), 48_000.0, 614.0), 220.0);
    assert!((up - 1776.0).abs() < 6.0, "{up}");
    synth.set(BEND, 0.0);
    synth.play(9_600);
    assert!(cents(pitch(&synth.play(9_600), 48_000.0, 220.0), 220.0).abs() < 6.0);
    synth.set(PUSH, 1.0);
    synth.play(24_000);
    let wobble: Vec<f32> = synth.play(48_000).chunks(4_000).map(|part| pitch(part, 48_000.0, 220.0)).collect();
    let (low, high) = wobble.iter().fold((f32::MAX, 0.0f32), |(low, high), hz| (low.min(*hz), high.max(*hz)));
    assert!(cents(high, low) > 20.0, "{wobble:?}");
    assert!(level(&straight) > 0.01);
}

#[test]
fn random_steps_the_filter() {
    let mut synth = Synth::plain(48_000.0);
    for (key, value) in [(SAW, 0.0), (NOISE, 10.0), (VCF_MOD, 10.0), (FREQ, 3.0)] {synth.set(key, value)}
    synth.choose(LFO_WAVE, 2);
    synth.on(1, 57);
    let levels: Vec<f32> = synth.play(48_000 * 4).chunks(9_600).map(|part| level(part)).collect();
    let (low, high) = levels.iter().fold((f32::MAX, 0.0f32), |(low, high), value| (low.min(*value), high.max(*value)));
    assert!(decibel(high / low) > 6.0, "{levels:?}");
}

#[test]
fn oscillates_with_the_keys() {
    for (note, wanted) in [(45, 1.0), (57, 2.0)] {
        let render = |note: u32| {
            let mut synth = Synth::plain(48_000.0);
            for (key, value) in [(SAW, 0.0), (RES, 10.0), (KYBD, 10.0), (FREQ, 3.0)] {synth.set(key, value)}
            synth.on(1, note);
            synth.play(24_000);
            let sound = synth.play(48_000);
            assert!(level(&sound) > 0.01);
            sound.windows(2).filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0).count() as f32
        };
        assert!(cents(render(note) / render(45), wanted).abs() < 15.0);
    }
}

#[test]
fn volume_at_zero_is_silent() {
    let mut synth = Synth::new(48_000.0);
    synth.set(VOLUME, 0.0);
    synth.on(1, 36);
    assert!(level(&synth.play(9_600)) < 1e-4);
}

#[test]
fn stays_finite_at_the_extremes() {
    std::thread::scope(|scope| for part in 0..8u32 {scope.spawn(move || {
        for setting in (0..256u32).filter(|setting| setting % 8 == part) {
            let mut synth = Synth::new(44_100.0);
            for (bit, key) in [FREQ, RES, VCF_ENV, VCF_MOD, KYBD, NOISE, 17].into_iter().enumerate() {
                synth.set(key, if setting >> bit & 1 == 1 {10.0} else {0.0})
            }
            synth.choose(VCA, (setting >> 7) as i32);
            synth.set(VOLUME, 10.0);
            for id in 0..40 {
                synth.on(id, [0, 127, 36, 60][id as usize % 4]);
                synth.set(BEND, id as f32 % 3.0 - 1.0);
                level(&synth.play(100));
            }
            for id in 0..40 {synth.off(id)}
            level(&synth.play(2_000));
            assert_eq!(synth.0.failures(), 0);
        }
    });});
}

#[test]
fn a_moved_slider_makes_no_step() {
    let mut synth = Synth::plain(48_000.0);
    for (key, value) in [(SAW, 0.0), (17, 0.0), (NOISE, 0.0), (RES, 10.0), (FREQ, 3.0)] {synth.set(key, value)} // a sine
    synth.on(1, 45);
    synth.play(48_000);
    let jump = |sound: &[f32]| sound.windows(3).map(|part| (part[0] - 2.0 * part[1] + part[2]).abs()).fold(0.0, f32::max);
    let still = jump(&synth.play(4_800));
    synth.set(VOLUME, 4.0);
    let moved = jump(&synth.play(4_800));
    assert!(moved < still * 3.0 + 1e-3, "{moved} against {still}");
}
