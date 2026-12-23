use piano_worker::layout::*;
use piano_worker::{model_part, solve_strikes};

fn model() -> Vec<u64> {
    let mut words = vec![0u64; MODEL_BYTES.div_ceil(8)];
    let bytes = unsafe { core::slice::from_raw_parts_mut(words.as_mut_ptr().cast::<u8>(), MODEL_BYTES) };
    for (part, target) in bytes.chunks_mut(PART_BYTES).enumerate() {
        let length = target.len();
        assert_eq!(model_part(&(part as u32).to_le_bytes(), target), length as i32);
    }
    assert_eq!(model_part(&(MODEL_PARTS as u32).to_le_bytes(), &mut [0; PART_BYTES]), -1);
    words
}

#[test]
fn the_model_fits_its_layout() {
    let words = model();
    let model = unsafe { &*words.as_ptr().cast::<Model>() };
    let strings = || model.keys.iter().flat_map(|key| key.strings.iter().take(key.string_count as usize));
    let modes: u32 = strings().map(|string| string.modes).sum();
    let pairs: u32 = strings().map(|string| string.pairs[0] + string.pairs[1]).sum();
    let voice = model.keys.iter().map(|key| key.strings.iter().map(|string| 2 * string.modes + string.pairs[0] + string.pairs[1]).sum::<u32>()).max();
    let parents = strings().map(|string| string.parents).max();
    assert_eq!(modes as usize, MODES);
    assert_eq!(pairs as usize, PAIRS);
    assert_eq!(voice.map(|count| count as usize), Some(VOICE_MODES));
    assert_eq!(parents.map(|count| count as usize), Some(PARENTS));
    let floats = unsafe { core::slice::from_raw_parts((&raw const model.heads).cast::<f32>(), (MODEL_BYTES - core::mem::offset_of!(Model, heads)) / 4) };
    assert!(floats.iter().all(|value| value.is_finite()));
}

// every thread has its own worker
fn strike_bytes(keys: impl Iterator<Item = usize>) -> usize {
    let mut output = vec![0u8; STRIKES_OUTPUT];
    let mut bytes = 0;
    for key in keys {
        for velocity in 1..=127 {
            let length = solve_strikes(&[1, 0, key as u8, velocity], &mut output) as usize;
            let word = |index: usize| i16::from_le_bytes([output[2 * index], output[2 * index + 1]]) as usize;
            assert_eq!([word(0), word(1)], [1, 0]);
            assert_eq!([word(2), word(3)], [key, velocity as usize]);
            assert_eq!(length, (STRIKES_HEADER + 2 * word(5)) * 2);
            assert!(length <= STRIKE_BYTES, "{length}");
            bytes += length - STRIKES_HEADER * 2;
        }
    }
    bytes
}

#[test]
fn all_strikes_fill_the_arena() {
    const THREADS: usize = 4;
    let threads: Vec<_> = (0..THREADS).map(|thread|
        std::thread::spawn(move || strike_bytes((FIRST_KEY + thread..FIRST_KEY + KEYS).step_by(THREADS)))).collect();
    let bytes: usize = threads.into_iter().map(|thread| thread.join().unwrap()).sum();
    assert_eq!(bytes, STRIKES_WORDS * 2);
}

#[test]
fn a_job_solves_no_more_than_it_may() {
    let mut output = vec![0u8; 1 << 16];
    let one = solve_strikes(&[0, 1, 108, 100, 108, 101, 108, 102], &mut output);
    assert_eq!(output[0], 1);
    let all = solve_strikes(&[3, 0, 108, 100, 108, 101, 108, 102], &mut output);
    assert_eq!(output[0], 2);
    assert!(all > 2 * one);
    assert_eq!(solve_strikes(&[1, 0, 20, 64], &mut output), -1);
    assert_eq!(solve_strikes(&[1, 0, 60, 0], &mut output), -1);
    assert_eq!(solve_strikes(&[1, 0, 60, 128], &mut output), -1);
}
