#!/usr/bin/env python3
"""Draws the launcher icon from the logo in src/ui.rs, so the two never drift apart.

    android/tools/icon.py

Writes the adaptive icon's layers to android/app/src/main/res: the logo's pixels as 4dp squares
on the window face colour, and a single-colour copy for themed icons.
"""
import os
import re

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RES = os.path.join(ROOT, "android", "app", "src", "main", "res")
PIXEL = 4.0
FACE = "#FFCDCBD1"


def logo():
    source = open(os.path.join(ROOT, "src", "ui.rs")).read()
    rows = re.search(r"const LOGO: &\[&str\] = &\[(.*?)\];", source, re.S).group(1)
    colours = dict(
        (ch, "#FF" + hex_.upper())
        for ch, hex_ in re.findall(r"b'(.)' => (?:0x([0-9a-f]{6})|OUTLINE)", source)
        if hex_
    )
    colours["#"] = "#FF" + re.search(r"const OUTLINE: Color = 0x([0-9a-f]{6})", source).group(1).upper()
    colours["w"] = "#FFFFFFFF"
    return re.findall(r'"([^"]*)"', rows), colours


def paths(rows, colours):
    width, height = max(map(len, rows)), len(rows)
    left, top = 54 - width * PIXEL / 2, 54 - height * PIXEL / 2
    by_colour = {}
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            if ch in colours:
                by_colour.setdefault(colours[ch], []).append(
                    f"M{left + x * PIXEL:g},{top + y * PIXEL:g}h{PIXEL:g}v{PIXEL:g}h{-PIXEL:g}z")
    return by_colour


def vector(comment, body):
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- {comment} Made by android/tools/icon.py. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
{body}</vector>
"""


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(text)


def main():
    rows, colours = logo()
    by_colour = paths(rows, colours)
    drawable = os.path.join(RES, "drawable")
    write(os.path.join(drawable, "ic_launcher_background.xml"), vector(
        "The icon's background: the window face.",
        f'    <path android:fillColor="{FACE}" android:pathData="M0,0h108v108h-108z" />\n'))
    write(os.path.join(drawable, "ic_launcher_foreground.xml"), vector(
        "The Paintrs logo, a pixel at a time.",
        "".join(f'    <path android:fillColor="{c}" android:pathData="{"".join(d)}" />\n'
                for c, d in by_colour.items())))
    write(os.path.join(drawable, "ic_launcher_monochrome.xml"), vector(
        "The logo's outline, for themed icons.",
        f'    <path android:fillColor="#FF000000" android:pathData="{"".join(by_colour[colours["#"]])}" />\n'))
    write(os.path.join(RES, "mipmap-anydpi", "ic_launcher.xml"), """<?xml version="1.0" encoding="utf-8"?>
<!-- Made by android/tools/icon.py: the Paintrs logo on the window face. -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />
</adaptive-icon>
""")


if __name__ == "__main__":
    main()
