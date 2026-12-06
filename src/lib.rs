//! Paintrs bitmap editor and automation interface.

mod app;
mod desktop;
mod editor;
mod files;
mod raster;
mod ui;
mod window;

pub mod automation;
#[cfg(not(target_os = "android"))]
pub use window::run_cli;
#[cfg(target_os = "android")]
pub use window::{back, picked, run_android, set_insets};
#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

#[cfg(test)]
mod tests;
