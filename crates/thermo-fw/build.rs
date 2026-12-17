fn main() {
    // esp-hal's linker script; only the firmware binary (feature `esp`) links with it.
    if std::env::var_os("CARGO_FEATURE_ESP").is_some() {
        println!("cargo:rustc-link-arg-bins=-Tlinkall.x");
    }
}
