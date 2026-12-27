#!/usr/bin/env python3
"""Put two contact sheets side by side and say what moved.

    tools/shoot.sh --out=shots/before
    ...change something...
    tools/shoot.sh --out=shots/after
    tools/compare.py shots/before shots/after

Writes `shots/compare/<name>.png` — before on the left, after on the right, and
the difference amplified underneath — and prints a line per shot.

The amplified difference is the part worth having. A change to the light moves
every pixel by two or three levels, which is invisible in a side-by-side and
obvious the moment it is multiplied. A change that moves *nothing* is a change
that did not happen, and the loop should find that out here rather than on a
tablet.

    Exits 1 when a shot of `after` could not be compared, since it has another size or none before it, and names it at
    the end: "nothing moved" is never said of a picture nobody compared. Shots that are in `before` alone are named too, and fail nothing: one
    page is often shot again and held to a whole folder.

    tools/compare.py before after --zoom 520,680,1100,950
        crops both to that box first, for looking at one card rather than a room.

    tools/compare.py before after out --fail-over 0.05
        exits 1 when a shot moved by that share of its pixels or more: the same shot taken twice of
        one commit must match (build-app.yml's studio job), or the sheet's "moved" means nothing.

    tools/compare.py before after out --sheet sheet.png --title "what this is"
        also writes one contact sheet: a labelled row for every shot that moved or is new
        (before | after | difference, each at a third of its size), so a reviewer opens one
        picture instead of a folder (build-app.yml's studio job; harness PLAN item 4).
"""
import sys
import os
from PIL import Image, ImageChops, ImageDraw, ImageFont

AMPLIFY = 12  # a two-level change is the interesting size, so make it visible
THUMB = 3  # the contact sheet draws each picture at a third of its size
# Under this share of pixels moved a shot is named at the sheet's foot, not drawn: a face's breath or blink between two
# runs moves 0.01-0.03 % (run 47973471452), which is no change a reviewer needs to look at.
BARELY = 0.05


def load(path, box):
    im = Image.open(path).convert("RGB")
    return im.crop(box) if box else im


def small(im):
    return im.resize((max(1, im.width // THUMB), max(1, im.height // THUMB)), Image.LANCZOS)


def compare(before, after, out, box, thumbs=None):
    a, b = load(before, box), load(after, box)
    if a.size != b.size:
        print(f"  size changed {a.size} -> {b.size}; not comparable")
        if thumbs is not None:
            thumbs.append((os.path.basename(after), f"size changed {a.size} -> {b.size}", small(a), small(b), None))
        return None

    diff = ImageChops.difference(a, b)
    stats = diff.convert("L")
    hist = stats.histogram()
    total = sum(hist)
    changed = total - hist[0]
    mean = sum(i * n for i, n in enumerate(hist)) / max(total, 1)
    peak = max(i for i, n in enumerate(hist) if n) if changed else 0

    amplified = diff.point(lambda v: min(255, v * AMPLIFY))

    w, h = a.size
    sheet = Image.new("RGB", (w * 2 + 12, h * 2 + 18), (24, 24, 24))
    sheet.paste(a, (0, 0))
    sheet.paste(b, (w + 12, 0))
    sheet.paste(amplified, (0, h + 18))
    draw = ImageDraw.Draw(sheet)
    draw.text((8, h + 4), f"before | after  —  difference x{AMPLIFY} below", fill=(200, 200, 200))
    sheet.save(out)

    pct = changed / max(total, 1) * 100
    if thumbs is not None and pct >= BARELY:
        thumbs.append((os.path.basename(after), f"{pct:.1f}% of pixels moved, mean {mean:.2f}, peak {peak}", small(a), small(b), small(amplified)))
    return pct, mean, peak


def font(size):
    try:
        return ImageFont.load_default(size=size)
    except TypeError:  # Pillow before 10.1 has one bitmap size
        return ImageFont.load_default()


def contact_sheet(rows, still, path, title, barely=()):
    """One picture: a title, column heads, then a labelled row a shot (before | after | difference); the unmoved named at the foot."""
    pad, label, head = 12, 30, 64
    w = max((r[2] or r[3]).width for r in rows) if rows else 640
    h = max((r[2] or r[3]).height for r in rows) if rows else 0
    width = 3 * w + 4 * pad
    height = head + len(rows) * (label + h + pad) + 66
    sheet = Image.new("RGB", (width, height), (24, 24, 24))
    draw = ImageDraw.Draw(sheet)
    draw.text((pad, 10), title, fill=(235, 235, 235), font=font(20))
    for i, word in enumerate(("the last release", "this push", f"the difference x{AMPLIFY}")):
        draw.text((pad + i * (w + pad), 38), word, fill=(170, 170, 170), font=font(16))
    y = head
    for name, words, a, b, d in rows:
        draw.text((pad, y + 6), f"{name[:-4] if name.endswith('.png') else name}   {words}", fill=(255, 214, 102), font=font(17))
        y += label
        for i, im in enumerate((a, b, d)):
            if im is not None:
                sheet.paste(im, (pad + i * (w + pad), y))
            else:
                draw.text((pad + i * (w + pad) + 8, y + 8), "nothing to compare against" if i == 0 else "", fill=(120, 120, 120), font=font(15))
        y += h + pad
    foot = []
    if barely:
        foot.append(f"Moved under {BARELY}% (a face's breath, say): " + ", ".join(n[:-4] for n in barely))
    foot.append(("Not moved: " + ", ".join(n[:-4] for n in still)) if still else ("No shot is pixel for pixel the same." if rows or barely else "No shots."))
    for n, line in enumerate(foot):
        draw.text((pad, y + 8 + n * 22), line[:400], fill=(170, 170, 170), font=font(15))
    sheet.save(path, optimize=True)


def option(name):
    for n, a in enumerate(sys.argv[1:], 1):
        if a == name and n + 1 < len(sys.argv):
            return sys.argv[n + 1]
        if a.startswith(name + "="):
            return a.split("=", 1)[1]
    return None


def main():
    args, skip = [], False
    for n, a in enumerate(sys.argv[1:], 1):
        if skip:
            skip = False
        elif a.startswith("--"):
            skip = "=" not in a  # its value is the next argument
        else:
            args.append(a)
    box = option("--zoom")
    box = tuple(int(n) for n in box.split(",")) if box else None
    sheet_path, title = option("--sheet"), option("--title") or "Studio shots"
    fail_over = float(option("--fail-over")) if option("--fail-over") else None

    if len(args) < 2:
        print(__doc__)
        return 2

    before, after = args[0], args[1]
    out = args[2] if len(args) > 2 else os.path.join(os.path.dirname(after) or ".", "compare")
    os.makedirs(out, exist_ok=True)

    names = sorted(n for n in os.listdir(after) if n.endswith(".png"))
    if not names:
        print(f"no shots in {after}")
        return 1

    thumbs = [] if sheet_path else None
    still, barely, moved, uncompared = [], [], {}, []
    for name in names:
        old = os.path.join(before, name)
        if not os.path.isfile(old):
            print(f"{name:28s} new — nothing to compare against")
            uncompared.append(f"{name} (new)")
            if thumbs is not None:
                thumbs.append((name, "new: nothing to compare against", None, small(load(os.path.join(after, name), box)), None))
            continue
        print(f"{name:28s} ", end="")
        result = compare(old, os.path.join(after, name), os.path.join(out, name), box, thumbs)
        if result:
            pct, mean, peak = result
            verdict = "identical" if pct == 0 else f"{pct:5.1f}% of pixels moved, mean {mean:5.2f}, peak {peak}"
            print(verdict)
            if pct == 0:
                still.append(name)
            elif pct < BARELY:
                barely.append(name)
            moved[name] = pct
        else:
            uncompared.append(f"{name} (another size)")

    print(f"\nsheets in {out}/")
    over = sorted(n for n, pct in moved.items() if fail_over is not None and pct >= fail_over)
    if sheet_path:
        # The most moved first; new shots (nothing to compare against) after the moved ones.
        thumbs.sort(key=lambda r: (r[2] is None, -moved.get(r[0], 0.0), r[0]))
        os.makedirs(os.path.dirname(sheet_path) or ".", exist_ok=True)
        contact_sheet(thumbs, still, sheet_path, title, barely)
        print(f"contact sheet: {sheet_path} ({len(thumbs)} shots moved or new)")
    if over:
        print(f"moved {fail_over}% or more: " + ", ".join(f"{n} {moved[n]:.2f}%" for n in over))
    gone = sorted(set(n for n in os.listdir(before) if n.endswith(".png")) - set(names)) if os.path.isdir(before) else []
    if gone:
        print("only before: " + ", ".join(gone))
    if uncompared:
        print("not compared: " + ", ".join(uncompared))
    return 1 if over or uncompared else 0


if __name__ == "__main__":
    sys.exit(main())
