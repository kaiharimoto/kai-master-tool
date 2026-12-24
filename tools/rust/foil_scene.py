#!/usr/bin/env python3
"""The made-up scene with something written across the top of every card, for a card's name stamped in the foil (R7.11).

    tools/rust/foil_scene.py        # writes fixtures/ui/foil/scene

The pool and the deck are `fixtures/ui/builder`'s, and so is each picture, with a row of marks in its name's bar: strokes that
are no letter of any alphabet, dark or light as the frame prints its name, their edges soft as a render's are."""

import json
import pathlib
import random
import shutil

from PIL import Image, ImageDraw

REPO = pathlib.Path(__file__).resolve().parents[2]
FROM = REPO / "fixtures" / "ui" / "builder"
TO = REPO / "fixtures" / "ui" / "foil" / "scene"
FINE = 4


def light(frame):
    return any(word in frame.lower() for word in ("xyz", "link", "spell", "trap"))


def marked(picture, frame, seed):
    """`picture` with its marks: drawn four times as large and brought down, so that their edges are soft."""
    dice = random.Random(seed)
    width, height = picture.size
    ink = Image.new("L", (width * FINE, height * FINE), 0)
    pen = ImageDraw.Draw(ink)
    unit = width * FINE / 813
    x, end = 66 * unit, (300 + dice.randrange(340)) * unit
    top, foot = 72 * unit, 114 * unit
    while x < end:
        wide = (16 + dice.randrange(18)) * unit
        kind = dice.randrange(5)
        if kind < 4:
            pen.line([(x, top), (x, foot)], fill=255, width=round(8 * unit))
        if kind in (0, 2):
            pen.line([(x, top), (x + wide, top)], fill=255, width=round(7 * unit))
        if kind in (1, 2):
            pen.line([(x, foot), (x + wide, foot)], fill=255, width=round(7 * unit))
        if kind == 3:
            pen.line([(x, foot), (x + wide, top)], fill=255, width=round(7 * unit))
        x += wide + 14 * unit
    ink = ink.resize((width, height), Image.BOX)
    colour = (245, 245, 245) if light(frame) else (20, 20, 20)
    out = picture.copy()
    out.paste(Image.new("RGB", picture.size, colour), (0, 0), ink)
    return out


def main():
    (TO / "art").mkdir(parents=True, exist_ok=True)
    for name in ("pool.json", "deck.ydkx"):
        shutil.copyfile(FROM / name, TO / name)
    pool = json.loads((FROM / "pool.json").read_text(encoding="utf-8"))
    cards = pool["data"] if isinstance(pool, dict) else pool
    for card in cards:
        picture = Image.open(FROM / "art" / f"{card['id']}.png").convert("RGB")
        marked(picture, card["frameType"], card["id"]).save(TO / "art" / f"{card['id']}.png", optimize=True)


if __name__ == "__main__":
    main()
