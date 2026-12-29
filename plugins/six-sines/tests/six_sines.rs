//! What is easy to break: who gets a voice, that voices end, that four at once are as one alone, that every choice sounds and stays finite.
use opendaw_six_sines::engine::Engine;
use opendaw_six_sines::envelope::from_milliseconds;
use opendaw_six_sines::params::*;

fn engine(change: impl Fn(&mut Engine)) -> Box<Engine> {
    // SAFETY: the engine zeroes it too
    let mut engine: Box<Engine> = unsafe { Box::new_zeroed().assume_init() };
    engine.init(48000.0);
    for node in 0..NODES {
        for (key, value) in [(env::POWER, 1.0), (env::SUSTAIN, 1.0), (env::RELEASE, 1.0), (env::TRIGGER, 3.0), (env::SCALES, 1.0), (lfo::BIPOLAR, 1.0), (lfo::STEP_COUNT, 16.0)] {
            engine.set(NODE_STARTS[node] + key, value, false);
        }
    }
    for op in 0..6 {
        set(&mut engine, SOURCES + op, source::KEYTRACK, 1.0);
        set(&mut engine, SOURCES + op, source::UNISON, 3.0);
        set(&mut engine, SOURCES + op, source::M, 0.5);
        set(&mut engine, SOURCES + op, source::N, 0.5);
    }
    set(&mut engine, SOURCES, source::ACTIVE, 1.0);
    set(&mut engine, MIXERS, mixer::ACTIVE, 1.0);
    set(&mut engine, MIXERS, mixer::LEVEL, 1.0);
    for (key, value) in [
        (env::RELEASE, from_milliseconds(20.0)), (main::LEVEL, 1.0), (main::POLY_LIMIT, 64.0), (main::PIANO_MODE, 1.0), (main::UNISON, 1.0),
        (main::OUTPUT_GAIN, 1.0), (main::GLIDE, 1.965_784), (main::ATTACK_FLOOR, 1.0)
    ] {set(&mut engine, MAIN, key, value)}
    change(&mut engine);
    engine
}

fn set(engine: &mut Engine, node: usize, key: usize, value: f32) {engine.set(NODE_STARTS[node] + key, value, false)}

fn render(engine: &mut Engine, blocks: usize) -> Vec<f32> {
    let mut sound = Vec::new();
    for _ in 0..blocks {
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        engine.render(&mut left, &mut right);
        assert!(left.iter().chain(&right).all(|value| value.is_finite()));
        sound.extend(left);
    }
    sound
}

fn peak(sound: &[f32]) -> f32 {sound.iter().fold(0.0, |peak, value| peak.max(value.abs()))}

fn hertz(sound: &[f32]) -> f32 {
    sound.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count() as f32 * 48000.0 / sound.len() as f32
}

#[test]
fn a_note_sounds_in_tune_and_ends() {
    let mut engine = engine(|_| {});
    assert_eq!(peak(&render(&mut engine, 4)), 0.0);
    engine.note_on(1, 69.0, 0.8);
    let sound = render(&mut engine, 400);
    assert!(peak(&sound) > 0.05);
    assert!((hertz(&sound[4800..]) - 440.0).abs() < 2.0, "{}", hertz(&sound[4800..]));
    engine.note_off(1);
    render(&mut engine, 100);
    assert_eq!(peak(&render(&mut engine, 10)), 0.0);
}

#[test]
fn every_choice_of_a_source_sounds() {
    for (key, count, mode) in [(source::WAVEFORM, 21, 0.0), (source::MAP_SHAPE, 6, 1.0), (source::WINDOW, 7, 2.0), (source::NOISE_MODE, 5, 3.0), (source::NOISE_TYPE, 4, 3.0)] {
        for choice in 0..count {
            for m in [0.0, 1.0] {
                let mut engine = engine(|engine| {
                    set(engine, SOURCES, source::MODE, mode);
                    set(engine, SOURCES, source::M, m);
                    set(engine, SOURCES, key, choice as f32);
                });
                engine.note_on(1, 60.0, 1.0);
                let peak = peak(&render(&mut engine, 60));
                assert!(peak > 0.01 && peak < 4.0, "mode {mode} choice {choice}: {peak}");
            }
        }
    }
}

#[test]
fn every_way_of_modulation_changes_the_sound() {
    let sound = |mode: Option<f32>| {
        let mut engine = engine(|engine| {
            set(engine, SOURCES + 1, source::ACTIVE, 1.0);
            set(engine, MIXERS, mixer::ACTIVE, 0.0);
            set(engine, MIXERS + 1, mixer::ACTIVE, 1.0);
            set(engine, MIXERS + 1, mixer::LEVEL, 1.0);
            if let Some(mode) = mode {
                set(engine, MATRIX, matrix::ACTIVE, 1.0);
                set(engine, MATRIX, matrix::DEPTH, 0.4);
                set(engine, MATRIX, matrix::MODE, mode);
            }
        });
        engine.note_on(1, 60.0, 1.0);
        render(&mut engine, 60)
    };
    let plain = sound(None);
    for mode in 0..4 {
        let other = sound(Some(mode as f32));
        let off = plain.iter().zip(&other).fold(0.0f32, |off, (a, b)| off.max((a - b).abs()));
        assert!(off > 0.02, "mode {mode}: {off}");
    }
}

#[test]
fn lanes_do_not_hear_each_other() {
    let sound = |keys: &[f32]| {
        let mut engine = engine(|engine| {
            set(engine, FEEDBACKS, feedback::ACTIVE, 1.0);
            set(engine, FEEDBACKS, feedback::LEVEL, 0.3);
        });
        for (id, &key) in keys.iter().enumerate() {engine.note_on(id as u32, key, 0.8)}
        render(&mut engine, 80)
    };
    let keys = [40.0, 47.0, 55.0, 64.0, 72.0];
    let together = sound(&keys);
    let mut sum = vec![0.0; together.len()];
    for key in keys {sum.iter_mut().zip(sound(&[key])).for_each(|(sum, value)| *sum += value)}
    let off = together.iter().zip(&sum).fold(0.0f32, |off, (a, b)| off.max((a - b).abs()));
    assert!(off < 2e-3, "{off}");
}

#[test]
fn more_keys_than_voices_leave_none_behind() {
    for (mode, unison) in [(0.0, 1.0), (0.0, 5.0), (1.0, 1.0), (1.0, 3.0)] {
        let mut engine = engine(|engine| {
            set(engine, MAIN, main::POLY_LIMIT, 8.0);
            set(engine, MAIN, main::PLAY_MODE, mode);
            set(engine, MAIN, main::UNISON, unison);
        });
        for round in 0..20u32 {
            for key in 0..30 {engine.note_on(round * 100 + key, 30.0 + (key * 7 % 60) as f32, 0.7)}
            assert!(peak(&render(&mut engine, 3)) < 12.0);
            for key in 0..30 {engine.note_off(round * 100 + key)}
        }
        render(&mut engine, 200);
        assert_eq!(peak(&render(&mut engine, 4)), 0.0, "mode {mode} unison {unison}");
    }
}

#[test]
fn a_mono_voice_goes_back_to_the_key_that_is_held() {
    let mut engine = engine(|engine| set(engine, MAIN, main::PLAY_MODE, 1.0));
    engine.note_on(1, 57.0, 0.8);
    engine.note_on(2, 69.0, 0.8);
    assert!((hertz(&render(&mut engine, 400)[9600..]) - 440.0).abs() < 3.0);
    engine.note_off(2);
    assert!((hertz(&render(&mut engine, 400)[9600..]) - 220.0).abs() < 3.0);
}

#[test]
fn an_envelope_on_release_waits_for_it() {
    let mut engine = engine(|engine| {
        set(engine, MAIN, env::RELEASE, from_milliseconds(500.0));
        set(engine, MIXERS, env::TRIGGER, 4.0);
        set(engine, MIXERS, env::ATTACK, from_milliseconds(20.0));
    });
    engine.note_on(1, 60.0, 0.8);
    assert!(peak(&render(&mut engine, 60)) < 1e-4);
    engine.note_off(1);
    assert!(peak(&render(&mut engine, 60)) > 0.02);
}

#[test]
fn every_rate_and_resampler_keeps_the_level() {
    for host in [44100.0, 48000.0, 96000.0] {
        for oversampling in 0..4 {
            for resampler in 0..6 {
                let mut engine = engine(|_| {});
                engine.init(host);
                set(&mut engine, MAIN, main::OVERSAMPLING, oversampling as f32);
                set(&mut engine, MAIN, main::RESAMPLER, resampler as f32);
                engine.note_on(1, 60.0, 0.8);
                let sound = render(&mut engine, 100);
                let peak = peak(&sound[6400..]);
                assert!(peak == 0.0 || (0.05..1.2).contains(&peak), "{host} {oversampling} {resampler}: {peak}");
            }
        }
    }
}

#[test]
fn the_high_pass_takes_away_what_stands_still() {
    let middle = |high_pass: f32| {
        let mut engine = engine(|engine| {
            set(engine, SOURCES, source::WAVEFORM, 20.0);
            set(engine, SOURCES, source::MODE, 1.0);
            set(engine, SOURCES, source::MAP_SHAPE, 2.0);
            set(engine, SOURCES, source::M, 0.8);
            set(engine, MAIN, main::HIGH_PASS, high_pass);
        });
        engine.note_on(1, 45.0, 0.8);
        let sound = render(&mut engine, 400);
        sound[24000..48000].iter().sum::<f32>() / 24000.0
    };
    assert!(middle(0.0).abs() > 0.02, "{}", middle(0.0));
    for high_pass in [1.0, 2.0, 3.0] {assert!(middle(high_pass).abs() < 1e-3, "{high_pass}: {}", middle(high_pass))}
}

#[test]
fn the_sound_of_version_1_2_stays_beside_the_new_one() {
    // the squarish wave has another table there, and each block keeps some of the one before
    let sound = |legacy: f32, wave: f32| {
        let mut engine = engine(|engine| {
            set(engine, SOURCES, source::WAVEFORM, wave);
            set(engine, MAIN, main::LEGACY, legacy);
        });
        engine.note_on(1, 60.0, 1.0);
        render(&mut engine, 60)
    };
    let differs = |wave: f32| peak(&sound(0.0, wave).iter().zip(sound(1.0, wave)).map(|(new, old)| new - old).collect::<Vec<f32>>());
    assert!(peak(&sound(1.0, 2.0)) > 0.05);
    assert!(differs(2.0) > 1e-3, "{}", differs(2.0));
}
