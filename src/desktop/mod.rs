use std::path::PathBuf;

#[cfg(all(unix, not(target_os = "android")))]
mod unix;
#[cfg(all(unix, not(target_os = "android")))]
pub use unix::print;
#[cfg(target_os = "linux")]
pub use unix::{clipboard_get, clipboard_put, clipboard_text_get, clipboard_text_put, wallpaper};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::*;

#[cfg(not(target_os = "android"))]
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join("paintrs"))
}

/// The folder the file dialog starts in when the picture has not been saved yet.
pub fn default_folder() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return pictures_dir();
    #[cfg(not(target_os = "android"))]
    std::env::current_dir().ok()
}
