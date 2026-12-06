//! The native half of the Paintrs activity: `PaintrsActivity` loads this library, and
//! android-activity's glue calls `android_main` on a thread of its own.

use paintrs::AndroidApp;
use std::ffi::c_void;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    paintrs::run_android(app);
}

/// `PaintrsActivity.nativeBack`: closes whatever is open and returns true, or returns false when
/// there is nothing to close.
#[unsafe(no_mangle)]
extern "system" fn Java_net_bitplane_android_paintrs_PaintrsActivity_nativeBack(
    _env: *mut c_void,
    _class: *mut c_void,
) -> u8 {
    u8::from(paintrs::back())
}

/// `PaintrsActivity.nativePicked`: the picture chosen in the photo picker is ready to open or
/// paste.
#[unsafe(no_mangle)]
extern "system" fn Java_net_bitplane_android_paintrs_PaintrsActivity_nativePicked(
    _env: *mut c_void,
    _class: *mut c_void,
    paste: u8,
) {
    paintrs::picked(paste != 0);
}

/// `PaintrsActivity.nativeInsets`: the window's cutout and visible system bars, and the height of
/// the on-screen keyboard, in pixels.
#[unsafe(no_mangle)]
extern "system" fn Java_net_bitplane_android_paintrs_PaintrsActivity_nativeInsets(
    _env: *mut c_void,
    _class: *mut c_void,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    keyboard: i32,
) {
    let clamp = |n: i32| n.max(0) as u32;
    paintrs::set_insets(
        clamp(left),
        clamp(top),
        clamp(right),
        clamp(bottom),
        clamp(keyboard),
    );
}
