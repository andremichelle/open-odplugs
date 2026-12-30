use std::path::PathBuf;

// The engine is the one of the device, engine/lib
fn main() {
    let folder = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../engine/lib/wasm").canonicalize().expect("npm run engine");
    println!("cargo:rustc-link-search=native={}", folder.display());
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".a")).collect();
    files.sort();
    for file in files {println!("cargo:rustc-link-lib=static:-bundle={}", file.trim_start_matches("lib").trim_end_matches(".a"));}
    // the objects of the engine name features this toolchain does not
    println!("cargo:rustc-link-arg=--no-check-features");
}
