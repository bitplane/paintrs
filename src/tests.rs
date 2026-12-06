use crate::app::{Alert, AlertAction, Command, Dialog, Hit, Paint, Pending};
use crate::editor::{PALETTE, Tool};
use crate::files::{self, Format, Page};
use crate::raster::*;
use std::path::PathBuf;
use winit::keyboard::{Key, NamedKey};

struct Harness {
    paint: Paint,
    frame: Bitmap,
}

impl Harness {
    fn new() -> Self {
        let mut paint = Paint::new();
        paint.recent_file = None;
        paint.recent.clear();
        let mut harness = Self {
            paint,
            frame: Bitmap::new(1000, 700, BLACK),
        };
        harness.render();
        harness
    }

    fn render(&mut self) {
        crate::ui::render(&mut self.paint, &mut self.frame);
    }

    fn click(&mut self, hit: Hit) {
        let &(bounds, _) = self
            .paint
            .hits
            .iter()
            .rev()
            .find(|(_, item)| *item == hit)
            .unwrap_or_else(|| panic!("No visible control for {hit:?}"));
        let q = p(bounds.x + bounds.w / 2, bounds.y + bounds.h / 2);
        self.paint.pointer_moved(q);
        self.paint.pointer_down(false);
        self.paint.pointer_up(false);
        self.render();
    }

    fn drag(&mut self, start: Point, end: Point) {
        let view = self.paint.layout().view;
        let on_screen = |q: Point| p(q.x + view.x, q.y + view.y);
        self.paint.pointer_moved(on_screen(start));
        self.paint.pointer_down(false);
        self.paint.pointer_moved(on_screen(end));
        self.paint.pointer_up(false);
        self.render();
    }

    fn enter(&mut self) {
        self.paint.key(&Key::Named(NamedKey::Enter), None);
        self.render();
    }

    fn artifact(&self, name: &str) {
        if let Some(dir) = std::env::var_os("PAINTRS_QA_DIR") {
            let output = PathBuf::from(dir).join(name);
            files::write_atomic(&output, &files::encode(&self.frame, Format::Png).unwrap())
                .unwrap();
        }
    }
}

#[test]
fn tools_menus_and_text_use_the_same_hit_targets_as_the_desktop() {
    let mut app = Harness::new();
    app.artifact("interface.png");
    assert_eq!(app.paint.editor.tool, Tool::Pencil);
    assert_eq!(app.paint.editor.bitmap().get(p(100, 100)), WHITE);

    app.click(Hit::Color(13));
    app.click(Hit::Tool(Tool::Rectangle));
    app.drag(p(70, 40), p(286, 200));
    assert_eq!(app.paint.editor.bitmap().get(p(70, 100)), PALETTE[13]);
    assert_eq!(app.paint.editor.bitmap().get(p(140, 100)), WHITE);

    app.click(Hit::Tool(Tool::Fill));
    app.click(Hit::Color(23));
    app.drag(p(140, 100), p(140, 100));
    assert_eq!(app.paint.editor.bitmap().get(p(140, 100)), PALETTE[23]);
    assert_eq!(app.paint.editor.bitmap().get(p(55, 100)), WHITE);

    app.click(Hit::Tool(Tool::Select));
    app.drag(p(62, 34), p(295, 208));
    app.drag(p(150, 120), p(170, 130));
    assert_eq!(
        app.paint.editor.selection_bounds().unwrap().origin(),
        p(82, 44)
    );
    app.drag(p(315, 218), p(338, 240));
    assert_eq!(app.paint.editor.selection_bounds().unwrap().w, 257);
    app.enter();
    assert!(app.paint.editor.selection.is_none());

    app.click(Hit::Tool(Tool::Text));
    app.click(Hit::Color(0));
    app.click(Hit::FontSize);
    app.click(Hit::SizeChoice(28));
    app.click(Hit::Bold);
    app.drag(p(368, 53), p(660, 116));
    app.paint.text_input("Paintrs");
    app.click(Hit::Tool(Tool::Pencil));
    assert!(
        app.paint
            .editor
            .bitmap()
            .extract(r(368, 53, 120, 63))
            .pixels
            .iter()
            .any(|&c| c < 0x222222)
    );
    app.artifact("drawing.png");

    app.click(Hit::Menu(2));
    app.click(Hit::MenuZoom);
    app.click(Hit::Invoke(Command::Zoom(4)));
    assert_eq!(app.paint.zoom, 4);
    app.click(Hit::Menu(2));
    app.click(Hit::MenuZoom);
    app.click(Hit::Invoke(Command::Grid));
    assert!(app.paint.grid);

    app.click(Hit::Menu(3));
    app.artifact("image-menu.png");
    app.click(Hit::Invoke(Command::Attributes));
    app.artifact("attributes.png");
    app.paint.text_input("640");
    app.paint.key(&Key::Named(NamedKey::Tab), None);
    app.paint.text_input("360");
    app.enter();
    assert_eq!(app.paint.editor.bitmap().bounds(), r(0, 0, 640, 360));
    app.paint.invoke(Command::Undo);
    assert_eq!(app.paint.editor.bitmap().bounds(), r(0, 0, 720, 480));
}

#[test]
fn dialog_saves_and_reopens_work_and_prompts_before_discarding() {
    let mut app = Harness::new();
    let dir = std::env::temp_dir().join(format!("paintrs-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    let file = dir.join("Saved picture.png");
    app.drag(p(10, 10), p(40, 40));
    app.click(Hit::Menu(0));
    app.click(Hit::Invoke(Command::Save));
    app.paint.text_input(file.to_str().unwrap());
    app.render();
    app.artifact("save-dialog.png");
    app.enter();
    assert_eq!(app.paint.editor.path.as_deref(), Some(file.as_path()));
    assert_eq!(files::open(&file).unwrap().0.get(p(20, 20)), BLACK);
    assert!(!app.paint.editor.dirty());

    app.drag(p(20, 10), p(50, 40));
    app.paint.invoke(Command::New);
    app.render();
    assert!(matches!(
        app.paint.dialog,
        Some(Dialog::Alert(Alert {
            action: AlertAction::Unsaved(_),
            ..
        }))
    ));
    app.click(Hit::ModalAlt);
    assert_eq!(app.paint.editor.bitmap().get(p(20, 20)), WHITE);
    app.paint.invoke(Command::Open);
    app.paint.text_input(file.to_str().unwrap());
    app.enter();
    assert_eq!(app.paint.editor.bitmap().get(p(20, 20)), BLACK);

    app.paint.invoke(Command::ExportPdf);
    let pdf = dir.join("printout.pdf");
    app.paint.text_input(pdf.to_str().unwrap());
    app.enter();
    let data = std::fs::read(&pdf).unwrap();
    assert!(data.starts_with(b"%PDF-1.4"));
    if let Some(qa) = std::env::var_os("PAINTRS_QA_DIR") {
        files::write_atomic(&PathBuf::from(qa).join("printout.pdf"), &data).unwrap();
    }
}

#[test]
fn formats_round_trip_and_indexed_bitmaps_keep_the_requested_depth() {
    let mut bitmap = Bitmap::new(37, 29, WHITE);
    bitmap.fill(r(0, 0, 18, 29), BLACK);
    bitmap.fill(r(21, 7, 10, 13), 0xff0000);
    for format in Format::ALL {
        let bytes =
            files::encode(&bitmap, format).unwrap_or_else(|error| panic!("{format:?}: {error}"));
        let reopened = files::decode(&bytes).unwrap_or_else(|error| panic!("{format:?}: {error}"));
        assert_eq!(reopened.bounds(), bitmap.bounds(), "{format:?}");
        assert!(reopened.get(p(7, 12)) < 0x161616, "{format:?}");
        assert!(reopened.get(p(35, 22)) > 0xe8e8e8, "{format:?}");
        if let Some(depth) = match format {
            Format::Bitmap => Some(24),
            Format::Indexed8 => Some(8),
            Format::Indexed4 => Some(4),
            Format::Monochrome => Some(1),
            _ => None,
        } {
            assert_eq!(bytes[28], depth);
        }
    }
    let mut page = Page {
        landscape: true,
        ..Page::default()
    };
    page.margins[1] = 1.0;
    assert_eq!(page.dimensions(), (792.0, 612.0));
    assert!(files::pdf(&bitmap, &page).unwrap().ends_with(b"%%EOF\n"));
}

#[test]
fn clipboard_png_preserves_a_free_form_selection_mask() {
    let mut selection = Bitmap::new(8, 5, HOLE);
    selection.fill(r(2, 1, 3, 3), 0x225577);
    let payload = files::encode_clipboard(&selection).unwrap();
    assert_eq!(files::decode_clipboard(&payload).unwrap(), selection);
    assert_eq!(files::decode(&payload).unwrap().get(p(0, 0)), WHITE);
}

/// Phone and tablet screens in UI pixels, portrait and landscape, at about one per dp.
const SCREENS: [(i32, i32); 8] = [
    (360, 800),
    (800, 360),
    (340, 720),
    (720, 340),
    (411, 914),
    (914, 411),
    (800, 1280),
    (1280, 800),
];

/// The smallest of those screens, where dialogs are hardest to fit; tablets have room to spare.
const PHONES: [(i32, i32); 4] = [(360, 800), (800, 360), (340, 720), (720, 340)];

fn touch_harness(w: i32, h: i32) -> Harness {
    let mut harness = Harness::new();
    harness.frame = Bitmap::new(w, h, BLACK);
    harness.paint.dims = p(w, h);
    harness.paint.set_touch(true);
    harness.paint.desktop_commands = false;
    harness.paint.sharing = true;
    harness.render();
    harness
}

fn rects(harness: &Harness, wanted: impl Fn(&Hit) -> bool) -> Vec<Rect> {
    let hits = &harness.paint.hits;
    hits.iter()
        .filter(|(_, hit)| wanted(hit))
        .map(|(rect, _)| *rect)
        .collect()
}

/// PAINTRS_SHOTS=folder saves what the touch tests saw, to look at.
fn shot(harness: &Harness, name: &str) {
    if let Some(folder) = std::env::var_os("PAINTRS_SHOTS") {
        let png = files::encode(&harness.frame, Format::Png).unwrap();
        std::fs::write(PathBuf::from(folder).join(format!("{name}.png")), png).unwrap();
    }
}

#[test]
fn touch_layout_keeps_controls_finger_sized_and_on_screen() {
    for (w, h) in SCREENS {
        let mut harness = touch_harness(w, h);
        for tool in [Tool::Pencil, Tool::Text, Tool::Brush] {
            harness
                .paint
                .editor
                .set_tool(tool, &mut harness.paint.fonts);
            harness.render();
            shot(&harness, &format!("touch-{w}x{h}-{tool:?}"));
            let frame = r(0, 0, w, h);
            let inside = |rect: Rect| rect.intersect(frame) == rect;
            let tools = rects(&harness, |hit| matches!(hit, Hit::Tool(_)));
            let colors = rects(&harness, |hit| matches!(hit, Hit::Color(_)));
            let menus = rects(&harness, |hit| matches!(hit, Hit::Menu(_)));
            let view = rects(&harness, |hit| *hit == Hit::Canvas)[0];
            assert_eq!(tools.len(), Tool::ALL.len());
            assert_eq!(colors.len(), PALETTE.len());
            for rect in tools.iter().chain(&colors).chain(&menus) {
                assert!(inside(*rect), "{w}x{h}: {rect:?} is off screen");
                assert!(
                    rect.w >= 24 && rect.h >= 26,
                    "{w}x{h}: {rect:?} is too small to touch"
                );
                assert!(
                    rect.intersect(view).w <= 0 || rect.intersect(view).h <= 0,
                    "{w}x{h}: {rect:?} covers the picture"
                );
            }
            for rect in &tools {
                assert!(rect.w >= 30 && rect.h >= 30, "{w}x{h}: tool {rect:?}");
            }
            for rect in rects(&harness, |hit| {
                matches!(
                    hit,
                    Hit::Width(_) | Hit::Brush(_) | Hit::Opaque(_) | Hit::Fill(_)
                )
            }) {
                assert!(inside(rect), "{w}x{h}: option {rect:?} is off screen");
                assert!(rect.h >= 26, "{w}x{h}: option {rect:?} is too small");
            }
            for (i, a) in tools.iter().chain(&colors).enumerate() {
                for b in tools.iter().chain(&colors).skip(i + 1) {
                    let both = a.intersect(*b);
                    assert!(both.w <= 0 || both.h <= 0, "{w}x{h}: {a:?} overlaps {b:?}");
                }
            }
            assert!(view.w >= 150 && view.h >= 150, "{w}x{h}: picture {view:?}");
        }
    }
}

#[test]
fn touch_menus_fit_the_screen_with_finger_sized_rows() {
    for (w, h) in SCREENS {
        let mut harness = touch_harness(w, h);
        for menu in 0..6 {
            harness.paint.menu = None;
            harness.paint.zoom_menu = false;
            harness.render();
            harness.click(Hit::Menu(menu));
            if menu == 2 {
                harness.click(Hit::MenuZoom);
            }
            shot(&harness, &format!("menu-{w}x{h}-{menu}"));
            let rows = rects(&harness, |hit| {
                matches!(hit, Hit::Invoke(_) | Hit::MenuZoom)
            });
            assert!(!rows.is_empty());
            for rect in rows {
                assert!(
                    rect.intersect(r(0, 0, w, h)) == rect,
                    "{w}x{h} menu {menu}: {rect:?} is off screen"
                );
                assert!(rect.h >= 28, "{w}x{h} menu {menu}: {rect:?} is too short");
            }
        }
    }
}

#[test]
fn back_closes_what_is_open_and_then_has_nothing_to_close() {
    let mut harness = touch_harness(800, 360);
    assert!(!harness.paint.can_close());
    harness.click(Hit::Menu(0));
    assert!(harness.paint.can_close());
    harness.paint.key(&Key::Named(NamedKey::Escape), None);
    assert!(!harness.paint.can_close());
    harness.paint.invoke(Command::SelectAll);
    assert!(harness.paint.can_close());
    harness.paint.key(&Key::Named(NamedKey::Escape), None);
    assert!(!harness.paint.can_close());
}

/// Opens each dialog a phone offers, by name for the pictures the tests save.
fn touch_dialogs(harness: &mut Harness, mut check: impl FnMut(&mut Harness, &str)) {
    let commands = [
        ("open", Command::Open),
        ("save", Command::SaveAs),
        ("copy-to", Command::CopyTo),
        ("paste-from", Command::PasteFrom),
        ("pdf", Command::ExportPdf),
        ("attributes", Command::Attributes),
        ("turn", Command::Turn),
        ("stretch", Command::Stretch),
        ("colors", Command::Colors),
        ("zoom", Command::Zoom(0)),
        ("help", Command::Help),
        ("about", Command::About),
    ];
    for (name, command) in commands {
        harness.paint.invoke(Command::SelectAll);
        harness.paint.invoke(command);
        assert!(harness.paint.dialog.is_some(), "{name} didn't open");
        harness.render();
        check(harness, name);
        harness.paint.dialog = None;
    }
    harness.paint.dialog = Some(Dialog::Alert(Alert {
        title: "Paintrs",
        message: "Do you want to save changes to this picture?".into(),
        action: AlertAction::Unsaved(Pending::New),
    }));
    harness.render();
    check(harness, "alert");
    harness.paint.dialog = None;
}

#[test]
fn touch_dialogs_fit_the_screen_with_finger_sized_controls() {
    for (w, h) in PHONES {
        let mut harness = touch_harness(w, h);
        touch_dialogs(&mut harness, |harness, name| {
            shot(harness, &format!("dialog-{w}x{h}-{name}"));
            let frame = r(0, 0, w, h);
            let hits = rects(harness, |_| true);
            assert!(!hits.is_empty());
            for (i, rect) in hits.iter().enumerate() {
                assert_eq!(
                    rect.intersect(frame),
                    *rect,
                    "{w}x{h} {name}: {rect:?} is off screen"
                );
                assert!(
                    rect.w >= 26 && rect.h >= 26,
                    "{w}x{h} {name}: {rect:?} is too small to touch"
                );
                for other in &hits[i + 1..] {
                    let both = rect.intersect(*other);
                    assert!(
                        both.w <= 0 || both.h <= 0,
                        "{w}x{h} {name}: {rect:?} overlaps {other:?}"
                    );
                }
            }
            for hit in [Hit::ModalAccept, Hit::ModalCancel, Hit::Field(0)] {
                for rect in rects(harness, |item| *item == hit) {
                    assert!(
                        rect.h >= 32,
                        "{w}x{h} {name}: {hit:?} {rect:?} is too short"
                    );
                }
            }
        });
    }
}

#[test]
fn touch_dialogs_keep_the_field_being_typed_in_above_the_keyboard() {
    for (w, h) in PHONES {
        let mut harness = touch_harness(w, h);
        for (command, field) in [
            (Command::SaveAs, 1),
            (Command::Attributes, 1),
            (Command::Colors, 3),
            (Command::Zoom(0), 0),
        ] {
            harness.paint.invoke(command);
            harness.render();
            assert!(!harness.paint.keyboard_request);
            harness.click(Hit::Field(field));
            assert!(harness.paint.keyboard_request, "{w}x{h} {command:?}");
            harness.paint.keyboard_request = false;
            // A phone's keyboard takes a little under half the screen upright, more on its side.
            harness.paint.keyboard = if w > h { h * 3 / 5 } else { h * 2 / 5 };
            harness.render();
            shot(&harness, &format!("keyboard-{w}x{h}-{command:?}"));
            let visible = h - harness.paint.keyboard;
            let rect = rects(&harness, |hit| *hit == Hit::Field(field))[0];
            assert!(
                rect.y >= 0 && rect.bottom() <= visible,
                "{w}x{h} {command:?}: field {rect:?} is under the keyboard at {visible}"
            );
            // Typing still reaches the field, and the dialog still answers taps where it is.
            harness.click(Hit::Field(field));
            harness.paint.keyboard_request = false;
            harness.paint.keyboard = 0;
            harness.paint.dialog = None;
            harness.render();
        }
    }
}

#[test]
fn share_is_on_the_file_menu_only_where_the_platform_can_share() {
    let mut harness = Harness::new();
    harness.click(Hit::Menu(0));
    assert!(rects(&harness, |hit| *hit == Hit::Invoke(Command::Share)).is_empty());
    assert_eq!(harness.paint.sharing, cfg!(target_os = "android"));
    let mut harness = touch_harness(360, 800);
    harness.click(Hit::Menu(0));
    assert_eq!(
        rects(&harness, |hit| *hit == Hit::Invoke(Command::Share)).len(),
        1
    );
}

#[test]
fn a_picture_from_the_gallery_opens_under_its_own_name_or_pastes() {
    let mut picture = Bitmap::new(30, 20, WHITE);
    picture.fill(r(0, 0, 10, 10), 0x2244aa);
    let png = files::encode(&picture, Format::Png).unwrap();
    let mut harness = Harness::new();
    harness
        .paint
        .picked(Ok((png.clone(), "IMG_0042.png".into())), false);
    assert_eq!(harness.paint.title(), "IMG_0042.png - Paintrs");
    assert_eq!(harness.paint.editor.bitmap(), &picture);
    assert_eq!(harness.paint.editor.path, None);
    harness.paint.invoke(Command::SaveAs);
    let Some(Dialog::File(file)) = &harness.paint.dialog else {
        panic!("Save As didn't open");
    };
    assert_eq!(file.name.value, "IMG_0042");
    assert_eq!(file.format, Format::Png);
    harness.paint.dialog = None;

    harness.paint.invoke(Command::New);
    harness.paint.picked(Ok((png, "IMG_0042.png".into())), true);
    assert_eq!(harness.paint.title(), "Untitled - Paintrs");
    assert!(harness.paint.editor.selection.is_some());

    harness.paint.picked(Err("gone".into()), false);
    assert!(matches!(harness.paint.dialog, Some(Dialog::Alert(_))));
}

#[test]
fn photos_turn_the_way_their_camera_says_is_up() {
    // A 4 by 2 picture with a dark top-left corner, tagged to be turned a quarter clockwise.
    let mut picture = image::RgbImage::from_pixel(4, 2, image::Rgb([255, 255, 255]));
    picture.put_pixel(0, 0, image::Rgb([0, 0, 0]));
    let mut jpeg = Vec::new();
    picture
        .write_to(
            &mut std::io::Cursor::new(&mut jpeg),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    let exif: &[u8] = &[
        b'E', b'x', b'i', b'f', 0, 0, // Exif header
        b'M', b'M', 0, 42, 0, 0, 0, 8, // big-endian TIFF, first directory at 8
        0, 1, // one entry: orientation, a short, value 6
        0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, //
        0, 0, 0, 0, // no more directories
    ];
    let length = (exif.len() + 2) as u16;
    let mut tagged = vec![0xff, 0xd8, 0xff, 0xe1];
    tagged.extend(length.to_be_bytes());
    tagged.extend(exif);
    tagged.extend(&jpeg[2..]);
    let (bitmap, format) = files::read(&tagged, std::path::Path::new("photo.jpg")).unwrap();
    assert_eq!(format, Format::Jpeg);
    assert_eq!((bitmap.w, bitmap.h), (2, 4));
    // The top-left corner is now at the top right, near enough for JPEG.
    assert!(bitmap.get(p(1, 0)) & 0xff < 0x80);
    assert!(bitmap.get(p(0, 3)) & 0xff > 0x80);
}
