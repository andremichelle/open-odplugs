use std::path::PathBuf;
fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("engine/lib");
    let wasm = std::env::var("CARGO_CFG_TARGET_FAMILY").unwrap() == "wasm";
    let folder = root.join(if wasm {"wasm"} else {"native"});
    println!("cargo:rustc-link-search=native={}", folder.display());
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut entries: Vec<_> = std::fs::read_dir(&folder).expect("npm run engine").map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.ends_with(".a")).collect();
    entries.sort();
    for file in entries {println!("cargo:rustc-link-lib=static:-bundle={}", file.trim_start_matches("lib").trim_end_matches(".a"));}
    if !wasm {println!("cargo:rustc-link-lib=c++")}
}
