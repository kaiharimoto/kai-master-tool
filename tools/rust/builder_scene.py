#!/usr/bin/env python3
"""The made-up builder scene: the Rust rewrite's reference for the builder (docs/rust/R3.md, "The builder's scene").

Writes fixtures/ui/builder/: pool.json (made-up cards in YGOPRODeck's shape, each picture a file beside it),
deck.ydkx (a made-up deck of them, with made-up groups) and art/<id>.png (each card's small picture, drawn here from its id and frame).
Nothing in it is a real card: every name begins "Made-up", every passcode is in the 900000000s, and the pictures are
shapes in a frame's colour. It is the same on every run, so the studio's shots of it and the preview's can be compared
for as long as the scene is not changed.

    python3 -I tools/rust/builder_scene.py            # writes the scene
    python3 -I tools/rust/builder_scene.py --check    # fails when the committed scene is not what this writes
"""

import json
import os
import struct
import sys
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, "fixtures", "ui", "builder")

# A small render's size, as YGOPRODeck's cards_small are.
WIDTH, HEIGHT = 168, 246

# Each frame's ground, near a printed card's, and the type words YGOPRODeck gives it.
FRAMES = {
    "normal": ((214, 182, 108), "Normal Monster"),
    "effect": ((196, 112, 62), "Effect Monster"),
    "ritual": ((92, 128, 196), "Ritual Effect Monster"),
    "fusion": ((140, 88, 160), "Fusion Monster"),
    "synchro": ((222, 222, 222), "Synchro Monster"),
    "xyz": ((40, 40, 44), "XYZ Monster"),
    "link": ((40, 92, 156), "Link Monster"),
    "spell": ((36, 140, 120), "Spell Card"),
    "trap": ((176, 60, 120), "Trap Card"),
}

NOUNS = [
    "Lantern", "Heron", "Kettle", "Compass", "Orchard", "Ledger", "Thimble", "Anchor", "Bellows", "Cartwheel",
    "Dovetail", "Easel", "Ferry", "Gazebo", "Hinge", "Inkwell", "Jetty", "Kiln", "Lattice", "Mortar",
    "Nutmeg", "Oarlock", "Pergola", "Quill", "Rafter", "Sextant", "Trellis", "Umbrella", "Valve", "Windmill",
    "Yarrow", "Zither", "Abacus", "Bobbin", "Chisel", "Dowel", "Ember", "Flint", "Gimlet", "Hatchet",
    "Ivory", "Juniper", "Kestrel", "Lintel", "Mallet", "Nettle", "Otter", "Pumice", "Quarry", "Rudder",
    "Saddle", "Tinder", "Upland", "Vellum", "Wicket", "Yoke", "Zephyr", "Awning", "Buttress", "Cistern",
]

ATTRIBUTES = ["LIGHT", "DARK", "WATER", "FIRE", "EARTH", "WIND"]
RACES = ["Spellcaster", "Warrior", "Dragon", "Machine", "Fiend", "Fairy", "Beast", "Aqua"]

# What each made-up card is, in order: its frame. Twenty-two main-deck monsters, ten spells, eight traps, ten of the
# Extra Deck, then ten more for the pool alone.
KINDS = (
    ["effect"] * 16 + ["normal"] * 3 + ["ritual"] * 3 + ["spell"] * 10 + ["trap"] * 8
    + ["fusion"] * 3 + ["synchro"] * 2 + ["xyz"] * 3 + ["link"] * 2
    + ["effect"] * 4 + ["spell"] * 3 + ["trap"] * 2 + ["xyz"]
)

FIRST = 900000001


def card(index, kind):
    """A made-up card in YGOPRODeck's shape."""
    passcode = FIRST + index
    colour, type_words = FRAMES[kind]
    out = {
        "id": passcode,
        "name": f"Made-up {NOUNS[index % len(NOUNS)]}",
        "type": type_words,
        "frameType": kind,
        "desc": f"A made-up card for the builder's scene, number {index + 1}. It does nothing.",
        "card_images": [{"id": passcode, "image_url": f"art/{passcode}.png", "image_url_small": f"art/{passcode}.png"}],
    }
    if kind in ("spell", "trap"):
        out["race"] = ["Normal", "Quick-Play", "Continuous"][index % 3]
        return out
    out["race"] = RACES[index % len(RACES)]
    out["attribute"] = ATTRIBUTES[index % len(ATTRIBUTES)]
    out["atk"] = (index * 300) % 3100
    if kind == "link":
        out["linkval"] = 2 + index % 2
        out["linkmarkers"] = ["Bottom-Left", "Bottom-Right", "Top"][: out["linkval"]]
    else:
        out["def"] = (index * 700) % 3000
        out["level"] = 1 + index % 12
    return out


def picture(passcode, kind):
    """A small render: the frame's ground, a name bar, an art box of shapes from the passcode, a text box."""
    ground, _ = FRAMES[kind]
    seed = passcode * 2654435761 % (1 << 32)
    hue = [(seed >> 0) & 255, (seed >> 8) & 255, (seed >> 16) & 255]
    rows = []
    for y in range(HEIGHT):
        row = bytearray()
        for x in range(WIDTH):
            colour = ground
            if 12 <= y < 30 and 10 <= x < WIDTH - 10:
                colour = tuple(min(255, c + 40) for c in ground)
            elif 44 <= y < 172 and 20 <= x < WIDTH - 20:
                # Blocks of 16 px, no feature under 8: a face is a resampled picture with the foil off, and fine
                # bands would measure two libraries' resampling instead of where and how the card is drawn.
                u, v = (x - 20) // 16, (y - 44) // 16
                shade = (u * (1 + seed % 5) + v * (1 + (seed >> 3) % 5) + (seed >> 7)) % 4
                disc = (u - 3.5) ** 2 + (v - 3.5) ** 2 < 2 + (seed >> 11) % 8
                colour = tuple((h * (shade + 1) // 4 + (90 if disc else 0)) % 256 for h in hue)
            elif 180 <= y < 236 and 12 <= x < WIDTH - 12:
                colour = (236, 230, 214)
            row += bytes(colour)
        rows.append(bytes([0]) + bytes(row))
    raw = b"".join(rows)

    def chunk(kind_bytes, data):
        return struct.pack(">I", len(data)) + kind_bytes + data + struct.pack(">I", zlib.crc32(kind_bytes + data))

    header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def scene():
    """Every file of the scene, by its path inside fixtures/ui/builder."""
    cards = [card(i, kind) for i, kind in enumerate(KINDS)]
    files = {"pool.json": (json.dumps({"data": cards}, indent=1, sort_keys=True) + "\n").encode("ascii")}
    for c in cards:
        files[f"art/{c['id']}.png"] = picture(c["id"], c["frameType"])
    ids = [c["id"] for c in cards]
    main_monsters, spells, traps, extra = ids[0:22], ids[22:32], ids[32:40], ids[40:50]
    # Forty cards: copies as a deck holds them, three of the first, two of the next, one of the rest.
    main = main_monsters[:4] * 3 + main_monsters[4:9] * 2 + main_monsters[9:13] + spells[:4] * 2 + spells[4:8] + traps[:2] * 2
    main = main[:40]
    side = ids[50:56] * 2 + ids[56:59]
    deck = ["#created by the builder's made-up scene", "#main", *map(str, main), "#extra", *map(str, extra + extra[:5]),
            "!side", *map(str, side[:15])]
    # Groups by passcode, as the builder keeps them (`DeckGroupsCodec`): three in the Main Deck with ungrouped cards
    # between them, one reaching into the Extra Deck and one into the Side Deck, so pieces, bands and rows all have
    # something to do.
    groups = {
        "defs": [
            {"id": "g-openers", "name": "Made-up openers", "color": 0, "order": 0},
            {"id": "g-extenders", "name": "Made-up extenders", "color": 2, "order": 1},
            {"id": "g-answers", "name": "Made-up answers", "color": 4, "order": 2},
            {"id": "g-toolbox", "name": "Made-up toolbox", "color": 5, "order": 3},
            {"id": "g-siding", "name": "Made-up siding", "color": 1, "order": 4},
        ],
        "cards": {
            **{str(i): "g-openers" for i in main_monsters[0:4] + spells[0:2]},
            **{str(i): "g-extenders" for i in main_monsters[4:9]},
            **{str(i): "g-answers" for i in traps[0:2] + spells[4:6]},
            **{str(i): "g-toolbox" for i in extra[0:5] + main_monsters[11:13]},
            **{str(i): "g-siding" for i in ids[50:54]},
        },
    }
    payload = json.dumps({"groups": groups}, sort_keys=True, separators=(",", ":"))
    deck += ["#ydkx-extended", payload, ""]
    files["deck.ydkx"] = "\n".join(deck).encode("ascii")
    return files


def main():
    files = scene()
    if sys.argv[1:] == ["--check"]:
        wrong = []
        for path, data in files.items():
            full = os.path.join(OUT, path)
            if not os.path.exists(full) or open(full, "rb").read() != data:
                wrong.append(path)
        if wrong:
            sys.exit(f"the committed scene is not what builder_scene.py writes: {', '.join(sorted(wrong)[:5])}")
        print(f"the scene's {len(files)} files are what builder_scene.py writes")
        return
    os.makedirs(os.path.join(OUT, "art"), exist_ok=True)
    for path, data in files.items():
        with open(os.path.join(OUT, path), "wb") as out:
            out.write(data)
    print(f"wrote {len(files)} files to {OUT}")


if __name__ == "__main__":
    main()
