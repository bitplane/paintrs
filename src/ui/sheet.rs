//! Dialogs laid out for fingers. The desktop's dialogs are up to 530 pixels wide with 25-pixel
//! buttons: too wide for a phone held upright and too small to tap. These draw the same controls,
//! with the same hits, in rows tall enough to touch and boxes sized to the screen. Page Setup
//! and Print, which a phone doesn't offer, keep their desktop layouts.

use super::*;
use crate::app::{Alert, FileBox};

/// The height of a button, field or option row.
const ROW: i32 = 36;
const GAP: i32 = 8;
/// Between the box's edge and its controls.
const PAD: i32 = 12;
/// From the top of the box to its first control, below the caption.
const TOP: i32 = 50;
/// The caption bar.
const CAPTION_HEIGHT: i32 = 32;
/// A line of the file list.
const ENTRY: i32 = 32;
/// The width of an action button, such as OK or Cancel.
const ACTION: i32 = 100;
/// A line of problem text above the action buttons.
const PROBLEM: i32 = 16;
/// The box's height besides its controls: caption, problem line, action buttons and edges.
const FRAME: i32 = TOP + GAP + PROBLEM + GAP + ROW + PAD;

const TOUCH_NOTES: [&str; 4] = [
    "Choose a tool, then draw with a finger in the foreground color. Tap a color to draw with it, or touch and hold a color to make it the background color.\n\nThe panel beside the tools chooses a brush, line width or fill style. For a curve, drag the straight line first, then drag each of its two bends. To type, drag a text box, then tap outside it to apply the text.",
    "Drag with Select to choose a rectangle, or trace a shape with Free-Form Select. Drag inside the selection to move it. Copy and Paste on the Edit menu make copies.\n\nDraw Opaque decides whether the background color moves with the selection. Copy To and Paste From exchange part of a picture with a file.",
    "Attributes changes the size of the picture or makes it black and white. The handles on its edges resize it too. Stretch/Skew scales the pixels instead.\n\nOpen and Paste From choose a picture from your photos. Saved pictures go in Pictures/Paintrs, where the gallery finds them, and Share sends the picture to another app.",
    "Pinch with two fingers to zoom, and drag with two fingers to move around the picture.\n\nBack closes a menu or dialog, or cancels an unfinished selection, shape or text box. With nothing open it leaves Paintrs, which keeps the picture for when you come back.",
];

/// Draws `dialog` for touch, or returns false to leave it to the desktop layout.
pub(super) fn dialog(s: &mut Scene, app: &Paint, l: &Layout, dialog: &Dialog) -> bool {
    match dialog {
        Dialog::File(file) => file_box(s, app, l, file),
        Dialog::Form(form) => return form_box(s, app, l, form),
        Dialog::Alert(alert) => alert_box(s, l, alert),
        Dialog::Help(tab) => help(s, l, *tab),
        Dialog::About => about(s, l),
        Dialog::Preview => return false,
    }
    true
}

/// A box `w` by `h`, or as wide as fits, in the middle of the screen.
fn centred(l: &Layout, w: i32, h: i32) -> Rect {
    let w = w.min(l.frame.w - 16);
    r((l.frame.w - w) / 2, ((l.frame.h - h) / 2).max(0), w, h)
}

/// Draws the box with its caption and close button.
fn sheet(s: &mut Scene, b: Rect, title: &str) {
    s.fill(r(b.x + 5, b.y + 5, b.w, b.h), DARK);
    s.raised(b, FACE);
    s.edge(b.inset(2), FACE, FACE);
    let head = r(b.x + 4, b.y + 4, b.w - 8, CAPTION_HEIGHT);
    s.gradient(head, CAPTION, CAPTION_END);
    s.text(
        r(head.x + 8, head.y, head.w - 60, head.h),
        title,
        WHITE,
        BOLD,
    );
    s.button(
        r(head.right() - 46, head.y + 3, 43, head.h - 6),
        "×",
        Hit::ModalClose,
        false,
    );
}

/// The left edge, top and width of the box's controls.
fn content(b: Rect) -> (i32, i32, i32) {
    (b.x + PAD, b.y + TOP, b.w - 2 * PAD)
}

/// Buttons along the bottom right of the box, the first one the default, with any problem
/// above them.
fn actions(s: &mut Scene, b: Rect, problem: &str, buttons: &[(&str, Hit)]) {
    let n = buttons.len() as i32;
    let w = ((b.w - 2 * PAD - (n - 1) * GAP) / n).min(ACTION);
    let y = b.bottom() - PAD - ROW;
    let mut x = b.right() - PAD - n * w - (n - 1) * GAP;
    for (i, (label, hit)) in buttons.iter().enumerate() {
        s.button(r(x, y, w, ROW), label, *hit, i == 0);
        x += w + GAP;
    }
    if !problem.is_empty() {
        let (x, _, w) = content(b);
        s.text(
            r(x, y - GAP - PROBLEM, w, PROBLEM),
            problem,
            0x8a2333,
            SMALL,
        );
    }
}

fn alert_box(s: &mut Scene, l: &Layout, alert: &Alert) {
    let b = centred(l, 420, FRAME + 80);
    sheet(s, b, alert.title);
    let (x, y, w) = content(b);
    let dismiss = matches!(alert.action, AlertAction::Dismiss);
    alert_icon(s, r(x, y + 4, 32, 32), dismiss);
    s.wrapped(r(x + 46, y + 4, w - 46, 80), &alert.message, TEXT);
    let buttons: &[(&str, Hit)] = match alert.action {
        AlertAction::Dismiss => &[("OK", Hit::ModalAccept)],
        AlertAction::Unsaved(_) => &[
            ("Yes", Hit::ModalAccept),
            ("No", Hit::ModalAlt),
            ("Cancel", Hit::ModalCancel),
        ],
        _ => &[("Yes", Hit::ModalAccept), ("No", Hit::ModalCancel)],
    };
    actions(s, b, "", buttons);
}

fn about(s: &mut Scene, l: &Layout) {
    let b = centred(l, 340, FRAME + 76);
    sheet(s, b, "About Paintrs");
    let (x, y, w) = content(b);
    s.sprite(p(x + 4, y + 10), LOGO);
    s.text(
        r(x + 30, y, w - 30, 36),
        "Paintrs",
        OUTLINE,
        TextStyle { size: 24, ..BOLD },
    );
    s.wrapped(r(x + 4, y + 42, w - 4, 34), ABOUT, TEXT);
    actions(s, b, "", &[("OK", Hit::ModalAccept)]);
}

fn help(s: &mut Scene, l: &Layout, current: usize) {
    let b = centred(l, 600, (l.frame.h - 16).min(520));
    sheet(s, b, "Paintrs Help");
    let (x, y, w) = content(b);
    for (i, label) in ["Drawing", "Selections", "Pictures", "Touch"]
        .into_iter()
        .enumerate()
    {
        let (left, right) = (w * i as i32 / 4, w * (i as i32 + 1) / 4);
        s.button(
            r(x + left, y, right - left, ROW),
            label,
            Hit::HelpTab(i),
            i == current,
        );
    }
    let notes = r(x, y + ROW, w, b.bottom() - PAD - ROW - GAP - (y + ROW));
    s.pressed(notes, WHITE);
    s.wrapped(notes.inset(10), TOUCH_NOTES[current.min(3)], TEXT);
    actions(s, b, "", &[("Close", Hit::ModalAccept)]);
}

/// Where the file box's controls go: one column on a narrow screen, and on a wide one the list
/// on the left with the name, type and buttons beside it.
struct FileLayout {
    b: Rect,
    folder: Rect,
    up: Rect,
    home: Rect,
    list: Rect,
    rows: usize,
    name: Rect,
    accept: Rect,
    kind: Rect,
    cancel: Rect,
    problem: Rect,
}

impl FileLayout {
    fn new(l: &Layout) -> Self {
        let wide = l.frame.w > l.frame.h;
        let side = 4 * ROW + 3 * GAP;
        let fixed = if wide {
            TOP + ROW + GAP + 4 + PROBLEM + PAD
        } else {
            TOP + ROW + GAP + GAP + ROW + GAP + ROW + 4 + PROBLEM + PAD
        };
        // As many files as fit, up to the desktop's eleven.
        let list_h = (l.frame.h - 16 - fixed)
            .min(FILE_ROWS as i32 * ENTRY + 6)
            .max(if wide { side } else { 2 * ENTRY + 6 });
        let b = centred(l, if wide { 640 } else { 480 }, fixed + list_h);
        let (x, y, w) = content(b);
        let folder = r(x, y, w - 2 * (ROW + GAP), ROW);
        let up = r(folder.right() + GAP, y, ROW, ROW);
        let home = r(up.right() + GAP, y, ROW, ROW);
        let top = y + ROW + GAP;
        let (list, name, accept, kind, cancel);
        if wide {
            let column = 200.min(w / 3);
            list = r(x, top, w - column - GAP, list_h);
            let cx = list.right() + GAP;
            name = r(cx, top, column, ROW);
            kind = r(cx, top + ROW + GAP, column, ROW);
            accept = r(cx, top + 2 * (ROW + GAP), column, ROW);
            cancel = r(cx, top + 3 * (ROW + GAP), column, ROW);
        } else {
            list = r(x, top, w, list_h);
            name = r(x, list.bottom() + GAP, w - ACTION - GAP, ROW);
            accept = r(name.right() + GAP, name.y, ACTION, ROW);
            kind = r(x, name.bottom() + GAP, name.w, ROW);
            cancel = r(accept.x, kind.y, ACTION, ROW);
        }
        Self {
            b,
            folder,
            up,
            home,
            list,
            rows: ((list_h - 6) / ENTRY).max(1) as usize,
            name,
            accept,
            kind,
            cancel,
            problem: r(x, b.bottom() - PAD - PROBLEM, w, PROBLEM),
        }
    }
}

/// How many files the touch file box shows at once.
pub(super) fn file_rows(l: &Layout) -> usize {
    FileLayout::new(l).rows
}

fn file_box(s: &mut Scene, app: &Paint, l: &Layout, file: &FileBox) {
    let f = FileLayout::new(l);
    sheet(s, f.b, file.mode.title());
    field(
        s,
        f.folder,
        &file.folder_field,
        file.focus == 0,
        app.caret,
        0,
    );
    s.button(f.up, "↑", Hit::FileUp, false);
    s.button(f.home, "⌂", Hit::FileHome, false);

    let list = f.list;
    s.pressed(list, WHITE);
    let bar = r(list.right() - 2 - 28, list.y + 2, 28, list.h - 4);
    for (n, entry) in file
        .entries
        .iter()
        .enumerate()
        .skip(file.offset)
        .take(f.rows)
    {
        let row = r(
            list.x + 3,
            list.y + 3 + (n - file.offset) as i32 * ENTRY,
            bar.x - list.x - 4,
            ENTRY,
        );
        file_entry(s, row, entry, file.selected == Some(n));
        s.register(row, Hit::FileEntry(n));
    }
    if file.entries.is_empty() {
        s.text(
            r(list.x + 8, list.y + 5, list.w - 40, ENTRY),
            "This folder is empty.",
            DISABLED,
            NORMAL,
        );
    }
    // The arrows turn a page at a time: there's no wheel to scroll with.
    s.checkered(bar, 0xd3d0db, 0xe6e3eb);
    let more = file.entries.len() > f.rows;
    let page = f.rows.saturating_sub(1).max(1) as i32;
    for (y, direction, hit) in [
        (bar.y, 3, Hit::Scroll(0, -page)),
        (bar.bottom() - bar.w, 2, Hit::Scroll(0, page)),
    ] {
        let area = r(bar.x, y, bar.w, bar.w);
        s.raised(area, FACE);
        arrow(s, area, direction, if more { TEXT } else { SHADOW });
        if more {
            s.register(area, hit);
        }
    }
    if more {
        let track = bar.h - 2 * bar.w;
        let h = (track * f.rows as i32 / file.entries.len() as i32).max(bar.w);
        let shift = (track - h) * file.offset as i32 / (file.entries.len() - f.rows) as i32;
        s.raised(r(bar.x, bar.y + bar.w + shift, bar.w, h), FACE);
    }

    field(s, f.name, &file.name, file.focus == 1, app.caret, 1);
    s.button(
        f.accept,
        if file.mode.saving() { "Save" } else { "Open" },
        Hit::ModalAccept,
        true,
    );
    s.pressed(f.kind, WHITE);
    s.text(
        r(f.kind.x + 6, f.kind.y, f.kind.w - 40, f.kind.h),
        file_type(file),
        TEXT,
        NORMAL,
    );
    if matches!(file.mode, FileMode::Save | FileMode::CopyTo) {
        let button = r(f.kind.right() - 30, f.kind.y + 2, 28, f.kind.h - 4);
        s.raised(button, FACE);
        arrow(s, button, 2, TEXT);
        s.register(f.kind, Hit::FileFormat);
    }
    s.button(f.cancel, "Cancel", Hit::ModalCancel, false);
    if !file.problem.is_empty() {
        s.text(f.problem, &file.problem, 0x8a2333, SMALL);
    }
    if file.dropdown {
        // Below the type box if there's room, else above it, else as low as fits.
        let h = Format::ALL.len() as i32 * ENTRY + 4;
        let y = if f.kind.bottom() + h <= l.frame.h {
            f.kind.bottom()
        } else if f.kind.y - h >= 0 {
            f.kind.y - h
        } else {
            (l.frame.h - h).max(0)
        };
        let pop = r(f.kind.x, y, f.kind.w, h);
        s.raised(pop, FACE);
        for (n, format) in Format::ALL.into_iter().enumerate() {
            let row = r(pop.x + 2, pop.y + 2 + n as i32 * ENTRY, pop.w - 4, ENTRY);
            let on = format == file.format;
            if on {
                s.fill(row, SELECT);
            }
            s.text(
                r(row.x + 6, row.y, row.w - 12, row.h),
                format.label(),
                if on { WHITE } else { TEXT },
                NORMAL,
            );
            s.register(row, Hit::Format(format));
        }
    }
}

fn form_box(s: &mut Scene, app: &Paint, l: &Layout, form: &Form) -> bool {
    let wide = l.frame.w > l.frame.h;
    let caret = app.caret;
    let (w, height) = match form.kind {
        FormKind::Attributes => (400, 20 + GAP + 4 * ROW + 3 * GAP),
        FormKind::Turn => (360, 5 * ROW),
        FormKind::Stretch => (400, 4 * ROW + 3 * GAP),
        FormKind::Colors if wide => (600, 6 * 32 - 4),
        FormKind::Colors => (420, 6 * 32 - 4 + GAP + 4 * (ROW + 4) - 4 + GAP + 32),
        FormKind::Zoom => (360, ROW),
        FormKind::Page | FormKind::Print => return false,
    };
    let b = centred(l, w, FRAME + height);
    sheet(s, b, form.kind.title());
    let (x, y, w) = content(b);
    match form.kind {
        FormKind::Attributes => {
            let bmp = app.editor.bitmap();
            s.text(
                r(x, y, w, 20),
                &format!("The picture is {} × {} pixels.", bmp.w, bmp.h),
                TEXT,
                SMALL,
            );
            let mut top = y + 20 + GAP;
            for (i, label) in ["Width:", "Height:"].into_iter().enumerate() {
                labeled_field(s, form, i, r(x, top, w, ROW), label, 120, caret);
                top += ROW + GAP;
            }
            let units = ["Pixels", "Inches", "Centimeters"];
            for (i, label) in units.into_iter().enumerate() {
                let (left, right) = (w * i as i32 / 3, w * (i as i32 + 1) / 3);
                let rect = r(x + left, top, right - left, ROW);
                radio(s, rect, label, 8 + i, form.options[1] == i);
            }
            top += ROW + GAP;
            for (i, label) in ["Colors", "Black and white"].into_iter().enumerate() {
                let rect = r(x + w * i as i32 / 2, top, w / 2, ROW);
                radio(s, rect, label, i, form.options[0] == i);
            }
        }
        FormKind::Turn => {
            for (i, label) in [
                "Flip horizontal",
                "Flip vertical",
                "Rotate 90° clockwise",
                "Rotate 180°",
                "Rotate 270° clockwise",
            ]
            .into_iter()
            .enumerate()
            {
                let rect = r(x, y + i as i32 * ROW, w, ROW);
                radio(s, rect, label, i, form.options[0] == i);
            }
        }
        FormKind::Stretch => {
            for (i, (label, unit)) in [
                ("Stretch horizontal:", "%"),
                ("Stretch vertical:", "%"),
                ("Skew horizontal:", "degrees"),
                ("Skew vertical:", "degrees"),
            ]
            .into_iter()
            .enumerate()
            {
                let rect = r(x, y + i as i32 * (ROW + GAP), w - 64, ROW);
                labeled_field(s, form, i, rect, label, 90, caret);
                s.text(r(rect.right() + 8, rect.y, 56, ROW), unit, TEXT, SMALL);
            }
        }
        FormKind::Colors => {
            let mut samples = Vec::from(EGA);
            samples.extend(crate::editor::PALETTE);
            let size = if wide { 30 } else { (w - 7 * 4) / 8 };
            for (n, color) in samples.into_iter().enumerate() {
                let q = r(
                    x + (n % 8) as i32 * (size + 4),
                    y + (n / 8) as i32 * 32,
                    size,
                    28,
                );
                s.pressed(q, color);
                s.register(q, Hit::ColorSample(color));
            }
            let (fx, fy, fw) = if wide {
                let left = 8 * (size + 4) + 12;
                (x + left, y, w - left)
            } else {
                (x, y + 6 * 32 - 4 + GAP, w)
            };
            for (i, label) in ["Red:", "Green:", "Blue:", "Hex:"].into_iter().enumerate() {
                let rect = r(fx, fy + i as i32 * (ROW + 4), fw, ROW);
                labeled_field(s, form, i, rect, label, 100, caret);
            }
            let swatch = r(fx, fy + 4 * (ROW + 4), fw, if wide { 28 } else { 32 });
            s.pressed(swatch, form_color(form).unwrap_or(FACE));
        }
        FormKind::Zoom => {
            labeled_field(
                s,
                form,
                0,
                r(x, y, w, ROW),
                "Magnification (%):",
                100,
                caret,
            );
        }
        FormKind::Page | FormKind::Print => unreachable!(),
    }
    actions(
        s,
        b,
        &form.problem,
        &[("OK", Hit::ModalAccept), ("Cancel", Hit::ModalCancel)],
    );
    true
}

/// Draws the dialog above the on-screen keyboard: in the middle of what the keyboard leaves if
/// it fits, otherwise moved up so the field being typed in is just above the keyboard.
pub(super) fn above_keyboard(
    s: &mut Scene,
    l: &Layout,
    focus: Option<usize>,
    draw: impl FnOnce(&mut Scene),
) {
    let mut layer = Bitmap::new(l.frame.w, l.frame.h, HOLE);
    let mut hits = Vec::new();
    draw(&mut Scene {
        bitmap: &mut layer,
        fonts: s.fonts,
        hits: &mut hits,
    });
    let drawn = |y: &i32| (0..layer.w).any(|x| layer.get(p(x, *y)) != HOLE);
    let (Some(top), Some(bottom)) = (
        (0..layer.h).find(drawn),
        (0..layer.h).rev().find(drawn).map(|y| y + 1),
    ) else {
        return;
    };
    let visible = l.frame.h - l.keyboard;
    let shift = if bottom - top + 2 * GAP <= visible {
        (visible - (bottom - top)) / 2 - top
    } else {
        // Show the bottom of the box, with its buttons, unless that hides the field.
        let whole = visible - GAP - bottom;
        let field = focus
            .and_then(|i| hits.iter().find(|(_, hit)| *hit == Hit::Field(i)))
            .map(|(rect, _)| *rect);
        match field {
            Some(field) if field.y + whole < GAP => visible - GAP - field.bottom(),
            _ => whole,
        }
    };
    s.bitmap.blit(&layer, p(0, shift), None);
    for (rect, hit) in hits {
        s.register(r(rect.x, rect.y + shift, rect.w, rect.h), hit);
    }
}
