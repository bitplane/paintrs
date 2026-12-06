#!/usr/bin/env python3
"""Draws the Play Store icon and feature graphic.

    android/tools/play-graphics.py ~/Downloads/paintrs-play

The icon is the launcher icon as Play shows it: android/tools/palette.svg on the window face,
the same size against its visible part. The feature graphic puts the palette and the name beside
the house from the README screenshot, a picture drawn in Paintrs, in a Windows 98 style window.

Needs Pillow, and ImageMagick with SVG support to draw the palette.
"""
import argparse
import os
import subprocess
import tempfile

from PIL import Image, ImageDraw, ImageFont

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(TOOLS))
SVG = os.path.join(TOOLS, "palette.svg")
SCREENSHOT = os.path.join(ROOT, "assets", "screenshot.png")
# Where the picture sits in the README screenshot.
PICTURE = (76, 53, 796, 533)

# The app's colours, from src/ui.rs.
FACE = (0xCD, 0xCB, 0xD1)
LIGHT = (0xFD, 0xFC, 0xFC)
MID = (0xE9, 0xE7, 0xED)
SHADOW = (0x85, 0x82, 0x8E)
DARK = (0x45, 0x42, 0x4E)
TEXT = (0x1C, 0x1B, 0x24)
CAPTION = (0x22, 0x29, 0x4F)
CAPTION_END = (0x6E, 0x7E, 0xA8)
DESK = (0x8B, 0x89, 0x94)
WHITE = (0xFF, 0xFF, 0xFF)


def font(name, size):
    return ImageFont.truetype(os.path.join(ROOT, "assets", f"LiberationSans-{name}.ttf"), size)


def palette(size):
    """The palette SVG drawn size pixels square, on transparency."""
    with tempfile.TemporaryDirectory() as folder:
        out = os.path.join(folder, "palette.png")
        subprocess.run(["convert", "-background", "none", "-density", "1200", SVG,
                        "-resize", f"{size}x{size}", f"PNG32:{out}"], check=True)
        return Image.open(out).convert("RGBA")


def icon(size=512):
    """Play rounds the corners itself. The launcher shows 72 of the icon's 108 dp, and the palette
    is 58 dp across, so it takes the same share of the store icon."""
    image = Image.new("RGBA", (size, size), FACE + (255,))
    art = palette(round(size * 58 / 72))
    image.alpha_composite(art, ((size - art.width) // 2, (size - art.height) // 2))
    return image.convert("RGB")


def bevel(draw, box, raised=True):
    """A Windows 98 edge: two lines of light and shadow, as Scene::raised and pressed draw it."""
    x0, y0, x1, y1 = box
    outer, inner = ((LIGHT, DARK), (MID, SHADOW)) if raised else ((DARK, LIGHT), (SHADOW, MID))
    for (top, bottom), n in ((outer, 0), (inner, 1)):
        draw.line([(x0 + n, y1 - n), (x0 + n, y0 + n), (x1 - n, y0 + n)], fill=top)
        draw.line([(x0 + n, y1 - n), (x1 - n, y1 - n), (x1 - n, y0 + n)], fill=bottom)


def gradient(image, box, a, b):
    x0, y0, x1, y1 = box
    draw = ImageDraw.Draw(image)
    for x in range(x0, x1):
        t = (x - x0) / max(1, x1 - x0 - 1)
        colour = tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))
        draw.line([(x, y0), (x, y1 - 1)], fill=colour)


def feature(width=1024, height=500):
    image = Image.new("RGBA", (width, height), DESK + (255,))
    draw = ImageDraw.Draw(image)

    # Left: the palette, the name and what it is, on the desktop.
    art = palette(220)
    image.alpha_composite(art, (60, 70))
    draw.text((62, 300), "Paintrs", font=font("Bold", 76), fill=WHITE)
    draw.text((66, 392), "A classic bitmap editor", font=font("Regular", 30), fill=WHITE)

    # Right: a window with the house in it.
    picture = Image.open(SCREENSHOT).convert("RGB").crop(PICTURE)
    # Three quarters size: smoothing keeps its lines even, where dropping every fourth pixel won't.
    picture = picture.resize((picture.width * 3 // 4, picture.height * 3 // 4), Image.LANCZOS)
    left, top = 430, 46
    right, bottom = left + picture.width + 16, top + 34 + picture.height + 12
    draw.rectangle([left, top, right, bottom], fill=FACE)
    bevel(draw, (left, top, right, bottom))
    gradient(image, (left + 4, top + 4, right - 3, top + 30), CAPTION, CAPTION_END)
    draw.text((left + 12, top + 9), "house.png - Paintrs", font=font("Bold", 15), fill=WHITE)
    for symbol, x in (("close", right - 26), ("max", right - 47), ("min", right - 66)):
        box = (x, top + 7, x + 18, top + 25)
        draw.rectangle(box, fill=FACE)
        bevel(draw, box)
        cx, cy = x + 9, top + 16
        if symbol == "close":
            draw.line([(cx - 4, cy - 4), (cx + 4, cy + 4)], fill=TEXT, width=2)
            draw.line([(cx + 4, cy - 4), (cx - 4, cy + 4)], fill=TEXT, width=2)
        elif symbol == "max":
            draw.rectangle([cx - 5, cy - 5, cx + 4, cy + 4], outline=TEXT)
            draw.line([(cx - 5, cy - 4), (cx + 4, cy - 4)], fill=TEXT)
        else:
            draw.rectangle([cx - 4, cy + 3, cx + 2, cy + 4], fill=TEXT)
    frame = (left + 6, top + 34, right - 6, bottom - 6)
    bevel(draw, frame, raised=False)
    image.paste(picture, (frame[0] + 2, frame[1] + 2))
    return image.convert("RGB")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("folder", help="where to write icon-512.png and feature-graphic.png")
    args = parser.parse_args()
    os.makedirs(args.folder, exist_ok=True)
    icon().save(os.path.join(args.folder, "icon-512.png"))
    feature().save(os.path.join(args.folder, "feature-graphic.png"))
    print(f"wrote icon-512.png and feature-graphic.png to {args.folder}")


if __name__ == "__main__":
    main()
