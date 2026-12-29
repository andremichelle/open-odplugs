//! What is easy to break: that notes are in tune and end, that four at once are as one alone, that every choice sounds and stays finite.
use opendaw_odin2::engine::Engine;
use opendaw_odin2::params::*;

const OSCILLATORS: [f32; 11] = [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 15.0, 20.0, 21.0, 22.0];
const KINDS: [f32; 13] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 15.0, 19.0, 24.0, 25.0, 30.0, 35.0];

fn engine(change: impl Fn(&mut Engine)) -> Box<Engine> {
    // SAFETY: the host zeroes it too
    let mut engine: Box<Engine> = unsafe { Box::new_zeroed().assume_init() };
    engine.init(48000.0);
    for start in OSCS {
        for (key, value) in [
            (osc::TYPE, 1.0), (osc::VOLUME, 1.0), (osc::RESET, 1.0), (osc::WAVE, 3.0), (osc::PULSE_WIDTH, 0.5), (osc::WAVETABLE, 1.0),
            (osc::POSITION_SOURCE, 10.0), (osc::VECTOR_A, 101.0), (osc::VECTOR_B, 102.0), (osc::VECTOR_C, 103.0), (osc::VECTOR_D, 104.0),
            (osc::CHIP_WAVE, 1.0), (osc::ARP_SPEED, 24.0), (osc::STEP2, 12.0), (osc::CARRIER_WAVE, 1.0), (osc::MODULATOR_WAVE, 1.0),
            (osc::CARRIER_RATIO, 1.0), (osc::MODULATOR_RATIO, 1.0), (osc::LOWPASS, 20000.0), (osc::HIGHPASS, 20.0)
        ] {engine.set(start + key, value)}
    }
    for (index, start) in FILTERS.into_iter().enumerate() {
        for (key, value) in [(filter::TYPE, 1.0), (filter::FREQUENCY, 5000.0), (filter::GAIN, 1.0), (filter::VOWEL_RIGHT, 2.0), (filter::RING_AMOUNT, 1.0)] {
            // the third has no more than it uses
            if index < 2 || key <= filter::FREQUENCY {engine.set(start + key, value)}
        }
    }
    for key in [filter::OSC1, filter::OSC2, filter::OSC3] {engine.set(FILTERS[0] + key, 1.0)}
    engine.set(FILTERS[2] + filter::TYPE, 1.0);
    for start in ENVELOPES {
        for (key, value) in [(envelope::ATTACK, 0.001), (envelope::DECAY, 0.1), (envelope::SUSTAIN, 0.8), (envelope::RELEASE, 0.02)] {engine.set(start + key, value)}
    }
    for start in LFOS {engine.set(start + lfo::FREQUENCY, 3.0)}
    for (index, value) in [
        (OSCS[0] + osc::TYPE, 2.0), (AMP + amp::FILTER1, 1.0), (AMP + amp::GAIN, 1.0), (PLAY + play::UNISON, 1.0), (PLAY + play::MODE, 1.0),
        (PLAY + play::BEND_RANGE, 12.0), (PLAY + play::MASTER, 1.0), (ARP + arp::OCTAVES, 1.0), (ARP + arp::DIRECTION, 10.0),
        (ARP + arp::STEPS, 16.0), (ARP + arp::GATE, 0.6), (ARP + arp::DENOMINATOR, 5.0)
    ] {engine.set(index, value)}
    change(&mut engine);
    engine
}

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

fn off(a: &[f32], b: &[f32]) -> f32 {a.iter().zip(b).fold(0.0, |off, (a, b)| off.max((a - b).abs()))}

#[test]
fn a_note_sounds_in_tune_and_ends() {
    for rate in [44100.0, 48000.0, 96000.0] {
        let mut engine = engine(|_| {});
        engine.init(rate);
        assert_eq!(peak(&render(&mut engine, 4)), 0.0);
        engine.note_on(1, 69.0, 0.8);
        let sound = render(&mut engine, 600);
        assert!(peak(&sound) > 0.02);
        let hertz = hertz(&sound[9600..]) * rate / 48000.0;
        assert!((hertz - 440.0).abs() < 2.5, "{rate}: {hertz}");
        engine.note_off(1);
        render(&mut engine, 2000);
        assert!(peak(&render(&mut engine, 10)) < 1e-6);
    }
}

#[test]
fn every_oscillator_and_wave_sounds() {
    for kind in OSCILLATORS {
        for choice in 0..6 {
            let mut engine = engine(|engine| {
                engine.set(OSCS[0] + osc::TYPE, kind);
                engine.set(OSCS[0] + osc::WAVE, choice.min(3) as f32);
                engine.set(OSCS[0] + osc::WAVETABLE, 1.0 + choice as f32 * 6.8);
                engine.set(OSCS[0] + osc::CHIP_WAVE, 1.0 + choice as f32 * 2.0);
                engine.set(OSCS[0] + osc::FM, choice as f32 * 0.2);
                engine.set(OSCS[0] + osc::DETUNE, choice as f32 * 0.2);
                engine.set(OSCS[0] + osc::ARP_ON, (choice > 3) as u8 as f32);
            });
            engine.note_on(1, 60.0, 1.0);
            let peak = peak(&render(&mut engine, 80));
            assert!(peak > 0.005 && peak < 4.0, "oscillator {kind} choice {choice}: {peak}");
        }
    }
}

#[test]
fn every_filter_stays_finite_when_it_is_driven_hard() {
    for kind in KINDS {
        for frequency in [20.0, 1000.0, 20000.0] {
            for place in 0..3 {
                let mut engine = engine(|engine| {
                    engine.set(OSCS[0] + osc::WAVE, 0.0);
                    engine.set(FILTERS[place] + filter::TYPE, kind);
                    engine.set(FILTERS[place] + filter::FREQUENCY, frequency);
                    // all of its sound going round again, a comb gets louder for as long as a note is held, as in the original
                    engine.set(FILTERS[place] + filter::RESONANCE, if kind == 30.0 {0.95} else {1.0});
                    engine.set(FILTERS[place] + filter::ENVELOPE, 1.0);
                    engine.set(FILTERS[place] + filter::KEYBOARD, 1.0);
                    engine.set(FILTERS[place] + filter::SATURATION, 1.0);
                    engine.set(FILTERS[0] + filter::OSC1, 1.0);
                    engine.set(FILTERS[1] + filter::OSC1, 1.0);
                    engine.set(AMP + amp::FILTER2, 1.0);
                });
                for key in 0..12 {engine.note_on(key, 24.0 + key as f32 * 8.0, 1.0)}
                let peak = peak(&render(&mut engine, 200));
                assert!(peak < 200.0, "filter {place} kind {kind} at {frequency}: {peak}");
            }
        }
    }
}

#[test]
fn lanes_do_not_hear_each_other() {
    // one with a row that moves each sample too
    for source in [0.0, 100.0] {
        let sound = |keys: &[f32]| {
            let mut engine = engine(|engine| {
                engine.set(FILTERS[0] + filter::TYPE, 2.0);
                engine.set(FILTERS[0] + filter::RESONANCE, 0.5);
                engine.set(ROWS[0] + row::SOURCE, source);
                engine.set(ROWS[0] + row::TARGET1, 301.0);
                engine.set(ROWS[0] + row::AMOUNT1, 0.3);
            });
            for (id, &key) in keys.iter().enumerate() {engine.note_on(id as u32, key, 0.8)}
            render(&mut engine, 80)
        };
        let keys = [40.0, 47.0, 55.0, 64.0, 72.0];
        let together = sound(&keys);
        let mut sum = vec![0.0; together.len()];
        for key in keys {sum.iter_mut().zip(sound(&[key])).for_each(|(sum, value)| *sum += value)}
        assert!(off(&together, &sum) < 2e-3, "{source}: {}", off(&together, &sum));
    }
}

#[test]
fn more_keys_than_voices_leave_none_behind() {
    for (mode, unison) in [(1.0, 1.0), (1.0, 6.0), (1.0, 12.0), (0.0, 1.0), (2.0, 3.0)] {
        let mut engine = engine(|engine| {
            engine.set(PLAY + play::MODE, mode);
            engine.set(PLAY + play::UNISON, unison);
            engine.set(PLAY + play::DETUNE, 0.5);
        });
        for round in 0..20u32 {
            for key in 0..30 {engine.note_on(round * 100 + key, 30.0 + (key * 7 % 60) as f32, 0.7)}
            assert!(peak(&render(&mut engine, 3)) < 24.0);
            for key in 0..30 {engine.note_off(round * 100 + key)}
        }
        render(&mut engine, 2000);
        assert!(peak(&render(&mut engine, 4)) < 1e-6, "mode {mode} unison {unison}");
    }
}

#[test]
fn legato_goes_back_to_the_key_that_is_held() {
    let mut engine = engine(|engine| engine.set(PLAY + play::MODE, 0.0));
    engine.note_on(1, 57.0, 0.8);
    engine.note_on(2, 69.0, 0.8);
    assert!((hertz(&render(&mut engine, 400)[9600..]) - 440.0).abs() < 3.0);
    engine.note_off(2);
    assert!((hertz(&render(&mut engine, 400)[9600..]) - 220.0).abs() < 3.0);
}

#[test]
fn the_arpeggiator_plays_and_stops() {
    let mut engine = engine(|engine| {
        engine.set(ARP + arp::ON, 1.0);
        for step in 0..16 {engine.set(ARP + arp::ON1 + step * 4, 1.0)}
    });
    for (id, key) in [48.0, 55.0, 60.0].into_iter().enumerate() {engine.note_on(id as u32, key, 0.8)}
    let sound = render(&mut engine, 750);
    // it is quiet between the steps
    let loud: Vec<bool> = sound.chunks(480).map(|chunk| peak(chunk) > 0.01).collect();
    let starts = loud.windows(2).filter(|pair| !pair[0] && pair[1]).count();
    assert!((8..=34).contains(&starts), "{starts}");
    for id in 0..3 {engine.note_off(id)}
    render(&mut engine, 2000);
    assert!(peak(&render(&mut engine, 10)) < 1e-6);
}

#[test]
fn effects_work_in_any_order_and_end() {
    let effects = [DELAY, PHASER, FLANGER, CHORUS, REVERB];
    for turn in 0..5 {
        let mut engine = engine(|engine| {
            for (index, start) in effects.into_iter().enumerate() {
                engine.set(start, 1.0);
                engine.set(start + 1, ((index + turn) % 5) as f32);
            }
            for (index, value) in [
                (DELAY + delay::TIME, 0.1), (DELAY + delay::FEEDBACK, 0.4), (DELAY + delay::HIGHPASS, 50.0), (DELAY + delay::DRY, 1.0), (DELAY + delay::WET, 0.5),
                (PHASER + phaser::RATE, 0.5), (PHASER + phaser::AMOUNT, 0.5), (PHASER + phaser::FREQUENCY, 600.0), (PHASER + phaser::FEEDBACK, 0.4), (PHASER + phaser::MIX, 0.5),
                (FLANGER + flanger::RATE, 0.5), (FLANGER + flanger::AMOUNT, 0.5), (FLANGER + flanger::FEEDBACK, 0.4), (FLANGER + flanger::MIX, 0.5),
                (CHORUS + chorus::RATE, 0.5), (CHORUS + chorus::AMOUNT, 0.5), (CHORUS + chorus::FEEDBACK, 0.2), (CHORUS + chorus::MIX, 0.5),
                (REVERB + reverb::DELAY, 20.0), (REVERB + reverb::HALL, 0.8), (REVERB + reverb::DAMPING, 5000.0), (REVERB + reverb::EQ_FREQUENCY, 1000.0), (REVERB + reverb::MIX, 0.4)
            ] {engine.set(index, value)}
        });
        engine.note_on(1, 60.0, 0.8);
        let loud = peak(&render(&mut engine, 200));
        assert!(loud > 0.01 && loud < 4.0, "turn {turn}: {loud}");
        engine.note_off(1);
        render(&mut engine, 8000);
        assert!(peak(&render(&mut engine, 10)) < 1e-4, "turn {turn}");
    }
}

#[test]
fn a_drawn_wave_is_heard() {
    for (kind, first, count) in [(20.0, osc::WAVE_DRAW, 193), (21.0, osc::CHIP_DRAW, 32), (22.0, osc::SPEC_DRAW, 49)] {
        let sound = |drawn: bool| {
            let mut engine = engine(|engine| {
                engine.set(OSCS[0] + osc::TYPE, kind);
                if drawn {for index in 0..count {engine.set(OSCS[0] + first + index, if index % 5 < 2 {900.0} else {-300.0})}}
            });
            engine.note_on(1, 48.0, 0.8);
            render(&mut engine, 80)
        };
        let (plain, drawn) = (sound(false), sound(true));
        assert!(peak(&plain) > 0.01 && peak(&drawn) > 0.01);
        assert!(off(&plain, &drawn) > 0.02, "kind {kind}");
    }
}

#[test]
fn a_keyboard_of_one_and_an_envelope_of_minus_one_cancel() {
    // as in the original, whose factory presets rely on it
    let sound = |keyboard: f32, envelope: f32| {
        let mut engine = engine(|engine| {
            engine.set(FILTERS[0] + filter::TYPE, 2.0);
            engine.set(FILTERS[0] + filter::FREQUENCY, 576.0);
            engine.set(FILTERS[0] + filter::KEYBOARD, keyboard);
            engine.set(FILTERS[0] + filter::ENVELOPE, envelope);
        });
        engine.note_on(1, 57.0, 0.8);
        render(&mut engine, 100)
    };
    let plain = sound(0.0, 0.0);
    assert!(off(&plain, &sound(1.0, -1.0)) < 1e-6);
    assert!(off(&plain, &sound(1.0, -0.9)) > 0.01);
}
