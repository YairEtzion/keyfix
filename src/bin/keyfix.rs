#[cfg(target_os = "macos")]
fn main() { keyfix::macos::main(); }

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("keyfix runs on macOS only (the detection engine in the library is portable; see tests/sim.rs).");
    std::process::exit(1);
}
