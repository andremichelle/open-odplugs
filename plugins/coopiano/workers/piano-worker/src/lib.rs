#[path = "../../../shared/layout.rs"]
pub mod layout;
#[path = "../../../shared/random.rs"]
pub mod random;
mod board;
mod contact;
mod fft;
mod key;
mod model;
mod resampler;

use contact::StrikeCache;
use key::Key;
use layout::{Model, MODEL_BYTES, PART_BYTES, STRIKES_HEADER};
use std::cell::RefCell;

struct Piano {
    keys: Vec<Key>,
    model: Option<Box<Model>>,
    strikes: StrikeCache
}

thread_local! {
    // shared by every coopiano of the project: the second one gets what the first one had computed
    static PIANO: RefCell<Piano> = RefCell::new(Piano {keys: key::all(), model: None, strikes: StrikeCache::new()});
}

#[no_mangle]
pub extern "C" fn alloc(length: usize) -> *mut u8 {
    let mut buffer = Vec::<u64>::with_capacity(length.div_ceil(8).max(1));
    let pointer = buffer.as_mut_ptr().cast::<u8>();
    core::mem::forget(buffer);
    pointer
}

fn number(input: &[u8]) -> Option<usize> {
    input.try_into().ok().map(|bytes| u32::from_le_bytes(bytes) as usize)
}

pub fn model_part(input: &[u8], output: &mut [u8]) -> i32 {
    let Some(at) = number(input).and_then(|part| part.checked_mul(PART_BYTES)).filter(|at| *at < MODEL_BYTES) else {return -1};
    let length = PART_BYTES.min(MODEL_BYTES - at);
    if output.len() < length {return -1}
    PIANO.with_borrow_mut(|piano| {
        let keys = &piano.keys;
        let model = piano.model.get_or_insert_with(|| model::build(keys));
        let bytes = unsafe { core::slice::from_raw_parts((&raw const **model).cast::<u8>(), MODEL_BYTES) };
        output[..length].copy_from_slice(&bytes[at..at + length]);
    });
    length as i32
}

pub fn resampler_filters(input: &[u8], output: &mut [u8]) -> i32 {
    let Some(filters) = number(input).and_then(resampler::filters) else {return -1};
    write(filters.iter().flat_map(|value| value.to_le_bytes()), filters.len() * 4, output)
}

// The input: how many of the strikes must be in the result, how many more it may solve, then key and velocity of
// each. Strikes solved before come for free.
pub fn solve_strikes(input: &[u8], output: &mut [u8]) -> i32 {
    let [must, may, requests @ ..] = input else {return -1};
    let (must, may) = (*must as usize, *may as usize);
    PIANO.with_borrow_mut(|piano| {
        let Piano {keys, strikes, ..} = piano;
        let mut length = STRIKES_HEADER * 2;
        let (mut solved, mut extra) = (0u32, 0);
        for (index, request) in requests.chunks_exact(2).enumerate() {
            let (key, velocity) = (request[0] as usize, request[1] as usize);
            let known = strikes.has(key, velocity);
            if index >= must && !known {
                if extra == may {break}
                extra += 1;
            }
            let Some(strike) = strikes.get(keys, key, velocity) else {return -1};
            solved += !known as u32;
            if output.len() < length + strike.len() * 2 {break}
            length += write(strike.iter().flat_map(|word| word.to_le_bytes()), strike.len() * 2, &mut output[length..]) as usize;
        }
        write(solved.to_le_bytes().into_iter(), 4, output);
        length as i32
    })
}

fn write(bytes: impl Iterator<Item = u8>, length: usize, output: &mut [u8]) -> i32 {
    if output.len() < length {return -1}
    output.iter_mut().zip(bytes).for_each(|(target, byte)| *target = byte);
    length as i32
}

macro_rules! export {
    ($name:ident, $method:path) => {
        #[no_mangle]
        pub extern "C" fn $name(input: *const u8, length: usize, output: *mut u8, capacity: usize) -> i32 {
            let (input, output) = unsafe {
                (core::slice::from_raw_parts(input, length), core::slice::from_raw_parts_mut(output, capacity))
            };
            $method(input, output)
        }
    };
}

export!(part, model_part);
export!(filters, resampler_filters);
export!(strikes, solve_strikes);
