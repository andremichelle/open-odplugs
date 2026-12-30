//! Surge XT off the audio thread. The editor asks it for the texts, menus and curves of the engine (see engine/bridge/editor.cpp).

use std::sync::Once;

const MEMORY: usize = 64 << 20;

#[repr(align(16))]
struct Library<T: ?Sized>(T);
static LIBRARY: &Library<[u8]> = &Library(*include_bytes!("../../../engine/data/preview.bin"));

extern "C" {
    fn __wasm_call_ctors();
    fn surge_library(data: *const u8, size: usize);
    fn surge_desk(memory: *mut u8, size: usize);
    fn surge_ask(input: *const u8, length: usize, output: *mut u8, capacity: usize) -> i32;
}

#[no_mangle]
pub extern "C" fn surge_out_of_memory(_size: usize) -> ! {core::arch::wasm32::unreachable()}

#[no_mangle]
pub extern "C" fn surge_abort(_reason: i32) -> ! {core::arch::wasm32::unreachable()}

fn begin() {
    static BEGIN: Once = Once::new();
    BEGIN.call_once(|| unsafe {
        __wasm_call_ctors();
        surge_library(LIBRARY.0.as_ptr(), LIBRARY.0.len());
        surge_desk(alloc(MEMORY), MEMORY);
    });
}

#[no_mangle]
pub extern "C" fn alloc(length: usize) -> *mut u8 {
    let mut buffer = Vec::<u128>::with_capacity(length.div_ceil(16).max(1));
    let pointer = buffer.as_mut_ptr().cast::<u8>();
    core::mem::forget(buffer);
    pointer
}

#[no_mangle]
pub extern "C" fn ask(input: *const u8, length: usize, output: *mut u8, capacity: usize) -> i32 {
    begin();
    unsafe {surge_ask(input, length, output, capacity)}
}
