#!/usr/bin/env python3
"""Draws the launcher icon: Noto Emoji's artist palette, 🎨, from android/tools/palette.svg.

    android/tools/icon.py

Writes the adaptive icon's layers to android/app/src/main/res as vector drawables, the SVG's
paths unchanged, so the icon is sharp at every density. android/tools/play-graphics.py draws the
store graphics from the same file.
"""
import os
import re

TOOLS = os.path.dirname(os.path.abspath(__file__))
RES = os.path.join(os.path.dirname(TOOLS), "app", "src", "main", "res")
SVG = os.path.join(TOOLS, "palette.svg")
# Behind the palette: the window face of the app's Windows 98 look.
BACKGROUND = "#CDCBD1"
# The SVG's 128 units take 58 of the icon's 108 dp, well inside the 66 dp circle a launcher may
# crop the icon to.
SIZE = 58.0
# Paint on the palette, punched out of its silhouette for the single-colour themed icon.
PAINT = {"#EEEEEE", "#2686C6", "#FFEE58", "#7CB342", "#F44336"}


def paths():
    """The SVG's (colour, path data) pairs, bottom first."""
    source = open(SVG).read()
    return [
        (colour.upper(), re.sub(r"\s+", " ", data).strip())
        for colour, data in re.findall(r'<path style="fill:(#[0-9A-Fa-f]{6});" d="([^"]+)"', source)
    ]


def vector(comment, body):
    scale = SIZE / 128
    offset = (108 - SIZE) / 2
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- {comment} Made by android/tools/icon.py. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group
        android:scaleX="{scale:g}"
        android:scaleY="{scale:g}"
        android:translateX="{offset:g}"
        android:translateY="{offset:g}">
{body}    </group>
</vector>
"""


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w").write(text)


def main():
    shapes = paths()
    drawable = os.path.join(RES, "drawable")
    notice = "Noto Emoji's artist palette, copyright 2013 Google LLC, Apache License 2.0."
    write(os.path.join(drawable, "ic_launcher_background.xml"), f"""<?xml version="1.0" encoding="utf-8"?>
<!-- The icon's background: the window face. Made by android/tools/icon.py. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <path android:fillColor="{BACKGROUND}" android:pathData="M0,0h108v108h-108z" />
</vector>
""")
    write(os.path.join(drawable, "ic_launcher_foreground.xml"), vector(
        notice,
        "".join(f'        <path android:fillColor="{colour}" android:pathData="{data}" />\n'
                for colour, data in shapes)))
    # The outline with the paint as holes: even-odd filling makes each blob inside it a hole.
    outline = " ".join([shapes[0][1]] + [data for colour, data in shapes if colour in PAINT])
    write(os.path.join(drawable, "ic_launcher_monochrome.xml"), vector(
        "The palette's silhouette with its paint as holes, for themed icons. " + notice,
        f'        <path android:fillColor="#FF000000" android:fillType="evenOdd" android:pathData="{outline}" />\n'))
    write(os.path.join(RES, "mipmap-anydpi", "ic_launcher.xml"), """<?xml version="1.0" encoding="utf-8"?>
<!-- Made by android/tools/icon.py: Noto Emoji's artist palette on the window face. -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />
</adaptive-icon>
""")


if __name__ == "__main__":
    main()
