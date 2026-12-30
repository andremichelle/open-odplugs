//! The wavetables of scripts, for the device. The scripts may take long, so they run here and not on the audio thread
//! (see engine/bridge/tables.cpp).

use std::sync::OnceLock;

const MEMORY: usize = 48 << 20;

extern "C" {
    fn __wasm_call_ctors();
    fn surge_table(memory: *mut u8, size: usize, input: *const u8, length: usize, output: *mut u8, capacity: usize) -> i32;
}

#[no_mangle]
pub extern "C" fn surge_out_of_memory(_size: usize) -> ! {core::arch::wasm32::unreachable()}

#[no_mangle]
pub extern "C" fn surge_abort(_reason: i32) -> ! {core::arch::wasm32::unreachable()}

#[no_mangle]
pub extern "C" fn alloc(length: usize) -> *mut u8 {
    let mut buffer = Vec::<u128>::with_capacity(length.div_ceil(16).max(1));
    let pointer = buffer.as_mut_ptr().cast::<u8>();
    core::mem::forget(buffer);
    pointer
}

#[no_mangle]
pub extern "C" fn table(input: *const u8, length: usize, output: *mut u8, capacity: usize) -> i32 {
    static ROOM: OnceLock<usize> = OnceLock::new();
    let room = *ROOM.get_or_init(|| {
        unsafe {__wasm_call_ctors()}
        alloc(MEMORY) as usize
    });
    unsafe {surge_table(room as *mut u8, MEMORY, input, length, output, capacity)}
}
