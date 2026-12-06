#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_os = "android"))]
fn main() {
    paintrs::run_cli();
}

#[cfg(target_os = "android")]
fn main() {}
