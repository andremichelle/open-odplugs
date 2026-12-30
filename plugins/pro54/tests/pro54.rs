//! What is easy to break: who gets a voice, events between two samples, unison, hold, and every preset it ships.
use opendaw_pro54::engine::Engine;
use opendaw_pro54::params::*;

const SAMPLE_RATE: f32 = 48000.0;
const FRAMES: usize = 128;

type Values = [f32; COUNT];

struct Synth {
    engine: Box<Engine>,
    _memory: Vec<f32>
}

impl Synth {
    fn new(values: &Values) -> Self {
        // SAFETY: `init` is what the device calls on zeroed memory too
        let mut engine: Box<Engine> = unsafe { Box::new_zeroed().assume_init() };
        let mut memory = vec![0.0f32; Engine::memory(SAMPLE_RATE) / 4];
        unsafe { engine.init(SAMPLE_RATE, memory.as_mut_ptr()) }
        let mut synth = Self {engine, _memory: memory};
        synth.load(values);
        synth
    }
    fn load(&mut self, values: &Values) {for (index, &value) in values.iter().enumerate() {self.engine.set(index, value)}}
    fn on(&mut self, id: u32, pitch: i32) {self.engine.note_on(id, pitch, 0.0, 0.8)}
    /// Renders blocks in pieces of `piece` frames.
    fn render(&mut self, blocks: usize, piece: usize) -> Vec<f32> {
        let mut output = vec![];
        for _ in 0..blocks {
            let (mut left, mut right) = ([0.0; FRAMES], [0.0; FRAMES]);
            for (left, right) in left.chunks_mut(piece).zip(right.chunks_mut(piece)) {self.engine.render(left, right, None)}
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

fn between<'a>(text: &'a str, start: &str, end: char) -> Option<&'a str> {text.split_once(start)?.1.split(end).next()}

/// The value of a field as the engine gets it.
fn plain(index: usize, text: &str) -> f32 {
    match (text, MAPPINGS[index]) {
        ("true", _) => 1.0,
        ("false", _) => 0.0,
        (number, Mapping::Unit(min, max)) => (number.parse::<f32>().unwrap() / min).ln() / (max / min).ln(),
        (number, _) => number.parse().unwrap()
    }
}

/// The names and defaults of schema.json, which has a line for each field.
fn fields() -> (Vec<String>, Values) {
    let schema = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/schema.json")).unwrap();
    let (mut names, mut values) = (vec![String::new(); COUNT], [0.0; COUNT]);
    for line in schema.lines() {
        let Some(key) = line.trim().strip_prefix('"').and_then(|line| line.split('"').next()?.parse::<usize>().ok()) else {continue};
        let Some(index) = key.checked_sub(FIRST_KEY as usize).filter(|&index| index < COUNT) else {continue};
        names[index] = between(line, "\"name\": \"", '"').unwrap().to_string();
        values[index] = plain(index, between(line, "\"value\": ", ',').unwrap().trim_end_matches('}'));
    }
    (names, values)
}

fn defaults() -> Values {fields().1}

fn with(changes: &[(usize, f32)]) -> Values {
    let mut values = defaults();
    for &(index, value) in changes {values[index] = value}
    values
}

fn presets() -> Vec<(String, Values)> {
    let (names, defaults) = fields();
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/presets.json")).unwrap();
    file.lines().filter(|line| line.starts_with("{\"name\"")).map(|line| {
        let mut values = defaults;
        for entry in between(line, "\"values\":{", '}').unwrap().split(',').filter(|entry| !entry.is_empty()) {
            let (name, value) = entry.split_once(':').unwrap();
            let index = names.iter().position(|other| other == name.trim_matches('"')).unwrap();
            values[index] = plain(index, value);
        }
        (between(line, "\"name\":\"", '"').unwrap().to_string(), values)
    }).collect()
}

/// Calls `test` for all presets on as many threads as there are cores.
fn each_preset(step: usize, test: impl Fn(&str, &Values) + Sync) {
    let presets: Vec<_> = presets().into_iter().step_by(step).collect();
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get());
    std::thread::scope(|scope| for part in presets.chunks(presets.len().div_ceil(threads)) {
        let test = &test;
        scope.spawn(move || for (name, values) in part {test(name, values)});
    });
}

/// As good as silent in the original too on these keys, some of them only with the new filters.
const QUIET: [&str; 9] = ["Sine Kik", "Bassdrum Five", "Diaphnous", "Electric Drums", "SpaceInvader", "Glassbell", "SubTone", "Space FX1", "Atonal Sculpture"];

#[test]
fn every_preset_sounds_and_ends_with_every_filter() {
    assert_eq!(presets().len(), 512);
    each_preset(1, |name, values| for version in 0..3 {
        let mut values = *values;
        values[FILTER_VERSION] = version as f32;
        let mut synth = Synth::new(&values);
        for (id, pitch) in [48, 55, 60].into_iter().enumerate() {synth.on(id as u32, pitch)}
        let level = peak(&synth.render(750, FRAMES));
        assert!(level < 8.0, "{name} is too loud: {level}");
        assert!(level > 0.003 || QUIET.contains(&name), "{name} is silent with filter {version}: {level}");
        for id in 0..3 {synth.engine.note_off(id)}
        for _ in 0..90 {if synth.voices() > 0 {synth.render(375, FRAMES);}}
        assert_eq!(synth.voices(), 0, "{name} hangs");
    });
}

#[test]
fn a_block_in_pieces_sounds_the_same() {
    each_preset(5, |name, values| {
        let run = |piece: usize| {
            let mut synth = Synth::new(values);
            synth.on(0, 57);
            synth.render(200, piece)
        };
        let (whole, pieces) = (run(FRAMES), run(48));
        let difference = whole.iter().zip(&pieces).fold(0.0f32, |most, (a, b)| most.max((a - b).abs()));
        assert!(difference < 0.01 * peak(&whole).max(0.05), "{name}: {difference}");
    });
}

#[test]
fn a_note_ends_by_its_id() {
    let mut synth = Synth::new(&defaults());
    synth.on(1, 60);
    synth.on(2, 64);
    synth.render(10, FRAMES);
    assert_eq!(synth.voices(), 2);
    synth.engine.note_off(7);
    synth.render(400, FRAMES);
    assert_eq!(synth.voices(), 2);
    synth.engine.note_off(1);
    synth.render(4000, FRAMES);
    assert_eq!(synth.voices(), 1);
    synth.engine.note_off(2);
    synth.render(4000, FRAMES);
    assert_eq!(synth.voices(), 0);
}

#[test]
fn the_voices_are_a_limit() {
    for count in [1, 3, 5, 32] {
        let mut synth = Synth::new(&with(&[(VOICES, count as f32)]));
        for id in 0..40 {
            synth.on(id, 40 + id as i32);
            synth.render(2, FRAMES);
        }
        assert_eq!(synth.voices(), count);
        for id in 0..40 {synth.engine.note_off(id)}
        synth.render(4000, FRAMES);
        assert_eq!(synth.voices(), 0);
    }
}

#[test]
fn unison_plays_all_voices_and_goes_back_to_the_held_key() {
    let mut synth = Synth::new(&with(&[(UNISON, 1.0)]));
    synth.on(1, 60);
    synth.on(2, 67);
    synth.render(10, FRAMES);
    assert_eq!(synth.voices(), 5);
    synth.engine.note_off(2);
    synth.render(4000, FRAMES);
    assert_eq!(synth.voices(), 5);
    synth.engine.note_off(1);
    synth.render(4000, FRAMES);
    assert_eq!(synth.voices(), 0);
}

#[test]
fn hold_keeps_notes_until_it_is_off() {
    let mut synth = Synth::new(&defaults());
    synth.on(1, 60);
    synth.engine.set(HOLD, 1.0);
    synth.render(4, FRAMES);
    synth.engine.note_off(1);
    synth.render(4000, FRAMES);
    assert_eq!(synth.voices(), 1);
    synth.engine.set(HOLD, 0.0);
    synth.render(4000, FRAMES);
    assert_eq!(synth.voices(), 0);
}

#[test]
fn the_external_input_sounds_through_the_voices() {
    let values = with(&[(MIXER_OSC_A, 0.0), (MIXER_OSC_B, 0.0), (MIXER_NOISE, 0.0), (MIXER_EXTERNAL, 0.5), (FILTER_CUTOFF, 0.9), (AMP_SUSTAIN, 1.0), (DELAY_ON, 0.0)]);
    let input: Vec<f32> = (0..FRAMES).map(|index| (index as f32 * std::f32::consts::TAU / 64.0).sin() * 0.3).collect();
    let run = |held: bool, connected: bool| {
        let mut synth = Synth::new(&values);
        if held {synth.on(1, 60)}
        let mut output = vec![];
        for _ in 0..100 {
            let (mut left, mut right) = ([0.0; FRAMES], [0.0; FRAMES]);
            synth.engine.render(&mut left, &mut right, connected.then_some([&input[..], &input[..]]));
            output.extend(left);
        }
        peak(&output)
    };
    assert!(run(true, true) > 0.05, "{}", run(true, true));
    assert!(run(true, false) < 0.001, "{}", run(true, false));
    assert_eq!(run(false, true), 0.0);
}

#[test]
fn a_reset_ends_all_sound() {
    let mut synth = Synth::new(&with(&[(DELAY_ON, 1.0), (DELAY_WET, 0.5), (DELAY_FEEDBACK, 0.8)]));
    synth.on(1, 60);
    synth.render(100, FRAMES);
    synth.engine.silence();
    assert_eq!(peak(&synth.render(400, FRAMES)), 0.0);
}

#[test]
fn a_change_of_every_value_while_it_sounds_stays_in_bounds() {
    let presets = presets();
    let mut synth = Synth::new(&presets[0].1);
    for (index, (name, values)) in presets.iter().enumerate() {
        synth.on(index as u32, 36 + (index * 7 % 48) as i32);
        synth.load(values);
        synth.engine.set(FILTER_VERSION, (index % 3) as f32);
        let level = peak(&synth.render(12, FRAMES));
        assert!(level < 12.0, "{name}: {level}");
        synth.engine.note_off(index as u32);
    }
}
