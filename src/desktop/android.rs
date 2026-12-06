//! Android has no printer, wallpaper or desktop clipboard hooks reachable without Java, so those
//! commands report that they are unavailable and the clipboard stays inside the app.

use crate::{files::Page, raster::Bitmap};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
static CLIPBOARD_TEXT: Mutex<String> = Mutex::new(String::new());

/// Where the shared picture folder lives; files saved here appear in the phone's gallery.
const PICTURES: &str = "/storage/emulated/0/Pictures/Paintrs";

pub fn set_data_dir(path: PathBuf) {
    let _ = DATA_DIR.set(path);
}

pub fn data_dir() -> Option<PathBuf> {
    DATA_DIR.get().cloned()
}

pub fn pictures_dir() -> Option<PathBuf> {
    let folder = PathBuf::from(PICTURES);
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

pub fn clipboard_put(_image: &Bitmap) {}

pub fn clipboard_get() -> Option<Bitmap> {
    None
}

pub fn clipboard_text_put(text: &str) {
    if let Ok(mut clipboard) = CLIPBOARD_TEXT.lock() {
        text.clone_into(&mut clipboard);
    }
}

pub fn clipboard_text_get() -> Option<String> {
    CLIPBOARD_TEXT.lock().ok().map(|text| text.clone())
}

pub fn print(_image: &Bitmap, _page: &Page, _printer: &str, _copies: u16) -> Result<(), String> {
    Err("Printing is not available on Android. Use Save as PDF instead.".into())
}

pub fn wallpaper(_image: &Bitmap, _tiled: bool) -> Result<(), String> {
    Err("Setting the wallpaper is not available on Android.".into())
}
