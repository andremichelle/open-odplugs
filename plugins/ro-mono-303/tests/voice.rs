use abi::{Block, BlockFlags, EventRecord, FieldValue, Instrument, ParamValue, EVENT_CHOKE, EVENT_NOTE_OFF, EVENT_NOTE_ON};
use opendaw_ro_mono_303::units::UNITS;
use opendaw_ro_mono_303::voice::{Controls, Lines, Voice};
use opendaw_ro_mono_303::{RoMono303, State};

const CUTOFF: u16 = 11;
const RESONANCE: u16 = 12;
const ENV_MOD: u16 = 13;
const VOLUME: u16 = 16;

struct Synth(Box<State>);

impl Synth {
    fn new(rate: f32) -> Self {
        let mut state: Box<State> = unsafe {Box::new(core::mem::zeroed())};
        RoMono303::init(&mut state, rate);
        Self(state)
    }

    fn event(&mut self, kind: u32, id: u32, pitch: u32, velocity: f32) {
        RoMono303::handle_event(&mut self.0, &EventRecord {position: 0.0, offset: 0, kind, id, pitch, velocity, cent: 0.0, duration: 0.0})
    }

    fn on(&mut self, id: u32, pitch: u32, velocity: f32) {self.event(EVENT_NOTE_ON, id, pitch, velocity)}
    fn off(&mut self, id: u32) {self.event(EVENT_NOTE_OFF, id, 0, 0.0)}

    fn set(&mut self, key: u16, value: f32) {
        RoMono303::parameter_changed(&mut self.0, abi::native_parameter_id(&[key]), ParamValue::Float(value))
    }

    fn square(&mut self) {RoMono303::parameter_changed(&mut self.0, abi::native_parameter_id(&[17]), ParamValue::Int(1))}

    fn play(&mut self, frames: usize) -> Vec<f32> {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        let block = Block {index: 0, flags: BlockFlags(0), p0: 0.0, p1: 0.0, anchor: 0.0, anchor_frame: 0, s0: 0, s1: frames as u32, bpm: 120.0};
        RoMono303::process_audio(&mut self.0, [&mut left, &mut right], &block);
        assert_eq!(left, right);
        left
    }
}

fn level(samples: &[f32]) -> f32 {
    assert!(samples.iter().all(|sample| sample.is_finite() && sample.abs() < 2.0));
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

#[test]
fn silent_without_notes_and_after_them() {
    let mut synth = Synth::new(48_000.0);
    assert!(level(&synth.play(48_000)) < 1e-6);
    synth.on(1, 36, 0.6);
    assert!(level(&synth.play(9_600)) > 0.01);
    synth.off(1);
    synth.play(48_000 * 6);
    assert!(synth.play(4_800).iter().all(|sample| *sample == 0.0));
}

#[test]
fn every_rate_plays_the_same_pitch_and_level() {
    let render = |rate: f32| {
        let mut synth = Synth::new(rate);
        synth.on(1, 45, 0.6);
        let sound = synth.play(rate as usize / 2);
        (pitch(&sound[sound.len() / 2..], rate, 110.0), level(&sound))
    };
    let (_, reference) = render(48_000.0);
    for rate in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let (hz, loudness) = render(rate);
        assert!((hz - 110.0).abs() < 0.1, "{rate}: {hz} Hz");
        assert!(decibel(loudness / reference).abs() < 0.1, "{rate}: {loudness}");
    }
}

#[test]
fn blocks_split_anywhere_and_fresh_instances_sound_the_same() {
    let render = |parts: &[usize]| {
        let mut synth = Synth::new(48_000.0);
        let mut sound = Vec::new();
        for (id, pitch) in [(1, 36), (2, 48), (3, 39)] {
            synth.on(id, pitch, 0.9);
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
    synth.on(1, 36, 1.0);
    let first = synth.play(9_600);
    assert!(level(&first) > 0.01);
    RoMono303::reset(&mut synth.0);
    assert!(level(&synth.play(4_800)) < 1e-6);
    RoMono303::reset(&mut synth.0);
    synth.on(2, 36, 1.0);
    assert!(first == synth.play(9_600));
}

#[test]
fn a_settled_voice_plays_like_a_warm_one() {
    // level by period. Where the oscillator stands when the note starts moves it by up to 1.5 dB between warm ones
    let period = 734; // C2 at 48 kHz
    for unit in 0..UNITS.len() {
        for square in [false, true] {
            for knob in [0.0, 0.5, 1.0] {
                let render = |warm: bool| {
                    let mut voice = Voice::new(48_000.0, UNITS[unit]);
                    voice.set_controls(Controls {cutoff: 0.5, resonance: knob, env_mod: knob, accent: knob, square, ..Controls::DEFAULT});
                    if warm {voice.warm_up(3.0)} else {voice.settle()}
                    voice.set_lines(Lines {note: 36.0, gate: true, accent: true, slide: false}, true);
                    (0..period * 16).map(|_| voice.next()).collect::<Vec<f32>>()
                };
                let (warm, settled) = (render(true), render(false));
                let whole = decibel(level(&settled[period..]) / level(&warm[period..]));
                assert!(whole.abs() < 0.5, "unit {unit}, square {square}, knobs {knob}: {whole} dB");
                for (index, (warm, settled)) in warm.chunks(period).zip(settled.chunks(period)).enumerate().skip(1) {
                    let difference = decibel(level(settled) / level(warm));
                    assert!(difference.abs() < 2.0, "unit {unit}, square {square}, knobs {knob}, period {index}: {difference} dB");
                }
            }
        }
    }
}

#[test]
fn velocity_100_accents_and_overlaps_slide() {
    let peak = |velocity: f32| {
        let mut synth = Synth::new(48_000.0);
        synth.set(15, 10.0);
        synth.on(1, 36, velocity);
        level(&synth.play(4_800))
    };
    assert_eq!(peak(0.1), peak(99.0 / 127.0));
    assert!(decibel(peak(100.0 / 127.0) / peak(99.0 / 127.0)) > 3.0);

    let second = |overlap: bool| {
        let mut synth = Synth::new(48_000.0);
        synth.on(1, 45, 0.6);
        synth.play(9_600);
        if !overlap {synth.off(1)}
        synth.on(2, 57, 0.6);
        if overlap {synth.off(1)}
        synth.play(24_000)
    };
    let (slid, struck) = (second(true), second(false));
    // the slide takes its time, and only the struck note opens the filter again
    assert!((pitch(&struck[2_400..7_200], 48_000.0, 220.0) - 220.0).abs() < 1.0);
    let crossings = |sound: &[f32]| sound.windows(2).filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0).count();
    assert!(crossings(&slid[..2_400]) < crossings(&struck[240..2_640]), "{} {}", crossings(&slid[..2_400]), crossings(&struck[240..2_640]));
    assert!((pitch(&slid[14_400..], 48_000.0, 220.0) - 220.0).abs() < 0.5);
    assert!(decibel(level(&struck[..4_800]) / level(&slid[..4_800])) > 0.5);
}

#[test]
fn a_note_off_ends_its_own_note_and_a_choke_all() {
    let mut synth = Synth::new(48_000.0);
    synth.on(1, 45, 0.6);
    synth.on(2, 45, 0.6);
    synth.off(1);
    synth.play(4_800);
    assert!(level(&synth.play(4_800)) > 0.01);
    synth.on(3, 57, 0.6);
    synth.off(3);
    synth.play(24_000);
    assert!((pitch(&synth.play(9_600), 48_000.0, 110.0) - 110.0).abs() < 0.5);
    synth.event(EVENT_CHOKE, 0, 0, 0.0);
    synth.play(4_800);
    assert!(level(&synth.play(4_800)) < 1e-3);
}

#[test]
fn volume_at_zero_is_off() {
    let mut synth = Synth::new(48_000.0);
    synth.set(VOLUME, 0.0);
    synth.on(1, 36, 1.0);
    assert!(synth.play(9_600).iter().all(|sample| *sample == 0.0));
}

#[test]
fn stays_finite_at_the_extremes() {
    for unit in 0..UNITS.len() as i32 {
        for setting in 0..32u32 {
            let mut synth = Synth::new(44_100.0);
            RoMono303::field_changed(&mut synth.0, abi::observe_field(&[18]), FieldValue::Int(unit));
            for (bit, key) in [CUTOFF, RESONANCE, ENV_MOD, 15].into_iter().enumerate() {
                synth.set(key, if setting >> bit & 1 == 1 {10.0} else {0.0})
            }
            synth.set(VOLUME, 10.0);
            if setting >> 4 == 1 {synth.square()}
            for id in 0..40 {synth.on(id, [0, 127, 36, 60][id as usize % 4], 1.0); level(&synth.play(200));}
            for id in 0..40 {synth.off(id)}
            level(&synth.play(2_000));
        }
    }
}

#[test]
fn every_unit_sounds_different() {
    let sounds: Vec<Vec<f32>> = (0..UNITS.len() as i32).map(|unit| {
        let mut synth = Synth::new(48_000.0);
        RoMono303::field_changed(&mut synth.0, abi::observe_field(&[18]), FieldValue::Int(unit));
        synth.on(1, 36, 1.0);
        synth.play(9_600)
    }).collect();
    for (index, sound) in sounds.iter().enumerate() {
        assert!(level(sound) > 0.01);
        assert!(sounds[..index].iter().all(|other| other != sound));
    }
}

#[test]
fn a_held_key_transposes_the_pattern_and_ends_nothing() {
    const NONE: EventRecord = EventRecord {position: 0.0, offset: 0, kind: 0, id: 0, pitch: 0, velocity: 0.0, cent: 0.0, duration: 0.0};
    let play = |key: Option<u32>| {
        let mut synth = Synth::new(48_000.0);
        // native builds give every observed field the same id
        synth.0.sequencer.patterns[0].lists = [[9; 16], [0; 16], [1; 16], [0; 16], [0; 16]];
        RoMono303::parameter_changed(&mut synth.0, abi::native_parameter_id(&[19]), ParamValue::Int(1));
        let mut events = [NONE; 8];
        let flags = BlockFlags(BlockFlags::TRANSPORTING | BlockFlags::DISCONTINUOUS);
        assert_eq!(RoMono303::generate_events(&mut synth.0, 0.0, 5.0, flags, &mut events), 1);
        if let Some(pitch) = key {synth.on(7, pitch, 0.5)} // the key comes with the first step
        RoMono303::handle_event(&mut synth.0, &events[0]);
        let sound = synth.play(14_400);
        synth.off(7);
        assert!(level(&synth.play(4_800)) > 0.01);
        sound
    };
    assert!((pitch(&play(None)[4_800..], 48_000.0, 110.0) - 110.0).abs() < 0.3);
    assert!((pitch(&play(Some(43))[4_800..], 48_000.0, 164.8) - 164.8).abs() < 0.5);
}
