use crate::app::{self, Hit, Paint, WindowAction};
use crate::raster::{BLACK, Bitmap, p};
use crate::ui;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{
    ElementState, Ime, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Icon, Window, WindowId};

struct Platform {
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    window: Rc<Window>,
    frame: Bitmap,
    scale: u32,
    size: PhysicalSize<u32>,
    title: String,
    full_screen: bool,
    ime: bool,
    /// Where the UI sits inside the window, in physical pixels, clear of cutouts and system bars.
    inset: (u32, u32, u32, u32),
    #[cfg(target_os = "macos")]
    resize: Option<MacResize>,
}

impl Platform {
    fn new(event_loop: &ActiveEventLoop, title: String, touch: bool) -> Result<Self, String> {
        let forced = std::env::var("PAINTRS_SCALE")
            .ok()
            .and_then(|raw| raw.parse::<u32>().ok())
            .filter(|n| (1..=4).contains(n));
        let scale = forced
            .or_else(|| {
                // A touch screen keeps one UI pixel near one density-independent pixel, so the
                // touch layout's controls come out finger sized.
                touch.then(|| {
                    event_loop
                        .primary_monitor()
                        .map_or(1, |m| m.scale_factor().round().clamp(1.0, 4.0) as u32)
                })
            })
            .unwrap_or_else(|| {
                event_loop.primary_monitor().map_or(1, |m| {
                    let size = m.size();
                    let scale = m.scale_factor().round().clamp(1.0, 3.0) as u32;
                    if size.width < 800 * scale || size.height < 560 * scale {
                        1
                    } else {
                        scale
                    }
                })
            });
        let fit = event_loop.primary_monitor().map(|m| m.size());
        let desired = PhysicalSize::new(
            fit.map_or(1000 * scale, |m| {
                (1000 * scale)
                    .min(m.width.saturating_sub(44))
                    .max(600 * scale)
            }),
            fit.map_or(700 * scale, |m| {
                (700 * scale)
                    .min(m.height.saturating_sub(85))
                    .max(475 * scale)
            }),
        );
        let options = Window::default_attributes()
            .with_title(&title)
            .with_decorations(false)
            .with_inner_size(desired)
            .with_min_inner_size(if touch {
                PhysicalSize::new(320 * scale, 320 * scale)
            } else {
                PhysicalSize::new(600 * scale, 475 * scale)
            })
            .with_window_icon(Icon::from_rgba(ui::icon(), 16, 16).ok());
        let window = Rc::new(
            event_loop
                .create_window(options)
                .map_err(|e| e.to_string())?,
        );
        let context = softbuffer::Context::new(window.clone()).map_err(|e| e.to_string())?;
        let surface =
            softbuffer::Surface::new(&context, window.clone()).map_err(|e| e.to_string())?;
        let size = window.inner_size();
        Ok(Self {
            surface,
            window,
            frame: Bitmap::new(1, 1, BLACK),
            scale,
            size,
            title,
            full_screen: false,
            ime: false,
            inset: (0, 0, 0, 0),
            #[cfg(target_os = "macos")]
            resize: None,
        })
    }

    /// The UI's top-left corner in the window and its size, in UI pixels.
    fn area(&self) -> (i32, i32, i32, i32) {
        let (left, top, right, bottom) = self.inset;
        let width = self.size.width.saturating_sub(left + right);
        let height = self.size.height.saturating_sub(top + bottom);
        (
            left.div_ceil(self.scale) as i32,
            top.div_ceil(self.scale) as i32,
            (width / self.scale).max(1) as i32,
            (height / self.scale).max(1) as i32,
        )
    }

    fn local(&self, position: PhysicalPosition<f64>) -> crate::raster::Point {
        let (left, top, _, _) = self.area();
        let scale = f64::from(self.scale);
        p(
            (position.x / scale).floor() as i32 - left,
            (position.y / scale).floor() as i32 - top,
        )
    }

    fn render(&mut self, app: &mut Paint) -> Result<(), softbuffer::SoftBufferError> {
        let (Some(w), Some(h)) = (
            NonZeroU32::new(self.size.width),
            NonZeroU32::new(self.size.height),
        ) else {
            return Ok(());
        };
        self.surface.resize(w, h)?;
        #[cfg(target_os = "android")]
        {
            let (inset, keyboard) = android_inset();
            self.inset = inset;
            // The keyboard's inset counts from the window's bottom edge, the UI's from the bars.
            app.keyboard = keyboard.saturating_sub(inset.3).div_ceil(self.scale) as i32;
        }
        let (left, top, width, height) = self.area();
        if (width, height) != (self.frame.w, self.frame.h) {
            self.frame = Bitmap::new(width, height, BLACK);
            app.dims = p(width, height);
            app.constrain_scroll();
        }
        app.maximized = self.window.is_maximized();
        ui::render(app, &mut self.frame);
        let mut displayed = self.surface.buffer_mut()?;
        if self.scale == 1 && (left, top) == (0, 0) && width as u32 == self.size.width {
            displayed.copy_from_slice(&self.frame.pixels);
        } else {
            let stride = width as usize;
            let scale = self.scale as usize;
            let (left, top) = (left as usize * scale, top as usize * scale);
            let (right, bottom) = (left + stride * scale, top + height as usize * scale);
            for (y, row) in displayed
                .chunks_exact_mut(self.size.width as usize)
                .enumerate()
            {
                if !(top..bottom).contains(&y) {
                    row.fill(BLACK);
                    continue;
                }
                let start = ((y - top) / scale) * stride;
                for (x, target) in row.iter_mut().enumerate() {
                    *target = if (left..right).contains(&x) {
                        self.frame.pixels[start + (x - left) / scale]
                    } else {
                        BLACK
                    };
                }
            }
        }
        self.window.pre_present_notify();
        displayed.present()
    }

    fn synchronize(&mut self, app: &mut Paint, event_loop: &ActiveEventLoop) {
        let title = app.title();
        if self.title != title {
            self.window.set_title(&title);
            self.title = title;
        }
        if self.full_screen != app.viewing {
            self.full_screen = app.viewing;
            self.window
                .set_fullscreen(app.viewing.then_some(Fullscreen::Borderless(None)));
        }
        self.window.set_cursor(app.cursor());
        if let Some(action) = app.window_action.take() {
            match action {
                WindowAction::Drag => {
                    let _ = self.window.drag_window();
                }
                WindowAction::Resize(direction) => {
                    #[cfg(not(target_os = "macos"))]
                    let _ = self.window.drag_resize_window(direction);
                    #[cfg(target_os = "macos")]
                    {
                        self.resize = MacResize::start(&self.window, direction);
                    }
                }
                WindowAction::Minimize => self.window.set_minimized(true),
                WindowAction::Maximize => self.window.set_maximized(!self.window.is_maximized()),
                WindowAction::Exit => event_loop.exit(),
            }
        }
    }
}

#[cfg(target_os = "macos")]
struct MacResize {
    direction: winit::window::ResizeDirection,
    origin: winit::dpi::LogicalPosition<f64>,
    size: winit::dpi::LogicalSize<f64>,
    start: (f64, f64),
}

#[cfg(target_os = "macos")]
impl MacResize {
    fn pointer() -> (f64, f64) {
        // AppKit reports screen coordinates with an upward-pointing y axis.
        let location = unsafe { objc2_app_kit::NSEvent::mouseLocation() };
        (location.x, -location.y)
    }

    fn start(window: &Window, direction: winit::window::ResizeDirection) -> Option<Self> {
        let dpi = window.scale_factor();
        Some(Self {
            direction,
            origin: window.outer_position().ok()?.to_logical(dpi),
            size: window.inner_size().to_logical(dpi),
            start: Self::pointer(),
        })
    }

    fn update(&self, window: &Window, ui_scale: u32) {
        use winit::dpi::{LogicalPosition, LogicalSize};
        use winit::window::ResizeDirection::*;
        let (x, y) = Self::pointer();
        let (dx, dy) = (x - self.start.0, y - self.start.1);
        let (mut width, mut height) = (self.size.width, self.size.height);
        let (mut left, mut top) = (self.origin.x, self.origin.y);
        let minimum = f64::from(ui_scale) / window.scale_factor();
        if matches!(self.direction, East | NorthEast | SouthEast) {
            width = (width + dx).max(600.0 * minimum);
        } else if matches!(self.direction, West | NorthWest | SouthWest) {
            width = (width - dx).max(600.0 * minimum);
            left += self.size.width - width;
        }
        if matches!(self.direction, South | SouthWest | SouthEast) {
            height = (height + dy).max(475.0 * minimum);
        } else if matches!(self.direction, North | NorthWest | NorthEast) {
            height = (height - dy).max(475.0 * minimum);
            top += self.size.height - height;
        }
        let _ = window.request_inner_size(LogicalSize::new(width, height));
        window.set_outer_position(LogicalPosition::new(left, top));
    }
}

/// How long a finger must rest on a colour before it picks the background colour instead.
const LONG_PRESS: Duration = Duration::from_millis(450);
/// How long a finger on the canvas waits for a second finger before it starts to draw.
const SETTLE: Duration = Duration::from_millis(90);
/// How far, in UI pixels, a finger on the canvas may move before it starts to draw anyway.
const SLOP: i32 = 6;

/// Turns fingers into the pointer presses the editor understands: one finger draws or presses,
/// two fingers pan and pinch-zoom the picture, and a long press on a colour is a right-click.
#[derive(Default)]
struct Touches {
    fingers: Vec<(u64, crate::raster::Point)>,
    state: TouchState,
}

#[derive(Default)]
enum TouchState {
    #[default]
    Idle,
    /// A finger is down but nothing has been pressed yet: it may become a tap, a long press, a
    /// stroke or the first of two fingers.
    Waiting {
        at: crate::raster::Point,
        since: Instant,
        canvas: bool,
    },
    /// The pointer is pressed and follows the finger.
    Pressing,
    /// Two fingers hold the picture: the pixel under their midpoint stays under it.
    Holding {
        anchor: crate::raster::Point,
        spread: f64,
        zoom: i32,
    },
    /// Every finger must lift before the next gesture starts.
    Done,
}

impl Touches {
    fn deadline(&self) -> Option<Instant> {
        match self.state {
            TouchState::Waiting { since, canvas, .. } => {
                Some(since + if canvas { SETTLE } else { LONG_PRESS })
            }
            _ => None,
        }
    }

    fn midpoint(&self) -> (crate::raster::Point, f64) {
        let [(_, a), (_, b), ..] = self.fingers[..] else {
            return (p(0, 0), 1.0);
        };
        let spread = f64::from(a.x - b.x).hypot(f64::from(a.y - b.y)).max(1.0);
        (p((a.x + b.x) / 2, (a.y + b.y) / 2), spread)
    }

    fn press(app: &mut Paint, at: crate::raster::Point, right: bool) {
        app.pointer_moved(at);
        app.pointer_down(right);
    }

    fn lift(app: &mut Paint, at: crate::raster::Point, right: bool) {
        app.pointer_moved(at);
        app.pointer_up(right);
        // A finger leaves nothing hovering behind it.
        app.pointer_moved(p(-1, -1));
    }

    /// Starts the waiting press if its time is up: a stroke on the canvas, a right-click elsewhere.
    fn tick(&mut self, app: &mut Paint, now: Instant) -> bool {
        let TouchState::Waiting { at, since, canvas } = self.state else {
            return false;
        };
        if now < since + if canvas { SETTLE } else { LONG_PRESS } {
            return false;
        }
        if canvas {
            Self::press(app, at, false);
            if let Some(&(_, finger)) = self.fingers.first() {
                app.pointer_moved(finger);
            }
            self.state = TouchState::Pressing;
        } else {
            Self::press(app, at, true);
            Self::lift(app, at, true);
            self.state = TouchState::Done;
        }
        true
    }

    fn touch(&mut self, app: &mut Paint, id: u64, phase: TouchPhase, at: crate::raster::Point) {
        let now = Instant::now();
        match phase {
            TouchPhase::Started => {
                self.fingers.retain(|&(old, _)| old != id);
                self.fingers.push((id, at));
                match self.state {
                    TouchState::Idle if self.fingers.len() == 1 => {
                        let hit = app.hit(at);
                        let waits = app.dialog.is_none()
                            && app.menu.is_none()
                            && matches!(hit, Some(Hit::Canvas | Hit::Color(_)));
                        if waits {
                            self.state = TouchState::Waiting {
                                at,
                                since: now,
                                canvas: hit == Some(Hit::Canvas),
                            };
                        } else {
                            Self::press(app, at, false);
                            self.state = TouchState::Pressing;
                        }
                    }
                    TouchState::Waiting { canvas: true, .. } if self.fingers.len() == 2 => {
                        let (middle, spread) = self.midpoint();
                        self.state = TouchState::Holding {
                            anchor: app.pixel(middle),
                            spread,
                            zoom: app.zoom,
                        };
                    }
                    TouchState::Pressing => {
                        // A second finger after drawing began ends the stroke where it is.
                        let first = self.fingers[0].1;
                        Self::lift(app, first, false);
                        self.state = TouchState::Done;
                    }
                    TouchState::Waiting { .. } => self.state = TouchState::Done,
                    _ => {}
                }
            }
            TouchPhase::Moved => {
                let Some(finger) = self.fingers.iter_mut().find(|(old, _)| *old == id) else {
                    return;
                };
                finger.1 = at;
                match self.state {
                    TouchState::Waiting {
                        at: start, canvas, ..
                    } if (at.x - start.x).abs() > SLOP || (at.y - start.y).abs() > SLOP => {
                        if canvas {
                            Self::press(app, start, false);
                            app.pointer_moved(at);
                            self.state = TouchState::Pressing;
                        } else {
                            self.state = TouchState::Done;
                        }
                    }
                    TouchState::Pressing if self.fingers.first().is_some_and(|f| f.0 == id) => {
                        app.pointer_moved(at);
                    }
                    TouchState::Holding {
                        anchor,
                        spread,
                        zoom,
                    } if self.fingers.len() >= 2 => {
                        let (middle, now_spread) = self.midpoint();
                        let factor = (f64::from(zoom) * now_spread / spread).round() as i32;
                        app.hold(anchor, middle, factor);
                    }
                    _ => {}
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let cancelled = phase == TouchPhase::Cancelled;
                self.fingers.retain(|&(old, _)| old != id);
                match self.state {
                    TouchState::Waiting { at: start, .. } if !cancelled => {
                        Self::press(app, start, false);
                        Self::lift(app, at, false);
                        self.state = TouchState::Done;
                    }
                    TouchState::Pressing => {
                        Self::lift(app, at, false);
                        self.state = TouchState::Done;
                    }
                    TouchState::Holding { .. } | TouchState::Waiting { .. } => {
                        self.state = TouchState::Done
                    }
                    _ => {}
                }
                if self.fingers.is_empty() {
                    self.state = TouchState::Idle;
                }
            }
        }
    }
}

struct Desktop {
    app: Paint,
    platform: Option<Platform>,
    touches: Touches,
    error: Option<String>,
}

impl ApplicationHandler for Desktop {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.platform.is_none() {
            match Platform::new(event_loop, self.app.title(), self.app.touch) {
                Ok(platform) => {
                    platform.window.request_redraw();
                    self.platform = Some(platform);
                }
                Err(error) => {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // Android takes the window's surface away while the app is in the background.
        self.app.lost_focus();
        self.touches = Touches::default();
        self.platform = None;
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        #[cfg(target_os = "android")]
        match PICKED.swap(0, std::sync::atomic::Ordering::Relaxed) {
            0 => {}
            kind => self.app.picked(crate::desktop::take_picked(), kind == 2),
        }
        #[cfg(target_os = "android")]
        if BACK.swap(false, std::sync::atomic::Ordering::Relaxed) {
            self.app.key(&Key::Named(NamedKey::Escape), None);
            CAN_CLOSE.store(self.app.can_close(), std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(platform) = &self.platform {
            platform.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        let Some(platform) = &mut self.platform else {
            return;
        };
        if platform.window.id() != window {
            return;
        }

        match event {
            WindowEvent::RedrawRequested => {
                if let Err(error) = platform.render(&mut self.app) {
                    self.error = Some(error.to_string());
                    event_loop.exit();
                }
                platform.window.set_cursor(self.app.cursor());
                return;
            }
            WindowEvent::Resized(size) => platform.size = size,
            WindowEvent::Focused(focus) => {
                self.app.focused = focus;
                if !focus {
                    self.app.lost_focus();
                    #[cfg(target_os = "macos")]
                    {
                        platform.resize = None;
                    }
                }
            }
            WindowEvent::CloseRequested => self.app.invoke(app::Command::Exit),
            WindowEvent::CursorMoved { position, .. } => {
                #[cfg(target_os = "macos")]
                if let Some(resize) = &platform.resize {
                    resize.update(&platform.window, platform.scale);
                }
                self.app.pointer_moved(platform.local(position));
            }
            WindowEvent::CursorLeft { .. } if self.app.editor.gesture.is_none() => {
                self.app.pointer_moved(p(-1, -1))
            }
            WindowEvent::Touch(Touch {
                phase,
                location,
                id,
                ..
            }) => {
                let at = platform.local(location);
                self.touches.touch(&mut self.app, id, phase, at);
            }
            WindowEvent::MouseInput {
                button: button @ (MouseButton::Left | MouseButton::Right),
                state,
                ..
            } => {
                let right = button == MouseButton::Right;
                match state {
                    ElementState::Pressed => self.app.pointer_down(right),
                    ElementState::Released => {
                        self.app.pointer_up(right);
                        #[cfg(target_os = "macos")]
                        if !right {
                            platform.resize = None;
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (x, y) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x.round() as i32, y.round() as i32),
                    MouseScrollDelta::PixelDelta(delta) => (
                        (delta.x / 24.0).round() as i32,
                        (delta.y / 24.0).round() as i32,
                    ),
                };
                self.app.wheel(x, y);
            }
            WindowEvent::ModifiersChanged(modifiers) => self.app.mods = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                // Android's back button closes whatever is open, as Escape does.
                let key = match event.logical_key {
                    Key::Named(NamedKey::BrowserBack | NamedKey::GoBack) => {
                        Key::Named(NamedKey::Escape)
                    }
                    key => key,
                };
                self.app.key(&key, event.text.as_deref());
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.app.ime.clear();
                self.app.text_input(&text);
            }
            WindowEvent::Ime(Ime::Preedit(text, _)) => self.app.ime = text,
            WindowEvent::DroppedFile(path) => self.app.dropped(path),
            _ => return,
        }
        // A touch screen's keyboard covers half the screen, so it waits for a tap on a field.
        let touch = self.app.touch;
        let accepts_text = self.app.editor.text.is_some()
            || match &self.app.dialog {
                Some(app::Dialog::File(file)) => !touch || file.typing,
                Some(app::Dialog::Form(form)) => !touch || (form.typing && !form.input.is_empty()),
                _ => false,
            };
        // Tapping a field brings the keyboard back after it has been put away.
        let request = std::mem::take(&mut self.app.keyboard_request) && accepts_text;
        if accepts_text && self.app.ime.is_empty() {
            let (left, top, _, _) = platform.area();
            platform.window.set_ime_cursor_area(
                PhysicalPosition::new(
                    (self.app.pointer.x + left) * platform.scale as i32,
                    (self.app.pointer.y + top) * platform.scale as i32,
                ),
                PhysicalSize::new(1, 18 * platform.scale),
            );
        }
        if platform.ime != accepts_text || request {
            platform.ime = accepts_text;
            platform.window.set_ime_allowed(accepts_text);
        }
        platform.synchronize(&mut self.app, event_loop);
        platform.window.request_redraw();
        #[cfg(target_os = "android")]
        CAN_CLOSE.store(self.app.can_close(), std::sync::atomic::Ordering::Relaxed);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let touched = self.touches.tick(&mut self.app, now);
        if (self.app.animate(now) || touched)
            && let Some(platform) = &self.platform
        {
            platform.window.request_redraw();
        }
        let deadline = [self.app.animation_deadline(), self.touches.deadline()]
            .into_iter()
            .flatten()
            .min();
        event_loop.set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

fn run_loop(event_loop: EventLoop<()>, app: Paint) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if let Ok(mut proxy) = WAKE.lock() {
        *proxy = Some(event_loop.create_proxy());
    }
    let mut desktop = Desktop {
        app,
        platform: None,
        touches: Touches::default(),
        error: None,
    };
    event_loop
        .run_app(&mut desktop)
        .map_err(|error| error.to_string())?;
    desktop.error.map_or(Ok(()), Err)
}

#[cfg(not(target_os = "android"))]
fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next();
    if path
        .as_deref()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!(
            "Paintrs {}\nUsage: paintrs [IMAGE]",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if args.next().is_some() {
        return Err("Usage: paintrs [IMAGE]".into());
    }
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        // Keep quit routed through Paint's unsaved-changes prompt.
        builder.with_default_menu(false);
    }
    let event_loop = builder.build().map_err(|error| error.to_string())?;
    let mut app = Paint::new();
    let path = path.map(std::path::PathBuf::from);
    // PAINTRS_TOUCH=1 tries the touch-screen layout on the desktop.
    app.set_touch(std::env::var_os("PAINTRS_TOUCH").is_some_and(|value| value != "0"));
    if let Some(path) = path {
        app.open_initial(path);
    }
    run_loop(event_loop, app)
}

/// Runs the standalone Paintrs command with the process arguments.
#[cfg(not(target_os = "android"))]
pub fn run_cli() {
    if let Err(error) = run() {
        eprintln!("Paintrs: {error}");
        #[cfg(all(windows, not(debug_assertions)))]
        crate::desktop::startup_error(&error);
        std::process::exit(1);
    }
}

#[cfg(target_os = "android")]
static WAKE: std::sync::Mutex<Option<winit::event_loop::EventLoopProxy<()>>> =
    std::sync::Mutex::new(None);

#[cfg(target_os = "android")]
static INSET: [std::sync::atomic::AtomicU32; 5] =
    [const { std::sync::atomic::AtomicU32::new(0) }; 5];

/// The cutout and system bars' insets, and the on-screen keyboard's height.
#[cfg(target_os = "android")]
fn android_inset() -> ((u32, u32, u32, u32), u32) {
    let [left, top, right, bottom, keyboard] = INSET
        .each_ref()
        .map(|n| n.load(std::sync::atomic::Ordering::Relaxed));
    ((left, top, right, bottom), keyboard)
}

/// Keeps the UI clear of a display cutout or visible system bars, and dialogs clear of the
/// on-screen keyboard, given in physical pixels by the activity whenever its window insets
/// change.
#[cfg(target_os = "android")]
pub fn set_insets(left: u32, top: u32, right: u32, bottom: u32, keyboard: u32) {
    for (slot, value) in INSET.iter().zip([left, top, right, bottom, keyboard]) {
        slot.store(value, std::sync::atomic::Ordering::Relaxed);
    }
    if let Ok(proxy) = WAKE.lock()
        && let Some(proxy) = proxy.as_ref()
    {
        let _ = proxy.send_event(());
    }
}

/// A picture has been picked: 1 to open, 2 to paste.
#[cfg(target_os = "android")]
static PICKED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The activity has copied in the picture chosen in the photo picker, or failed to.
#[cfg(target_os = "android")]
pub fn picked(paste: bool) {
    PICKED.store(1 + u8::from(paste), std::sync::atomic::Ordering::Relaxed);
    if let Ok(proxy) = WAKE.lock()
        && let Some(proxy) = proxy.as_ref()
    {
        let _ = proxy.send_event(());
    }
}

/// Whether the back button has something to close, as of the last event.
#[cfg(target_os = "android")]
static CAN_CLOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_os = "android")]
static BACK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Handles Android's back button, from the activity's thread. When a menu, dialog or unfinished
/// drawing is open this closes it, as Escape does, and returns true; otherwise it returns false,
/// and the activity goes to the background rather than throwing the picture away.
#[cfg(target_os = "android")]
pub fn back() -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    if !CAN_CLOSE.load(Relaxed) {
        return false;
    }
    // Only one close per press, even before the event loop has caught up.
    CAN_CLOSE.store(false, Relaxed);
    BACK.store(true, Relaxed);
    if let Ok(proxy) = WAKE.lock()
        && let Some(proxy) = proxy.as_ref()
    {
        let _ = proxy.send_event(());
    }
    true
}

/// Runs Paintrs as an Android activity, from the activity's `android_main`.
#[cfg(target_os = "android")]
pub fn run_android(android: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    if let Some(path) = android.internal_data_path() {
        crate::desktop::set_data_dir(path);
    }
    crate::desktop::set_activity(android.clone());
    let event_loop = match EventLoop::builder().with_android_app(android).build() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("Paintrs: {error}");
            return;
        }
    };
    let mut app = Paint::new();
    app.set_touch(true);
    if let Err(error) = run_loop(event_loop, app) {
        eprintln!("Paintrs: {error}");
    }
}
