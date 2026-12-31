use opendaw_synthkit::engine::{Engine, POLYPHONY};
use opendaw_synthkit::spec::*;
use abi::Table;

const RATE: f32 = 48000.0;
struct Rig {engine: Box<Engine>, modules: Vec<[u32; 10]>, cables: Vec<[u32; 4]>, links: Vec<[u32; 4]>}

fn leak<const N: usize>(rows: &[[u32; N]]) -> Table {
    Table::from_words(Box::leak(rows.iter().flatten().copied().collect::<Vec<u32>>().into_boxed_slice()), N as u32)
}

impl Rig {
    fn new() -> Self {
        // zeroed as the engine gives it, never on the stack
        let mut engine: Box<Engine> = unsafe {
            let layout = std::alloc::Layout::new::<Engine>();
            Box::from_raw(std::alloc::alloc_zeroed(layout) as *mut Engine)
        };
        engine.init(RATE);
        let mut rig = Self {engine, modules: vec![], cables: vec![], links: vec![]};
        rig.add(KEYS, &[]);
        rig.add(OUT, &[(0, 0.0)]);
        rig
    }
    fn add(&mut self, kind: usize, knobs: &[(usize, f32)]) -> usize {
        let number = self.modules.len();
        let mut row = [abi::TABLE_NONE; 10];
        row[0] = 100 + number as u32;
        row[1] = kind as u32;
        for (knob, spec) in SPEC[kind].iter().enumerate() {
            if spec.max == 0.0 && spec.min == 0.0 {continue}
            let value = knobs.iter().find(|(at, _)| *at == knob).map_or(spec.value, |(_, value)| *value);
            row[2 + knob] = if matches!(spec.scale, Scale::Linear | Scale::Exponential) {value.to_bits()} else {value as i32 as u32};
        }
        self.modules.push(row);
        number
    }
    fn wire(&mut self, source: usize, output: u32, target: usize, input: u32) {
        self.cables.push([100 + source as u32, 20 + output, 100 + target as u32, 10 + input]);
    }
    fn send(&mut self) {
        self.engine.rewire(&leak(&self.modules), &leak(&self.cables), &leak(&self.links));
    }
    fn play(&mut self, seconds: f32) -> Vec<f32> {
        let mut out = vec![];
        for _ in 0..(seconds * RATE / 128.0) as usize {
            let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
            self.engine.render(&mut left, &mut right, 120.0, 0.0);
            assert!(left.iter().chain(&right).all(|value| value.is_finite()));
            out.extend(left);
        }
        out
    }
}
fn peak(signal: &[f32]) -> f32 {signal.iter().fold(0.0, |peak, value| peak.max(value.abs()))}
fn hertz(signal: &[f32]) -> f32 {
    let ups: Vec<f32> = signal.windows(2).enumerate().filter(|(_, pair)| pair[0] <= 0.0 && pair[1] > 0.0)
        .map(|(at, pair)| at as f32 - pair[0] / (pair[1] - pair[0])).collect();
    (ups.len() - 1) as f32 * RATE / (ups[ups.len() - 1] - ups[0])
}
fn basic() -> Rig {
    let mut rig = Rig::new();
    let (osc, env, amp) = (rig.add(OSCILLATOR, &[]), rig.add(ENVELOPE, &[(0, 1.0), (2, 1.0), (3, 50.0)]), rig.add(AMP, &[]));
    rig.wire(osc, 0, amp, 0); rig.wire(env, 0, amp, 1); rig.wire(amp, 0, 1, 0);
    rig.send();
    rig
}

#[test] fn plays_the_note_in_tune_and_ends() {
    let mut rig = basic();
    rig.engine.note_on(1, 69.0, 1.0);
    let sound = rig.play(1.0);
    assert!((hertz(&sound[4800..]) - 440.0).abs() < 0.2, "{}", hertz(&sound[4800..]));
    rig.engine.note_off(1);
    rig.play(0.5);
    assert_eq!(rig.engine.active(), 0);
    assert_eq!(peak(&rig.play(0.1)), 0.0);
}
#[test] fn numbers_are_semitones() {
    let mut rig = basic();
    let (seven, add) = (rig.add(VALUE, &[(0, 7.0)]), rig.add(ADD, &[]));
    rig.wire(0, 0, add, 0); rig.wire(seven, 0, add, 1); rig.wire(add, 0, 2, 0);
    rig.send();
    rig.engine.note_on(1, 60.0, 1.0);
    let sound = rig.play(1.0);
    assert!((hertz(&sound[4800..]) - 391.995).abs() < 0.2);
}
#[test] fn a_patch_without_an_envelope_does_not_hang() {
    let mut rig = Rig::new();
    let osc = rig.add(OSCILLATOR, &[]);
    rig.wire(osc, 2, 1, 0);
    rig.send();
    rig.engine.note_on(1, 60.0, 1.0);
    assert!(peak(&rig.play(0.2)) > 0.5);
    rig.engine.note_off(1);
    rig.play(0.05);
    assert_eq!(rig.engine.active(), 0);
}
#[test] fn an_envelope_an_lfo_keeps_open_does_not_hang() {
    let mut rig = Rig::new();
    let (osc, lfo, env, amp) = (rig.add(OSCILLATOR, &[]), rig.add(LFO, &[(0, 3.0), (1, 8.0)]), rig.add(ENVELOPE, &[(3, 20000.0)]), rig.add(AMP, &[]));
    rig.wire(lfo, 0, env, 0); rig.wire(osc, 2, amp, 0); rig.wire(env, 0, amp, 1); rig.wire(amp, 0, 1, 0);
    rig.send();
    rig.engine.note_on(1, 60.0, 1.0);
    rig.play(0.5);
    rig.engine.note_off(1);
    rig.play(1.0);
    assert_eq!(rig.engine.active(), 0);
}
#[test] fn loops_stay_finite() {
    let mut rig = basic();
    let (filter, mixer, shaper) = (rig.add(FILTER, &[(1, 1.0), (4, 1.0)]), rig.add(MIXER, &[(0, 1.0), (1, 1.0)]), rig.add(SHAPER, &[(1, 36.0)]));
    rig.wire(2, 2, mixer, 0); rig.wire(shaper, 0, mixer, 1); rig.wire(mixer, 0, filter, 0); rig.wire(filter, 0, shaper, 0);
    rig.wire(filter, 0, filter, 1); rig.wire(shaper, 0, 2, 1); rig.wire(filter, 0, 1, 0);
    let grow = rig.add(AMP, &[(0, 12.0)]);
    rig.wire(grow, 0, grow, 0); rig.wire(2, 0, grow, 0); rig.wire(grow, 0, filter, 0);
    rig.send();
    for note in 0..8 {rig.engine.note_on(note, 30.0 + note as f32 * 9.0, 1.0)}
    rig.play(2.0);
}
#[test] fn the_filter_rings_by_itself_in_tune() {
    let mut rig = Rig::new();
    let (noise, filter) = (rig.add(NOISE, &[]), rig.add(FILTER, &[(0, 261.6256), (1, 1.0), (3, 1.0), (5, 0.0)]));
    let (env, amp) = (rig.add(ENVELOPE, &[(0, 0.5), (1, 5.0), (2, 0.0)]), rig.add(AMP, &[]));
    rig.wire(noise, 0, amp, 0); rig.wire(env, 0, amp, 1); rig.wire(amp, 0, filter, 0); rig.wire(filter, 0, 1, 0);
    rig.send();
    rig.engine.note_on(1, 72.0, 1.0);
    let sound = rig.play(3.0);
    let late = &sound[96000..];
    assert!(peak(late) > 0.1 && peak(late) < 4.0, "level {}", peak(late));
    assert!((hertz(late) / 523.25 - 1.0).abs() < 0.02, "{}", hertz(late));
}
#[test] fn voices_are_limited_and_mono_returns_to_the_key_before() {
    let mut rig = basic();
    rig.engine.limit = 4;
    for note in 0..12 {rig.engine.note_on(note, 50.0 + note as f32, 1.0); rig.play(0.02);}
    assert!(rig.engine.active() <= 5, "{}", rig.engine.active());
    rig.engine.all_off();
    rig.play(0.1);
    rig.engine.limit = 1;
    rig.engine.note_on(20, 57.0, 1.0); rig.play(0.1);
    rig.engine.note_on(21, 69.0, 1.0);
    assert!((hertz(&rig.play(0.5)[2400..]) - 440.0).abs() < 1.0);
    rig.engine.note_off(21);
    assert!((hertz(&rig.play(0.5)[2400..]) - 220.0).abs() < 1.0);
    rig.engine.note_off(20);
    rig.play(0.3);
    assert_eq!(rig.engine.active(), 0);
}
#[test] fn a_module_keeps_its_state_when_another_one_leaves() {
    let mut rig = basic();
    let extra = rig.add(LFO, &[]);
    rig.send();
    rig.engine.note_on(1, 69.0, 1.0);
    rig.play(0.5);
    // rows come in another order and one is gone, the numbers stay
    rig.modules.remove(extra);
    rig.modules.reverse();
    rig.send();
    let sound = rig.play(0.2);
    let step = sound.windows(2).fold(0.0f32, |most, pair| most.max((pair[1] - pair[0]).abs()));
    assert!(step < 0.06, "{step}");
}
#[test] fn cables_to_modules_that_are_not_there_are_ignored() {
    let mut rig = basic();
    rig.wire(60, 0, 1, 0); rig.wire(2, 0, 61, 0);
    rig.cables.push([abi::TABLE_NONE; 4]);
    rig.send();
    rig.engine.note_on(1, 69.0, 1.0);
    assert!(peak(&rig.play(0.2)) > 0.5);
}
#[test] fn a_macro_moves_a_knob_and_stays_in_range() {
    let mut rig = basic();
    rig.links.push([104, 30, 3, (-1.0f32).to_bits()]);
    rig.send();
    rig.engine.note_on(1, 69.0, 1.0);
    let before = peak(&rig.play(0.2)[4800..]);
    rig.engine.set_macro(3, 1.0);
    let after = peak(&rig.play(0.2)[4800..]);
    assert!(before > 0.9 && after < 0.002, "{before} {after}");
}
#[test] fn two_cables_on_one_slot_add() {
    let mut rig = Rig::new();
    let (one, two) = (rig.add(VALUE, &[(0, 0.25)]), rig.add(VALUE, &[(0, 0.5)]));
    rig.wire(one, 0, 1, 0); rig.wire(two, 0, 1, 0);
    rig.send();
    rig.engine.note_on(1, 60.0, 1.0);
    assert!((peak(&rig.play(0.1)) - 0.75).abs() < 1e-3);
}
#[test] fn changing_the_wiring_makes_no_click() {
    let step = |sound: &[f32]| sound.windows(2).fold(0.0f32, |most, pair| most.max((pair[1] - pair[0]).abs()));
    let mut rig = basic();
    rig.engine.note_on(1, 45.0, 1.0);
    let calm = step(&rig.play(0.5));
    // the amp's cable goes and comes, another oscillator joins
    let cable = rig.cables.remove(0);
    rig.send();
    let gone = rig.play(0.1);
    assert!(step(&gone) < calm * 2.0, "{} against {calm}", step(&gone));
    assert!(peak(&gone[4000..]) < 1.0e-4);
    rig.cables.push(cable);
    rig.send();
    let back = rig.play(0.1);
    assert!(step(&back) < calm * 2.0, "{}", step(&back));
    assert!(peak(&back) > 0.5);
    // a module that is not wired changes nothing at all
    let mut other = basic();
    other.engine.note_on(1, 45.0, 1.0);
    other.play(0.5);
    let mut same = basic();
    same.engine.note_on(1, 45.0, 1.0);
    same.play(0.5);
    same.add(LFO, &[]);
    same.send();
    assert_eq!(other.play(0.1), same.play(0.1));
}
#[test] fn a_new_box_in_the_place_of_another_starts_fresh() {
    let mut rig = basic();
    rig.engine.note_on(1, 69.0, 1.0);
    rig.play(0.5);
    // the envelope is replaced by another one of the same kind, as a preset does
    rig.modules[3][0] = 900;
    for cable in &mut rig.cables {if cable[0] == 103 {cable[0] = 900}}
    rig.send();
    let sound = rig.play(0.3);
    assert!(peak(&sound[4800..]) > 0.9, "its attack runs while the key is down");
}
/// The part of the sound that is no harmonic of the note, in decibels below all of it.
fn dirt(output: u32, kind: usize, note: f32) -> f32 {
    let mut rig = Rig::new();
    let osc = rig.add(kind, &[]);
    rig.wire(osc, output, 1, 0);
    rig.send();
    rig.engine.note_on(1, note, 1.0);
    rig.play(0.1);
    let sound = &rig.play(0.35)[..16384];
    let hertz = 440.0 * ((note - 69.0) / 12.0).exp2();
    let window = |at: usize| {
        let x = at as f64 / 16384.0 * std::f64::consts::TAU;
        0.35875 - 0.48829 * x.cos() + 0.14128 * (2.0 * x).cos() - 0.01168 * (3.0 * x).cos()
    };
    // power below 15 kHz, where it can be heard
    let (mut clean, mut other) = (0.0, 0.0);
    for bin in 8..5120 {
        let angle = bin as f64 / 16384.0 * std::f64::consts::TAU;
        let (mut re, mut im) = (0.0, 0.0);
        for (at, value) in sound.iter().enumerate() {
            let value = *value as f64 * window(at);
            re += value * (angle * at as f64).cos();
            im += value * (angle * at as f64).sin();
        }
        let power = re * re + im * im;
        let place = bin as f64 * 48000.0 / 16384.0 / hertz as f64;
        if (place - place.round()).abs() * hertz as f64 / (48000.0 / 16384.0) <= 5.0 {clean += power} else {other += power}
    }
    (10.0 * (other / clean).log10()) as f32
}
#[test] fn oscillators_have_little_aliasing() {
    let results: Vec<(u32, f32)> = std::thread::scope(|scope| (0..4).map(|output| scope.spawn(move || (output, dirt(output, OSCILLATOR, 91.0))))
        .collect::<Vec<_>>().into_iter().map(|thread| thread.join().unwrap()).collect());
    println!("G6, not harmonic: {results:?} dB");
    for (output, level) in results {assert!(level < [-80.0, -55.0, -28.0, -28.0][output as usize], "output {output}: {level} dB")}
}
#[test] fn the_song_with_sixteen_big_voices_is_cheap_enough() {
    let mut rig = Rig::new();
    rig.engine.limit = POLYPHONY;
    let mut mixers = vec![];
    // SH-101 like, twice: 2 x (2 oscillators, sub, noise, mixer, filter, 2 envelopes, lfo, amp, glide)
    for _ in 0..2 {
        let glide = rig.add(GLIDE, &[]);
        let (a, b, saw) = (rig.add(OSCILLATOR, &[]), rig.add(OSCILLATOR, &[(0, -1.0)]), rig.add(SUPERSAW, &[]));
        let (noise, mixer, filter) = (rig.add(NOISE, &[]), rig.add(MIXER, &[]), rig.add(FILTER, &[]));
        let (e1, e2, lfo, amp) = (rig.add(ENVELOPE, &[]), rig.add(ENVELOPE, &[(2, 1.0)]), rig.add(LFO, &[]), rig.add(AMP, &[]));
        rig.wire(0, 0, glide, 0);
        for osc in [a, b, saw] {rig.wire(glide, 0, osc, 0)}
        rig.wire(lfo, 0, a, 2); rig.wire(b, 3, a, 3);
        for (input, source) in [(0, a), (1, b), (2, saw), (3, noise)] {rig.wire(source, 0, mixer, input)}
        rig.wire(mixer, 0, filter, 0); rig.wire(e1, 0, filter, 1); rig.wire(filter, 0, amp, 0); rig.wire(e2, 0, amp, 1);
        mixers.push(amp);
    }
    for amp in mixers {rig.wire(amp, 0, 1, 0)}
    rig.send();
    for note in 0..16 {rig.engine.note_on(note, 40.0 + note as f32 * 3.0, 1.0)}
    let start = std::time::Instant::now();
    let sound = rig.play(4.0);
    let share = start.elapsed().as_secs_f32() / 4.0;
    println!("{} modules, 16 voices: {:.1} % of real time, peak {}", rig.modules.len(), share * 100.0, peak(&sound));
    assert!(share < 0.5);
}

#[test] fn every_octave_and_semitone_tunes_the_oscillator() {
    for (knob, steps, span) in [(0, 12.0, 4), (1, 1.0, 12)] {
        for value in -span..=span {
            let mut rig = basic();
            rig.modules[2][2 + knob] = value as u32;
            rig.send();
            rig.engine.note_on(1, 69.0, 1.0);
            let (found, wanted) = (hertz(&rig.play(1.0)[4800..]), 440.0 * (value as f32 * steps / 12.0).exp2());
            assert!((found / wanted - 1.0).abs() < 0.002, "knob {knob} at {value}: {found} Hz, not {wanted}");
        }
    }
}

#[test] fn an_lfo_and_an_envelope_tell_where_they_are() {
    let mut rig = basic();
    rig.modules[3] = {rig.add(ENVELOPE, &[(0, 100.0), (1, 100.0), (2, 0.5), (3, 100.0)]); let mut row = rig.modules.pop().unwrap(); row[0] = 103; row};
    let lfo = rig.add(LFO, &[(1, 2.0), (5, 1.0)]);
    rig.send();
    rig.engine.shown = true;
    let places = |rig: &Rig| {
        let (mut values, mut waves) = (vec![0.0; 64 * 4], vec![0.0; 64 * opendaw_synthkit::engine::WAVE]);
        rig.engine.show(&mut values, &mut waves);
        [values[3 * 4 + 1], values[3 * 4 + 2], values[lfo * 4 + 1]]
    };
    rig.play(0.1); // the knobs glide
    rig.engine.note_on(1, 69.0, 1.0);
    rig.play(0.05);
    let [stage, playing, phase] = places(&rig);
    assert_eq!([stage, playing], [2.0, 1.0]);
    assert!((phase - 0.1).abs() < 0.01, "{phase}");
    rig.play(0.2);
    let [stage, _, phase] = places(&rig);
    assert_eq!(stage, 1.0);
    assert!((phase - 0.5).abs() < 0.01, "{phase}");
    rig.engine.note_off(1);
    rig.play(0.02);
    assert_eq!(places(&rig)[..2], [0.0, 1.0]);
    rig.play(0.5);
    assert_eq!(places(&rig)[1], 0.0);
}
