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

/// Desktops open pictures with the file dialog rather than a picker.
#[cfg(not(target_os = "android"))]
pub const CAN_PICK: bool = false;

#[cfg(not(target_os = "android"))]
pub fn pick_image(_paste: bool) -> Result<(), String> {
    Err("There is no picture picker here.".into())
}

/// Desktops have no share sheet: File > Share is left out of the menu.
#[cfg(not(target_os = "android"))]
pub const CAN_SHARE: bool = false;

#[cfg(not(target_os = "android"))]
pub fn share(_name: &str, _data: &[u8]) -> Result<(), String> {
    Err("Sharing is only available on Android.".into())
}

#[cfg(not(target_os = "android"))]
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join("paintrs"))
}

/// Where the file dialog's home button goes: Android's picture folder, or the home folder.
pub fn home_folder() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return pictures_dir();
    #[cfg(not(target_os = "android"))]
    dirs::home_dir()
}

/// Where PDFs go, if not beside the picture: Android keeps them out of the picture folder.
pub fn pdf_folder() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return documents_dir();
    #[cfg(not(target_os = "android"))]
    None
}

/// The folder the file dialog starts in when the picture has not been saved yet.
pub fn default_folder() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return pictures_dir();
    #[cfg(not(target_os = "android"))]
    std::env::current_dir().ok()
}
