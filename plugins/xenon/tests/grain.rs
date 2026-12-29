//! The grains: the formats of a sample sound alike, a grain ends where its length says, the windows meet their formulas.
use opendaw_xenon::grain::{render, Bus, Grain, Start, BLOCK};
use opendaw_xenon::params::{Params, COUNT};
use opendaw_xenon::simd::Stored;
use opendaw_xenon::window::Windows;

const RATE: f32 = 48000.0;

fn zeroed<T>() -> Box<T> {
    // SAFETY: only used for numbers, bools and arrays of them
    unsafe { Box::new_zeroed().assume_init() }
}

fn windows() -> Box<Windows> {
    let mut windows: Box<Windows> = zeroed();
    windows.init();
    windows
}

fn start() -> Start {
    Start {
        voice: 0, position: 10.0, increment: 1.0, length: 1000.0, age: -5.0, shape: 0.25, semitones: 3.0, filter: 0, cutoff: 5000.0,
        resonance: 0.3, azimuth: 70.0, elevation: 20.0, distance: 2.0, turn: 90.0, room: 0.5, gain: 0.0
    }
}

fn play<T: Stored>(start: Start, left: &[T], right: &[T], stereo: bool, frames: usize) -> [Vec<f32>; 3] {
    let windows = windows();
    let params: Box<Params> = zeroed();
    let mut grains: Box<[Grain; 4]> = zeroed();
    grains[1].spawn(start, &params, RATE);
    let mut sound: [Vec<f32>; 3] = Default::default();
    for _ in 0..frames / BLOCK {
        let (mut to_left, mut to_right, mut to_room) = ([0.0; BLOCK], [0.0; BLOCK], [0.0; BLOCK]);
        let mut bus = Bus {left: &mut to_left, right: &mut to_right, room: &mut to_room};
        let mut four = grains.each_mut();
        render(&mut four, &windows, &[[1.0; BLOCK + 4]], left, right, stereo, BLOCK, RATE, &mut bus);
        for (target, part) in sound.iter_mut().zip([to_left, to_right, to_room]) {target.extend(part)}
    }
    assert!(!grains[1].active);
    sound
}

fn tone(frames: usize) -> Vec<i16> {(0..frames).map(|index| ((index as f32 * 0.05).sin() * 20000.0) as i16).collect()}

#[test]
fn both_formats_sound_alike() {
    // short enough to run over its end
    let short = tone(700);
    let float: Vec<f32> = short.iter().map(|&value| value as f32 / 32768.0).collect();
    let quiet: Vec<f32> = float.iter().map(|value| value * 0.5).collect();
    let loud: Vec<f32> = float.iter().map(|value| value * 1.5).collect();
    let expected = play(start(), &float, &float, false, 2048);
    assert!(expected[0].iter().any(|value| value.abs() > 0.05));
    for sound in [play(start(), &short, &short, false, 2048), play(start(), &quiet, &loud, true, 2048)] {
        for (sound, expected) in sound.iter().flatten().zip(expected.iter().flatten()) {assert!((sound - expected).abs() < 1.0e-6)}
    }
}

#[test]
fn a_grain_sounds_for_its_length() {
    let sample = vec![0.5f32; 4000];
    for (length, reverse) in [(1.5, false), (48.0, false), (333.3, true), (1000.0, false)] {
        let increment = if reverse {-1.0} else {1.0};
        let [left, right, room] = play(Start {length, increment, shape: 0.5, ..start()}, &sample, &sample, false, 1088);
        // it starts five frames late
        let end = 5 + length.ceil() as usize;
        for sound in [&left, &right, &room] {
            assert!(sound[..5].iter().chain(&sound[end..]).all(|&value| value == 0.0));
            assert!(sound.iter().all(|value| value.is_finite()));
        }
        if length > 40.0 {assert!(left[5..end].iter().any(|&value| value != 0.0))}
    }
}

#[test]
fn extreme_pitches_stay_inside_the_sample() {
    let sample = tone(4);
    for semitones in [-96.0, 0.0, 60.0, 160.0] {
        for increment in [-4.0, 4.0] {
            let sound = play(Start {semitones, increment, position: 3.99, ..start()}, &sample, &sample, false, 1088);
            assert!(sound.iter().flatten().all(|value| value.is_finite()));
        }
    }
}

#[test]
fn windows_meet_their_formulas() {
    let windows = windows();
    for step in 0..5000 {
        let phase = step as f64 / 5000.0;
        let at = phase as f32 * Windows::SCALE;
        let row = windows.pair(0)[at as usize];
        let (gauss, hann) = (row[0] + row[2] * at.fract(), row[1] + row[3] * at.fract());
        assert!((gauss as f64 - (-0.5 * ((phase - 0.5) / 0.16f64).powi(2)).exp()).abs() < 3.0e-6);
        assert!((hann as f64 - (0.5 - 0.5 * (std::f64::consts::TAU * phase).cos())).abs() < 3.0e-6);
    }
    assert_eq!(COUNT, 44);
}
