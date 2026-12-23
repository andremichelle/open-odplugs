use abi::{Block, BlockFlags, EventRecord, Instrument, ParamValue, EVENT_CHOKE, EVENT_NOTE_OFF, EVENT_NOTE_ON};
use opendaw_coopiano::{Coopiano, State};
use std::sync::{Mutex, MutexGuard};

const FRAMES: usize = 128;

// answers at once, as in an offline render, where the host waits for every job
fn worker(_worker: u32, method: &str, input: &[&[u8]], output: &mut [u8]) -> i32 {
    let input = input.concat();
    match method {
        "part" => piano_worker::model_part(&input, output),
        "filters" => piano_worker::resampler_filters(&input, output),
        "strikes" => piano_worker::solve_strikes(&input, output),
        _ => -2
    }
}

// the native jobs of all test threads share 256 slots, so the pianos play one after the other
static STAGE: Mutex<()> = Mutex::new(());

struct Piano {
    memory: Vec<u64>,
    _stage: MutexGuard<'static, ()>
}

impl Piano {
    fn new(sample_rate: f32) -> Self {
        let stage = STAGE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        abi::set_native_job_runner(worker);
        let bytes = Coopiano::state_size(sample_rate) as usize;
        assert!(bytes < 32 << 20, "{bytes}");
        let mut piano = Self {memory: vec![0; bytes.div_ceil(8)], _stage: stage};
        Coopiano::init(piano.state(), sample_rate);
        piano
    }

    fn state(&mut self) -> &mut State {unsafe { &mut *self.memory.as_mut_ptr().cast::<State>() }}

    fn event(&mut self, kind: u32, id: u32, pitch: u32, velocity: f32) {
        let event = EventRecord {position: 0.0, offset: 0, kind, id, pitch, velocity, cent: 0.0, duration: 0.0};
        Coopiano::handle_event(self.state(), &event);
    }

    fn on(&mut self, id: u32, pitch: u32, velocity: f32) {self.event(EVENT_NOTE_ON, id, pitch, velocity)}
    fn off(&mut self, id: u32) {self.event(EVENT_NOTE_OFF, id, 0, 0.0)}

    fn set(&mut self, key: u16, value: f32) {
        let id = abi::native_parameter_id(&[key]);
        Coopiano::parameter_changed(self.state(), id, ParamValue::from_wire(abi::PARAM_KIND_FLOAT, value, 0.0));
    }

    fn part(&mut self, frames: usize) -> [Vec<f32>; 2] {
        let mut output = [vec![0.0; frames], vec![0.0; frames]];
        let [left, right] = &mut output;
        let block = Block {index: 0, flags: BlockFlags(0), p0: 0.0, p1: 0.0, anchor: 0.0, anchor_frame: 0, s0: 0, s1: frames as u32, bpm: 120.0};
        Coopiano::process_audio(self.state(), [left, right], &block);
        output
    }

    fn play(&mut self, blocks: usize) -> Vec<f32> {
        (0..blocks).flat_map(|_| self.part(FRAMES)[0].clone()).collect()
    }
}

fn level(samples: &[f32]) -> f32 {
    assert!(samples.iter().all(|sample| sample.abs() <= 1.1));
    (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
fn a_note_before_the_first_block_sounds_in_time() {
    let mut piano = Piano::new(48_000.0);
    piano.on(1, 60, 0.8);
    let sound = piano.play(100);
    let first = sound.iter().position(|sample| sample.abs() > 1e-3).unwrap();
    assert!(first < 512, "{first}");
    assert!(level(&sound) > 0.01);
}

#[test]
fn every_rate_plays_the_same_pitch_and_level() {
    let render = |rate: f32| {
        let mut piano = Piano::new(rate);
        piano.on(1, 69, 0.8);
        let sound = piano.play((rate / FRAMES as f32) as usize);
        let half = &sound[sound.len() / 2..];
        let crossings = half.windows(2).filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0).count() as f32 / half.len() as f32 * rate;
        (level(&sound), crossings)
    };
    let (reference, pitch) = render(44_100.0);
    for rate in [22_050.0, 32_000.0, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let (level, crossings) = render(rate);
        assert!((level / reference - 1.0).abs() < 0.03, "{rate}: {level} {reference}");
        assert!((crossings / pitch - 1.0).abs() < 0.03, "{rate}: {crossings} {pitch}");
    }
}

#[test]
fn a_block_split_by_events_sounds_like_a_whole_one() {
    let render = |parts: &[usize]| {
        let mut piano = Piano::new(48_000.0);
        piano.on(1, 45, 0.7);
        piano.play(4);
        (0..200).flat_map(|_| parts.iter().flat_map(|frames| piano.part(*frames)[1].clone()).collect::<Vec<_>>()).collect::<Vec<f32>>()
    };
    let whole = render(&[FRAMES]);
    let difference: Vec<f32> = whole.iter().zip(render(&[1, 60, 3, 64])).map(|(a, b)| a - b).collect();
    assert!(level(&difference) < 1e-5 * level(&whole).max(0.01), "{}", level(&difference));
}

#[test]
fn a_released_key_is_damped_and_the_pedal_holds_it() {
    let render = |pedal: f32| {
        let mut piano = Piano::new(48_000.0);
        piano.set(12, pedal);
        piano.on(1, 48, 0.8);
        piano.play(100);
        piano.off(1);
        piano.play(400);
        level(&piano.play(50))
    };
    let (up, half, down) = (render(0.0), render(0.45), render(1.0));
    assert!(up < 0.1 * down, "{up} {down}");
    assert!(up < half && half < down, "{up} {half} {down}");
}

#[test]
fn notes_end_and_leave_silence() {
    let mut piano = Piano::new(48_000.0);
    for (id, pitch) in [0, 21, 60, 108, 127].into_iter().enumerate() {piano.on(id as u32, pitch, 1.0)}
    assert!(level(&piano.play(50)) > 0.01);
    for id in 0..5 {piano.off(id)}
    piano.play(48_000 * 12 / FRAMES);
    assert_eq!(level(&piano.play(10)), 0.0);
    piano.on(9, 60, 0.5);
    assert!(level(&piano.play(50)) > 0.001);
}

#[test]
fn a_note_off_only_ends_its_own_note() {
    let mut piano = Piano::new(48_000.0);
    piano.on(1, 40, 0.8);
    piano.play(20);
    piano.on(2, 43, 0.8);
    piano.off(99);
    piano.off(1);
    piano.play(400);
    assert!(level(&piano.play(50)) > 0.003);
}

#[test]
fn choke_and_reset_silence_everything() {
    let mut piano = Piano::new(48_000.0);
    piano.set(11, 0.0);
    piano.set(12, 1.0);
    for id in 0..6 {piano.on(id, 40 + 5 * id, 0.9)}
    let loud = level(&piano.play(50));
    piano.event(EVENT_CHOKE, 0, 0, 0.0);
    piano.play(900);
    assert!(level(&piano.play(50)) < 0.05 * loud);
    piano.on(7, 60, 0.9);
    piano.play(20);
    Coopiano::reset(piano.state());
    assert_eq!(level(&piano.play(50)), 0.0);
}

#[test]
fn volume_and_reverb_do_what_they_say() {
    let render = |volume: f32, reverb: f32| {
        let mut piano = Piano::new(48_000.0);
        piano.set(10, volume);
        piano.set(11, reverb);
        piano.on(1, 64, 0.6);
        let note = level(&piano.play(40));
        piano.off(1);
        piano.play(150);
        (note, level(&piano.play(100)))
    };
    let (normal, dry) = render(0.0, 0.0);
    assert!((render(-12.0, 0.0).0 / normal - 0.251).abs() < 0.005);
    assert!(render(0.0, 1.0).1 > 2.0 * dry);
}

#[test]
fn more_notes_than_voices_stay_finite() {
    let mut piano = Piano::new(48_000.0);
    piano.set(10, 12.0);
    piano.set(12, 1.0);
    for id in 0..400u32 {
        piano.on(id, 21 + id * 7 % 88, 1.0);
        if id % 3 == 0 {piano.off(id)}
        level(&piano.play(4));
    }
    let loud = level(&piano.play(50));
    assert!(loud > 0.05, "{loud}");
}

#[test]
fn the_same_notes_give_the_same_sound() {
    fn render() -> Vec<f32> {
        let mut piano = Piano::new(48_000.0);
        for id in 0..8 {
            piano.on(id, 50 + id, 0.3 + 0.05 * id as f32);
            piano.play(3);
        }
        piano.play(200)
    }
    let fresh = || std::thread::spawn(render).join().unwrap(); // with a worker of its own
    assert!(fresh() == fresh());
}

#[test]
fn every_note_gets_its_exact_velocity() {
    let mut piano = Piano::new(48_000.0);
    let mut levels = vec![];
    for velocity in 60..=70 {
        piano.on(velocity, 60, velocity as f32 / 127.0);
        levels.push(level(&piano.play(60)));
        Coopiano::reset(piano.state());
    }
    assert!(levels.windows(2).all(|pair| pair[0] != pair[1]), "{levels:?}");
}
