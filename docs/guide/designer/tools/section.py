"""The designer's tailored section (docs/guide/DESIGNER.md §3): "A hand is drawn without replacement", the same words, numbers
and blocks as the standard layout, arranged for its width — the two formulas side by side at a desk, the worked example as a
ladder (number, working, words on one row), and the chart as six hundreds of hands, the ones with no starter filled in colour.

    python3 -I section.py <designer.json> <textbook.json> <fonts.css> <out_dir>

Every number is read from designer.json (the app's GuideFacts); every word from the sample book as stored.
"""
import html
import json
import re
import sys

src, book_path, fonts_path, out = sys.argv[1:5]
# The app's own formula drawings (extract.js): each formula's and worked step's `math` group and its box, from the built page.
MATH = json.load(open(sys.argv[5])) if len(sys.argv) > 5 else {}
D = json.load(open(src))
BOOK = json.load(open(book_path))
FONTS = open(fonts_path).read()
O = D["odds"]
L = 24
CAP = 0.7

chapter = next(c for c in BOOK["chapters"] if "mathematics" in c["title"])
section = next(s for s in chapter["sections"] if "without replacement" in s["title"])
blocks = {b["type"]: b for b in section["blocks"]}
formulas = [b for b in section["blocks"] if b["type"] == "formula"]
abstract = blocks["abstract"]["text"]
text = blocks["text"]["text"]
caption = blocks["caption"]["text"]
chart_title = blocks["chart"]["title"]

GRID = {"desk": dict(col=104, gut=16, width=704), "phone": dict(col=52, gut=8, width=352)}
PAL = dict(paper="#ffffff", ink="#000000", none="#257de0")


def esc(s):
    return html.escape(str(s))


def cx(g, n):
    return (n - 1) * (g["col"] + g["gut"])


def wrap(t, width, size=16, per=0.5):
    out, line = [], ""
    for w in t.split():
        c = (line + " " + w).strip()
        if len(c) * size * per <= width or not line:
            line = c
        else:
            out.append(line)
            line = w
    if line:
        out.append(line)
    return out


class Svg:
    def __init__(self, w):
        self.w, self.h, self.ops = w, 0, []

    def rect(self, x, y, w, h, fill):
        self.ops.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="{fill}"/>')
        self.h = max(self.h, y + h)

    def text(self, x, top, s, kind="body", anchor="start", weight=None, base=None):
        size = {"label": 12, "body": 16, "big": 24}[kind]
        wt = weight or (500 if kind == "label" else 400)
        b = base if base is not None else top + CAP * size
        a = f' text-anchor="{anchor}"' if anchor != "start" else ""
        tr = ' letter-spacing="-0.24"' if kind == "big" else ""
        self.ops.append(f'<text x="{x:.1f}" y="{b:.1f}" font-size="{size}" font-weight="{wt}"{a}{tr}>{esc(s)}</text>')
        self.h = max(self.h, (b - CAP * size) + (32 if kind == "big" else L))

    def para(self, x, top, t, width, kind="body"):
        lead = 24 if kind != "label" else 16
        lines = wrap(t, width, 16 if kind == "body" else 12, 0.5 if kind == "body" else 0.56)
        for i, l in enumerate(lines):
            self.text(x, top + i * lead, l, kind)
        return max(L, (len(lines) - 1) * lead + L)

    def svg(self):
        h = (int(self.h + L - 1) // L) * L
        return f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{h}">' + "".join(self.ops) + "</svg>"

    # A formula, small: binom(a, b) and frac(a, b) at the top level, as the guide's formula block sets them (sample only).
    def math(self, x, top, expr):
        expr = expr.replace(" - ", " − ")
        parts = re.split(r"(frac\(.*\)|binom\([^()]*\))", expr)
        mid = top + 24  # the row's middle: a fraction's bar
        for p in parts:
            if not p:
                continue
            if p.startswith("frac("):
                inner = p[5:-1]
                depth, cut = 0, None
                for i, ch in enumerate(inner):
                    depth += ch == "("
                    depth -= ch == ")"
                    if ch == "," and depth == 0 and not inner[i + 1:i + 2].isdigit():
                        cut = i
                        break
                if cut is None:  # "65,780, 658,008"
                    m = re.match(r"(.+?), (.+)", inner)
                    num, den = m.group(1), m.group(2)
                else:
                    num, den = inner[:cut], inner[cut + 1:].strip()
                w = max(self.width_of(num), self.width_of(den)) + 8
                self.part(x + 4, top - 8, num)
                self.rect(x, mid - 1, w, 1, "var(--ink)")
                self.part(x + 4, mid + 8, den)
                x += w + 4
            elif p.startswith("binom("):
                x = self.binom(x, mid - 24, p)
            else:
                self.text(x, mid - 8, p.strip(), "body")
                x += self.width_of(p) + 4
        self.h = max(self.h, top + 72)
        return x

    def part(self, x, top, p):
        p = p.strip()
        if p.startswith("binom("):
            self.binom(x, top, p, small=True)
        else:
            self.text(x, top, p, "body")

    def binom(self, x, top, p, small=False):
        a, b = [v.strip() for v in p[6:-1].split(",")]
        self.ops.append(f'<text x="{x:.1f}" y="{top + 38:.1f}" font-size="40" font-weight="300">(</text>')
        w = max(self.width_of(a), self.width_of(b))
        self.text(x + 14, top, a, "body")
        self.text(x + 14, top + 22, b, "body")
        self.ops.append(f'<text x="{x + 16 + w:.1f}" y="{top + 38:.1f}" font-size="40" font-weight="300">)</text>')
        return x + 32 + w

    def embed(self, key, x, top):
        """The app's own drawing of a formula, its box's top left at (x, top); the lines it takes."""
        m = MATH[key]
        self.ops.append(f'<g transform="translate({x - m["x"]:.1f},{top - m["y"]:.1f})">{m["html"]}</g>')
        self.h = max(self.h, top + m["h"])
        return int((m["h"] + L - 1) // L) * L, m["w"]

    @staticmethod
    def width_of(s):
        s = re.sub(r"binom\(([^,]*),([^)]*)\)", lambda m: max(m.group(1), m.group(2), key=len) + "....", s)
        return len(s.strip()) * 8.4


def designed(form):
    g = GRID[form]
    s = Svg(g["width"])
    y = 0
    desk = form == "desk"
    words_x = cx(g, 2) if desk else 0
    words_w = g["width"] - words_x
    # In this chapter: the label in the margin at a desk, over the words on a phone (board B).
    if desk:
        s.text(0, y, "In this chapter", "label")
        y += s.para(words_x, y, abstract, words_w)
    else:
        s.text(0, y, "In this chapter", "label")
        y += L
        y += s.para(0, y, abstract, words_w)
    y += L
    y += s.para(words_x, y, text, words_w) + L
    # The two formulas side by side at a desk, each its words under it; stacked on a phone. Drawn as the app draws them.
    if desk:
        half = (words_w - g["gut"]) / 2
        hs = []
        for k, f in enumerate(formulas[:2]):
            fx = words_x + k * (half + g["gut"])
            h, w = s.embed(f"f{k + 3}", fx, y)
            if k == 0:
                s.text(fx + half, y + h / 2 - 12, "(11.1)", "body", anchor="end")
            hs.append(h + s.para(fx, y + h, f["words"].replace("[[#eq-none]]", "(11.1)"), half))
        y += max(hs) + L
    else:
        for k, f in enumerate(formulas[:2]):
            h, w = s.embed(f"f{k + 3}", 0, y)
            if k == 0:
                s.text(g["width"], y + h / 2 - 12, "(11.1)", "body", anchor="end")
            y += h
            y += s.para(0, y, f["words"].replace("[[#eq-none]]", "(11.1)"), words_w) + L
    # The worked example as a ladder: its number, its working and its words on one row, the number and the words level with
    # the working's middle.
    s.text(words_x if desk else 0, y, "Worked example", "label")
    y += L
    for i, st in enumerate(O["worked"]["steps"]):
        m = MATH[f"s{i + 1}"]
        lines = int((m["h"] + L - 1) // L) * L
        mid = int(max(0, (lines - L) / 2) // 8) * 8
        if desk:
            s.embed(f"s{i + 1}", words_x, y + (lines - m["h"]) / 2)
            s.text(0, y + mid, str(i + 1), "body", weight=500)
            h = s.para(cx(g, 4), y + mid, st["words"], g["width"] - cx(g, 4))
            y += max(lines, mid + h) + 8
        else:
            s.embed(f"s{i + 1}", cx(g, 2), y)
            s.text(0, y + mid, str(i + 1), "body", weight=500)
            y += lines
            y += s.para(cx(g, 2), y, st["words"], g["width"] - cx(g, 2)) + 8
    y += L
    # The result, and the chart as hundreds of hands: each a hundred squares, the ones with no starter in colour.
    s.text(0, y, O["worked"]["value"], "big")
    y += s.para(cx(g, 2) if desk else cx(g, 3), y, O["worked"]["words"], g["width"] - (cx(g, 2) if desk else cx(g, 3)))
    s.text(cx(g, 2) if desk else cx(g, 3), y, "Computed", "label")
    y += 2 * L
    s.text(words_x if desk else 0, y, chart_title.replace(" (%)", ": a hundred hands each"), "label")
    y += L + 8
    # Six hundreds in one row on both: a column each at a desk; on a phone a column each of its own six, the squares smaller.
    unit, gap = (8, 2) if desk else (4, 1)
    side = 10 * unit + 9 * gap
    per_row = 6
    pitch = g["col"] + g["gut"]
    for k, row in enumerate(O["byCards"]):
        gx = (k % per_row) * pitch
        gy = y + (k // per_row) * (side + 3 * L + 8)
        none = round(100 * (1 - row["p"]))
        for i in range(100):
            # Filled from the top left, a row of ten at a time; the hands with none are the last ones, in colour.
            fill = PAL["none"] if i >= 100 - none else "var(--ink)"
            s.rect(gx + (i % 10) * (unit + gap), gy + (i // 10) * (unit + gap), unit, unit, fill)
        if desk:
            s.text(gx, gy + side + 8, f"{row['cards']} cards seen", "label")
            s.text(gx, gy + side + 24, row["percent"], "body")
            s.text(gx + 40, gy + side + 28, f"{row['nonePercent']} none", "label")
        else:
            s.text(gx, gy + side + 8, f"{row['cards']} cards", "label")
            s.text(gx, gy + side + 24, row["percent"], "body")
    y += side + 3 * L
    s.text(0, y, "In colour", "label") if desk else None
    s.para(words_x, y, "a hand with no starter.", words_w, "label") if desk else s.text(0, y, "In colour: a hand with no starter.", "label")
    y += 2 * L
    s.text(0, y, "Figure 11.1", "label") if desk else s.text(0, y, "Figure 11.1", "label")
    s.para(words_x if desk else 0, y + (0 if desk else L), caption, words_w)
    return s


PAGE = """<!doctype html><html><head><meta charset="utf-8"><style>{fonts}
:root{{--paper:#ffffff;--ink:#000000}}
body{{margin:0;background:#fff;color:#000;font-family:BookSans,BookFallback,sans-serif}}
.page{{width:{pw}px;margin:0 auto;padding:24px {m}px 48px}}
svg{{display:block;overflow:visible}} svg text{{fill:#000;font-family:BookSans,BookFallback,sans-serif}}
h3{{font-size:24px;line-height:32px;font-weight:400;letter-spacing:-0.01em;margin:0 0 24px {hang}px}}
</style></head><body><div class="page" id="v"><h3>{title}</h3>{svg}</div></body></html>"""

for form in GRID:
    g = GRID[form]
    open(f"{out}/section-{form}.html", "w").write(PAGE.format(
        fonts=FONTS, pw=g["width"] + (96 if form == "desk" else 48), m=48 if form == "desk" else 24,
        hang=cx(g, 2) if form == "desk" else 0, title=esc(section["title"]), svg=designed(form).svg()))
print("written")
