#![cfg_attr(target_family = "wasm", no_std)]
//! Surge XT as an odPlug. The synthesizer is the original's own C++ engine (engine/), linked into this module. This crate binds every
//! field of the device, hands their values over by index and renders in the engine's blocks of 32 frames.

use abi::{Block, EventRecord, FieldValue, Instrument, Job, JobStatus, ParamValue};

const FRAMES: usize = 32;
const FIELDS: usize = 1536;
const SAMPLES: usize = 32;
/// What is copied of a table in one block.
const PART: usize = 64 << 10;
/// The memory of the engine: 128 voices and 16 effects at their largest, with six big wavetables.
const HEAP: usize = 64 << 20;

#[repr(C)]
pub struct Synth {_private: [u8; 0]}

/// The wavetables of the original and of its patches, made by engine/tools/convert.cpp.
#[repr(C, align(16))]
struct Aligned<Bytes: ?Sized>(Bytes);
static LIBRARY: &Aligned<[u8]> = &Aligned(*include_bytes!("../engine/data/library.bin"));

extern "C" {
    fn surge_library(data: *const u8, size: usize);
    fn surge_create(memory: *mut u8, size: usize, rate: f32) -> *mut Synth;
    fn surge_field(index: i32, kind: *mut i32, keys: *mut u16) -> i32;
    fn surge_parameter(synth: *mut Synth, index: i32, kind: i32, value: f32, modulation: f32);
    fn surge_number(synth: *mut Synth, index: i32, value: f32);
    fn surge_text(synth: *mut Synth, index: i32, text: *const u8, length: usize);
    fn surge_sample(synth: *mut Synth, index: i32, data: *const u8, sixteen: i32, frames: i32, channels: i32, rate: f32);
    fn surge_question(synth: *mut Synth, text: *mut *const u8) -> usize;
    fn surge_answer(synth: *mut Synth, data: *const u8, size: usize);
    fn surge_note_on(synth: *mut Synth, id: i32, key: i32, velocity: f32, cent: f32);
    fn surge_note_off(synth: *mut Synth, id: i32);
    fn surge_choke(synth: *mut Synth);
    fn surge_reset(synth: *mut Synth);
    fn surge_transport(synth: *mut Synth, quarters: f64, tempo: f32, playing: i32, jumped: i32);
    fn surge_tune(synth: *mut Synth, frequency: f32);
    fn surge_render(synth: *mut Synth, input: *const f32, output: *mut f32, meter: *mut f32);
    fn surge_peak(synth: *mut Synth) -> usize;
    #[cfg(target_family = "wasm")]
    fn __wasm_call_ctors();
}

#[no_mangle]
pub extern "C" fn surge_out_of_memory(size: usize) -> ! {panic!("Surge XT is out of memory ({size} bytes)")}

#[no_mangle]
pub extern "C" fn surge_abort(_reason: i32) -> ! {panic!("Surge XT aborted")}

/// The most memory the engine of an instance has used, for the tests. 0 asks for the memory all instances share.
#[no_mangle]
pub extern "C" fn surge_memory(state: usize) -> usize {
    unsafe {surge_peak(if state == 0 {core::ptr::null_mut()} else {(*(state as *mut State)).synth})}
}

#[repr(C)]
pub struct State {
    synth: *mut Synth,
    parameters: [(u32, u16); FIELDS],
    fields: [(u32, u16); FIELDS],
    samples: [(u32, u16); SAMPLES],
    counts: [usize; 3],
    input: u32,
    meter: u32,
    position: usize,
    block: [f32; FRAMES * 2],
    side: [f32; FRAMES * 2],
    side_active: bool,
    level: [f32; 4],
    job: u32,
    answer: [u8; PART],
    tail: [u128; 0]
}

pub struct Surge;

/// The wavetables of scripts come from the worker, a part of them each block.
fn scripts(state: &mut State) {
    if state.job != 0 {
        match abi::poll_job(Job(state.job)) {
            JobStatus::Pending => return,
            JobStatus::Done(size) => unsafe {surge_answer(state.synth, state.answer.as_ptr(), size as usize)},
            JobStatus::Failed => unsafe {surge_answer(state.synth, core::ptr::null(), 0)}
        }
        state.job = 0;
    }
    let mut text = core::ptr::null();
    let length = unsafe {surge_question(state.synth, &mut text)};
    if length == 0 {return}
    let question = unsafe {core::slice::from_raw_parts(text, length)};
    match abi::submit_job(0, "table", &[question], &mut state.answer) {
        Some(job) => state.job = job.0,
        None => unsafe {surge_answer(state.synth, core::ptr::null(), 0)}
    }
}

fn find(list: &[(u32, u16)], id: u32) -> Option<i32> {
    // openDAW numbers them in the order they are bound
    if let Some(entry) = list.get(id as usize) {if entry.0 == id {return Some(entry.1 as i32)}}
    list.iter().find(|entry| entry.0 == id).map(|entry| entry.1 as i32)
}

impl Instrument for Surge {
    type State = State;

    fn state_size(_: f32) -> u32 {
        // the first call after the module is linked
        #[cfg(target_family = "wasm")]
        {
            use core::sync::atomic::{AtomicBool, Ordering};
            static STARTED: AtomicBool = AtomicBool::new(false);
            if !STARTED.swap(true, Ordering::Relaxed) {unsafe {__wasm_call_ctors()}}
        }
        (size_of::<State>() + HEAP) as u32
    }

    fn init(state: &mut State, sample_rate: f32) {
        unsafe {surge_library(LIBRARY.0.as_ptr(), LIBRARY.0.len())}
        state.synth = unsafe {surge_create(state.tail.as_mut_ptr().cast(), HEAP, sample_rate)};
        state.input = u32::MAX;
        let mut index = 0;
        loop {
            let (mut kind, mut keys) = (0, [0u16; 8]);
            let length = unsafe {surge_field(index, &mut kind, keys.as_mut_ptr())} as usize;
            if length == 0 {break}
            let path = &keys[..length];
            let (list, id): (&mut [(u32, u16)], u32) = match kind {
                0 => (&mut state.parameters, abi::bind_parameter(path)),
                1 => (&mut state.fields, abi::observe_field(path)),
                2 => (&mut state.samples, abi::observe_sample(path)),
                _ => {
                    state.input = abi::bind_sidechain(path);
                    index += 1;
                    continue
                }
            };
            let count = &mut state.counts[kind as usize];
            list[*count] = (id, index as u16);
            *count += 1;
            index += 1;
        }
        state.meter = abi::bind_broadcast(&[1000], 4);
    }

    fn parameter_changed(state: &mut State, id: u32, value: ParamValue) {
        let Some(index) = find(&state.parameters[..state.counts[0]], id) else {return};
        let (kind, value, modulation) = match value {
            ParamValue::Unit(unit) => (0, unit, 0.0),
            ParamValue::Int(value) => (1, value as f32, 0.0),
            ParamValue::Float(value) => (2, value, 0.0),
            ParamValue::Bool(value) => (3, value as i32 as f32, 0.0),
            ParamValue::Modulated {base, kind, sum} => (kind as i32, base, sum)
        };
        unsafe {surge_parameter(state.synth, index, kind, value, modulation)}
    }

    fn field_changed(state: &mut State, id: u32, value: FieldValue) {
        let Some(index) = find(&state.fields[..state.counts[1]], id) else {return};
        unsafe {
            match value {
                FieldValue::Int(value) => surge_number(state.synth, index, value as f32),
                FieldValue::Float(value) => surge_number(state.synth, index, value),
                FieldValue::Bool(value) => surge_number(state.synth, index, value as i32 as f32),
                FieldValue::String(text) => surge_text(state.synth, index, text.as_ptr(), text.len()),
                _ => {}
            }
        }
    }

    fn sample_changed(state: &mut State, id: u32, sample: Option<u32>) {
        let Some(index) = find(&state.samples[..state.counts[2]], id) else {return};
        let none = || unsafe {surge_sample(state.synth, index, core::ptr::null(), 0, 0, 0, 0.0)};
        let Some(sample) = sample.and_then(abi::resolve_sample) else {return none()};
        unsafe {
            surge_sample(state.synth, index, sample.frames_ptr as *const u8, (sample.format == abi::SAMPLE_FORMAT_I16) as i32,
                sample.frame_count as i32, sample.channel_count as i32, sample.sample_rate)
        }
    }

    fn handle_event(state: &mut State, event: &EventRecord) {
        unsafe {
            match event.kind {
                abi::EVENT_NOTE_ON => surge_note_on(state.synth, event.id as i32, event.pitch as i32, event.velocity, event.cent),
                abi::EVENT_NOTE_OFF => surge_note_off(state.synth, event.id as i32),
                abi::EVENT_CHOKE => surge_choke(state.synth),
                _ => {}
            }
        }
    }

    fn process_audio(state: &mut State, [left, right]: [&mut [f32]; 2], block: &Block) {
        if abi::chunk_start() == 0 {scripts(state)}
        let playing = block.flags.transporting();
        let jumped = block.flags.discontinuous();
        let pulses = (block.p1 - block.p0) / left.len().max(1) as f64;
        unsafe {surge_tune(state.synth, abi::base_frequency())}
        let side = if state.input == u32::MAX {None} else {abi::resolve_input(state.input)};
        let from = abi::chunk_start();
        for index in 0..left.len() {
            if state.position == 0 {
                unsafe {
                    surge_transport(state.synth, (block.p0 + index as f64 * pulses) / 960.0, block.bpm, playing as i32, (jumped && index == 0) as i32);
                    let input = if state.side_active {state.side.as_ptr()} else {core::ptr::null()};
                    surge_render(state.synth, input, state.block.as_mut_ptr(), state.level.as_mut_ptr());
                }
                state.side_active = side.is_some();
            }
            if let Some(side) = &side {
                let [side_left, side_right] = side.channels();
                state.side[state.position] = side_left[from + index];
                state.side[FRAMES + state.position] = side_right[from + index];
            }
            left[index] += state.block[state.position];
            right[index] += state.block[FRAMES + state.position];
            state.position = (state.position + 1) % FRAMES;
        }
    }

    fn finish(state: &mut State, _: [&mut [f32]; 2]) {
        let pointer = abi::broadcast_ptr(state.meter) as usize;
        if pointer != 0 {unsafe {(pointer as *mut [f32; 4]).write(state.level)}}
    }

    fn reset(state: &mut State) {
        unsafe {surge_reset(state.synth)}
        state.position = 0;
        state.side_active = false;
    }
}

abi::export_instrument!(Surge);
