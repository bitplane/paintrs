//! Android has no printer, wallpaper or desktop clipboard hooks reachable without Java, so those
//! commands report that they are unavailable and the clipboard stays inside the app. Sharing and
//! the photo picker go through `PaintrsActivity`.

use crate::{files::Page, raster::Bitmap};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};
use winit::platform::android::activity::AndroidApp;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();
static ACTIVITY: OnceLock<AndroidApp> = OnceLock::new();

pub const CAN_SHARE: bool = true;

pub fn set_activity(app: AndroidApp) {
    let _ = ACTIVITY.set(app);
}

/// Offers a picture to other apps with Android's share sheet. The file goes in the app's own
/// `share` folder, which `ShareProvider` serves to whichever app is chosen.
pub fn share(name: &str, data: &[u8]) -> Result<(), String> {
    let folder = data_dir()
        .ok_or("The app's folder could not be found.")?
        .join("share");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    // Pictures shared a while ago have been read by now.
    if let Ok(entries) = std::fs::read_dir(&folder) {
        let old = SystemTime::now() - Duration::from_secs(3600);
        for entry in entries.flatten() {
            if entry
                .metadata()
                .and_then(|meta| meta.modified())
                .is_ok_and(|time| time < old)
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let path = folder.join(name);
    std::fs::write(&path, data).map_err(|error| error.to_string())?;
    let path = path.to_string_lossy().into_owned();
    call_activity(|env, activity| {
        let path = env.new_string(&path)?;
        env.call_method(
            activity,
            jni::jni_str!("share"),
            jni::jni_sig!("(Ljava/lang/String;)V"),
            &[jni::JValue::Object(&path)],
        )?;
        Ok(())
    })
}

pub const CAN_PICK: bool = true;

/// Asks the activity for the photo picker. The chosen picture arrives later, copied into the
/// `picked` folder of the app's files, through [`take_picked`].
pub fn pick_image(paste: bool) -> Result<(), String> {
    call_activity(|env, activity| {
        env.call_method(
            activity,
            jni::jni_str!("pickImage"),
            jni::jni_sig!("(Z)V"),
            &[jni::JValue::Bool(paste)],
        )?;
        Ok(())
    })
}

/// The picture the activity copied in from the picker, and its name.
pub fn take_picked() -> Result<(Vec<u8>, String), String> {
    let folder = data_dir()
        .ok_or("The app's folder could not be found.")?
        .join("picked");
    let path = std::fs::read_dir(&folder)
        .ok()
        .and_then(|mut entries| entries.find_map(|entry| entry.ok()))
        .map(|entry| entry.path())
        .ok_or("The picture could not be read.")?;
    let bytes = crate::files::load(&path);
    let _ = std::fs::remove_file(&path);
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    Ok((bytes?, name))
}

/// Calls into the activity from the event loop's thread.
fn call_activity(
    call: impl FnOnce(&mut jni::Env, &jni::objects::JObject) -> jni::errors::Result<()>,
) -> Result<(), String> {
    let activity = ACTIVITY.get().ok_or("The app isn't running.")?;
    let vm = jni::JavaVM::singleton().map_err(|error| error.to_string())?;
    vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: the activity pointer is a global reference android-activity keeps for as long
        // as the app runs, and JObject doesn't delete it.
        let activity =
            unsafe { jni::objects::JObject::from_raw(env, activity.activity_as_ptr().cast()) };
        call(env, &activity)
    })
    .map_err(|error| error.to_string())
}
static CLIPBOARD_TEXT: Mutex<String> = Mutex::new(String::new());

/// Where the shared picture folder lives; files saved here appear in the phone's gallery.
const PICTURES: &str = "/storage/emulated/0/Pictures/Paintrs";
/// Android keeps the picture folder for pictures: PDFs go in the documents folder.
const DOCUMENTS: &str = "/storage/emulated/0/Documents/Paintrs";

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

pub fn documents_dir() -> Option<PathBuf> {
    let folder = PathBuf::from(DOCUMENTS);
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
