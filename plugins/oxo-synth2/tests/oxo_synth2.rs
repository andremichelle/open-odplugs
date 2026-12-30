//! What is easy to break: who gets a voice, events between two samples, a change of the preset, and every preset it ships.
use opendaw_oxo_synth2::engine::Engine;
use opendaw_oxo_synth2::params::*;

const SAMPLE_RATE: f64 = 48000.0;
const FRAMES: usize = 128;

struct Synth {
    engine: Box<Engine>,
    _memory: Vec<u64>
}

impl Synth {
    fn new(values: &[i32]) -> Self {
        // SAFETY: `init` is what the engine calls on zeroed memory too
        let mut engine: Box<Engine> = unsafe { Box::new_zeroed().assume_init() };
        let mut memory = vec![0u64; Engine::memory(SAMPLE_RATE) / 8 + 1];
        unsafe { engine.init(SAMPLE_RATE, memory.as_mut_ptr() as *mut u8) }
        engine.set_tempo(120.0);
        let mut synth = Self {engine, _memory: memory};
        synth.load(values);
        synth
    }
    fn load(&mut self, values: &[i32]) {for (id, &value) in values.iter().enumerate() {self.engine.set(id, value)}}
    fn on(&mut self, id: u32, pitch: usize) {self.engine.note_on(id, pitch, 0.0, 0.8)}
    /// Renders blocks in pieces of `piece` frames.
    fn render(&mut self, blocks: usize, piece: usize) -> Vec<f32> {
        let mut output = vec![];
        for _ in 0..blocks {
            let (mut left, mut right) = ([0.0; FRAMES], [0.0; FRAMES]);
            for (left, right) in left.chunks_mut(piece).zip(right.chunks_mut(piece)) {self.engine.render(left, right)}
            self.engine.end_block();
            output.extend(left);
            output.extend(right);
        }
        output
    }
    fn voices(&self) -> usize {self.engine.sounding_voices()}
}

fn peak(output: &[f32]) -> f32 {output.iter().fold(0.0, |peak, value| {
    assert!(value.is_finite());
    peak.max(value.abs())
})}

fn with(changes: &[(usize, i32)]) -> Vec<i32> {
    let mut values = INIT.to_vec();
    for &(id, value) in changes {values[id] = value}
    values
}

/// The presets as they ship, read with the names of schema.json. Both files have a line for each entry.
fn presets() -> Vec<(String, Vec<i32>)> {
    let file = |name: &str| std::fs::read_to_string(format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let between = |text: &str, start: &str, end: &str| text.split_once(start).map(|(_, rest)| rest.split(end).next().unwrap().to_string());
    let schema = file("schema.json");
    let ids: std::collections::HashMap<String, usize> = schema.lines().filter_map(|line| {
        let key: usize = line.trim().strip_prefix('"')?.split('"').next()?.parse().ok()?;
        Some((between(line, "\"name\": \"", "\"")?, key.checked_sub(FIRST_KEY as usize)?))
    }).collect();
    file("presets.json").lines().filter(|line| line.starts_with("{\"name\"")).map(|line| {
        let mut values = INIT.to_vec();
        for entry in between(line, "\"values\":{", "}").unwrap().split(',').filter(|entry| !entry.is_empty()) {
            let (name, value) = entry.split_once(':').unwrap();
            let id = ids[name.trim_matches('"')];
            let value = match value {"true" => 1, "false" => 0, number => number.parse().unwrap()};
            values[id] = if id == CHORUS_TYPE {[1, 2, 4][value as usize]} else {value};
        }
        (between(line, "\"name\":\"", "\"").unwrap(), values)
    }).collect()
}

#[test]
fn every_preset_sounds_and_ends() {
    let presets = presets();
    assert_eq!(presets.len(), 186);
    for (name, values) in presets {
        let mut synth = Synth::new(&values);
        for (id, pitch) in [48, 55, 60].into_iter().enumerate() {synth.on(id as u32, pitch)}
        let level = peak(&synth.render(750, FRAMES));
        assert!(level > 0.003, "{name} is silent: {level}");
        assert!(level < 8.0, "{name} is too loud: {level}");
        for id in 0..3 {synth.engine.note_off(id)}
        // the longest release falls to its end in a minute
        for _ in 0..60 {if synth.voices() > 0 {synth.render(375, FRAMES);}}
        assert_eq!(synth.voices(), 0, "{name} hangs");
    }
}

#[test]
fn a_block_in_pieces_sounds_the_same() {
    for (name, values) in presets().into_iter().step_by(9) {
        let run = |piece: usize| {
            let mut synth = Synth::new(&values);
            synth.on(0, 57);
            synth.render(100, piece)
        };
        // compared per side and block, so the pieces do not matter
        let (whole, pieces) = (run(FRAMES), run(48));
        let difference = whole.iter().zip(&pieces).fold(0.0f32, |most, (a, b)| most.max((a - b).abs()));
        assert!(difference < 0.02 * peak(&whole).max(0.05), "{name}: {difference}");
    }
}

#[test]
fn a_note_ends_by_its_id() {
    let mut synth = Synth::new(&INIT);
    synth.on(1, 60);
    synth.on(2, 64);
    synth.render(10, FRAMES);
    assert_eq!(synth.voices(), 2);
    synth.engine.note_off(7);
    synth.render(400, FRAMES);
    assert_eq!(synth.voices(), 2);
    synth.engine.note_off(1);
    synth.render(400, FRAMES);
    assert_eq!(synth.voices(), 1);
    synth.engine.note_off(2);
    synth.render(400, FRAMES);
    assert_eq!(synth.voices(), 0);
}

#[test]
fn the_polyphony_is_a_limit() {
    let mut synth = Synth::new(&with(&[(POLYPHONY, 3)]));
    for id in 0..8 {
        synth.on(id, 50 + id as usize);
        synth.render(2, FRAMES);
    }
    synth.render(50, FRAMES);
    assert_eq!(synth.voices(), 3);
}

#[test]
fn mono_goes_back_to_the_held_key() {
    let mut synth = Synth::new(&with(&[(PLAY_MODE, 1)]));
    synth.on(1, 60);
    synth.on(2, 67);
    synth.render(10, FRAMES);
    assert_eq!(synth.voices(), 1);
    synth.engine.note_off(2);
    synth.render(400, FRAMES);
    assert_eq!(synth.voices(), 1);
    synth.engine.note_off(1);
    synth.render(400, FRAMES);
    assert_eq!(synth.voices(), 0);
}

#[test]
fn the_wheel_moves_its_destination() {
    let values = with(&[(CTRL_ASSIGN1, FILTER_FREQ as i32), (WHEEL_SPEED_SENS, 0), (CTRL_ASSIGN2, -1)]);
    let level = |wheel: i32| {
        let mut synth = Synth::new(&values);
        synth.engine.set_wheel(wheel);
        synth.on(0, 72);
        synth.render(100, FRAMES);
        let output = synth.render(100, FRAMES);
        output.iter().map(|value| value * value).sum::<f32>()
    };
    assert!(level(127) < level(0) * 0.5);
}

#[test]
fn a_change_of_the_preset_does_not_click_or_hang() {
    let presets = presets();
    let mut synth = Synth::new(&INIT);
    for (index, (name, values)) in presets.iter().enumerate() {
        synth.on(index as u32, 60);
        synth.render(8, FRAMES);
        synth.load(values);
        assert!(peak(&synth.render(8, FRAMES)) < 8.0, "{name}");
        synth.engine.note_off(index as u32);
    }
    synth.load(&INIT);
    synth.render(2000, FRAMES);
    assert_eq!(synth.voices(), 0);
    assert!(peak(&synth.render(8, FRAMES)) < 1.0e-3);
}

#[test]
fn silence_ends_everything() {
    let mut synth = Synth::new(&with(&[(DELAY_ON, 1), (CHORUS_ON, 1)]));
    synth.on(0, 60);
    synth.render(100, FRAMES);
    synth.engine.silence();
    assert_eq!(synth.voices(), 0);
    assert_eq!(peak(&synth.render(400, FRAMES)), 0.0);
}
