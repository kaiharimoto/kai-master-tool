"""The Cannons visual, round two (kai's method, 2026-12-08; docs/guide/DESIGNER.md §6½): two inputs only — N, every card in
both hands and on both fields, and T, the Level of their monster — and per target Level the totals that pay it, with the
pieces as lengths: two Xyz of Rank R = N − T and a Fusion of Level F = 2T − N. Levels 6, 7 and 8 lead, each its own panel.

    python3 -I round2.py <designer.json> <fonts.css> <out_dir>   (then shoot.js, and boards2.py for the boards)

Every number is read from designer.json (BookDesignerSamplesTest, from Lookups.Cannons.solve on the public sample). Colour
follows the card type: Fusion purple, Xyz black and slightly translucent, their monster an Effect Monster's brown; every role
is named in type in the same composition. Filled shapes and type only; words in ink on paper, never on a fill.
"""
import html
import json
import sys

src, fonts_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
D = json.load(open(src))
FONTS = open(fonts_path).read()
C = D["cannons"]
L = 24
LEAD = (6, 7, 8)

GRID = {"desk": dict(col=104, gut=16, width=704), "phone": dict(col=52, gut=8, width=352)}

# Card-type colours, validated with the dataviz validator (--pairs all) against each paper. Fusion and their monster pass every
# check in both themes; the Xyz is a neutral by design (it fails the chroma floor and the lightness band, nothing else), and
# carries its name in type like every role. Light: the Xyz is black at 85 % on white. Dark: a black Xyz on black paper is
# nothing, so the same smoked glass is lit from behind — white at 38 %, a charcoal at 3.4 : 1, still the darkest piece.
PALETTE = {
    "light": dict(paper="#ffffff", ink="#000000", fus="#9B78D6", xyz="rgba(0,0,0,0.85)", eff="#A35E2B"),
    "dark": dict(paper="#000000", ink="#ffffff", fus="#A98BDB", xyz="rgba(255,255,255,0.38)", eff="#C8834F"),
}
CAP = 0.7


def esc(s):
    return html.escape(str(s))


class Svg:
    def __init__(self, width):
        self.w, self.h, self.ops = width, 0, []

    def rect(self, x, y, w, h, role):
        self.ops.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="var(--{role})"/>')
        self.h = max(self.h, y + h)

    def text(self, x, top, s, kind="body", anchor="start", weight=None):
        size = {"label": 12, "body": 16, "big": 24}[kind]
        wt = weight or (500 if kind == "label" else 400)
        track = ' letter-spacing="-0.24"' if kind == "big" else ""
        a = f' text-anchor="{anchor}"' if anchor != "start" else ""
        self.ops.append(f'<text x="{x:.1f}" y="{top + CAP * size:.1f}" font-size="{size}" font-weight="{wt}"{track}{a}>{esc(s)}</text>')
        self.h = max(self.h, top + (32 if kind == "big" else L))

    def svg(self):
        h = (int(self.h + L - 1) // L) * L
        return f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{h}" viewBox="0 0 {self.w} {h}">' + "".join(self.ops) + "</svg>"


def wrap(text, width, size=12, per=0.56):
    lines, line = [], ""
    for w in text.split():
        t = (line + " " + w).strip()
        if len(t) * size * per <= width or not line:
            line = t
        else:
            lines.append(line)
            line = w
    return lines + ([line] if line else [])


def cx(g, n):
    return (n - 1) * (g["col"] + g["gut"])


def span(g, n):
    return n * g["col"] + (n - 1) * g["gut"]


def levels(data):
    return {e["t"]: e["totals"] for e in data}


def head(s, g, form, y):
    """The two inputs and the rule, then the key: every role this composition paints, named beside its colour."""
    w = g["width"]
    rule = ("N is every card in both hands and on both fields; T is the Level of their monster. Banish two Xyz of Rank N − T "
            "and a Fusion of Level 2T − N: together they are N, and one Xyz with the Fusion is T.")
    for k, line in enumerate(wrap(rule, w)):
        s.text(0, y + 16 * k, line, "label")
    y += 16 * len(wrap(rule, w)) + 16
    keys = [("xyz", "Xyz Monster"), ("fus", "Fusion Monster"), ("eff", "their monster, an Effect Monster")]
    x = 0
    for role, words in keys:
        need = 24 + len(words) * 12 * 0.56 + 24
        if x and x + need > w:
            x, y = 0, y + L
        s.rect(x, y + CAP * 12 - 12, 12, 12, role)
        s.text(x + 20, y, words, "label")
        x += need
    return y + L + 16


def others(s, g, data, y):
    rest = [e for e in data if e["t"] not in LEAD and e["totals"]]
    if not rest:
        return y
    parts = []
    for e in rest:
        ns = [str(t["n"]) for t in e["totals"]]
        parts.append(f"{e['t']} at {' or '.join(ns)}")
    words = "Other Levels this Extra Deck pays: Level " + parts[0] + " cards; " + "; ".join(parts[1:]) + "."
    for k, line in enumerate(wrap(words, g["width"])):
        s.text(0, y + 16 * k, line, "label")
    return y + 16 * len(wrap(words, g["width"])) + 8


def cards(s, g, y):
    """The cards behind each piece, from the Extra Deck (Lookups): so the panel's numbers are cards to reach for."""
    def named(v):
        return ", ".join(f"{p['name']} ×{p['copies']}" if p["copies"] > 1 else p["name"] for p in v)
    P = PIECES[0]
    parts = [f"Rank {r}: {named(v)}" for r, v in sorted(P["ranks"].items(), key=lambda kv: int(kv[0]))] + \
            [f"Level {l}: {named(v)}" for l, v in sorted(P["levels"].items(), key=lambda kv: int(kv[0]))]
    words = "The pieces in this Extra Deck. Xyz, " + "; ".join(parts[:len(P["ranks"])]) + ". Fusion, " + "; ".join(parts[len(P["ranks"]):]) + "."
    for k, line in enumerate(wrap(words, g["width"])):
        s.text(0, y + 16 * k, line, "label")
    return y + 16 * len(wrap(words, g["width"]))


def empty(s, x, y, w, t):
    words = (f"No total pays a Level {t} with this Extra Deck: it holds no Fusion of the Level one would need." if w >= 160 else
             "No total pays it with this Extra Deck.")
    for k, line in enumerate(wrap(words, w)):
        s.text(x, y + 16 * k, line, "label")
    return y + 16 * len(wrap(words, w)) + 8


# ---- Take 1, rods: the N cards laid as three pieces end to end, their monster's T under the last two ---------------------

def rods(form, data):
    g = GRID[form]
    s = Svg(g["width"])
    y = head(s, g, form, 0)
    lv = levels(data)
    big = max(t["n"] for e in LEAD for t in lv.get(e, []))
    pw = span(g, 2) if form == "desk" else g["width"]
    gap = 6
    u = min(24 if form == "phone" else 16, (pw - 2 * gap) / big)
    cell = u - 2

    def piece(x, top, k, role):
        for i in range(k):
            s.rect(x + i * u, top, cell, 16, role)
        return x + k * u + gap

    def panel(x0, y0, t):
        s.text(x0, y0, f"Level {t}", "big")
        yy = y0 + 40
        if not lv.get(t):
            return empty(s, x0, yy, pw, t)
        for tot in lv[t]:
            n, r, f = tot["n"], tot["rank"], tot["level"]
            s.text(x0, yy, f"{n} cards", "body", weight=500)
            s.text(x0 + pw, yy, f"{r} + {r} + {f}", "body", anchor="end")
            yy += L + 4
            xs = [x0]
            for k, role in ((r, "xyz"), (r, "xyz"), (f, "fus")):
                xs.append(piece(xs[-1], yy, k, role))
            # Their monster, under the last two pieces: one Xyz and the Fusion, exactly its Level long.
            tail = xs[1]
            s.rect(tail, yy + 20, (r + f) * u + gap - 2 - (cell - u + 2), 8, "eff")
            yy += 32
            s.text(x0, yy, f"Xyz {r}", "label")
            s.text(xs[2], yy, f"Fusion {f}", "label") if (xs[2] - x0) >= 44 else None
            s.text(tail, yy + 16, f"their monster, Level {t}", "label")
            yy += 16 + L + 8
        return yy

    if form == "desk":
        bottom = max(panel(cx(g, 1 + 2 * i), y, t) for i, t in enumerate(LEAD))
    else:
        bottom = y
        for t in LEAD:
            bottom = panel(0, bottom, t) + 8
    bottom = others(s, g, data, bottom + 8)
    cards(s, g, bottom + 8)
    return s


# ---- Take 2, sums: kai's own notation in big type, each line over a thin rod of its pieces ------------------------------

def sums(form, data):
    g = GRID[form]
    s = Svg(g["width"])
    y = head(s, g, form, 0)
    lv = levels(data)
    big = max(t["n"] for e in LEAD for t in lv.get(e, []))
    u = 12 if form == "desk" else 10
    gap = 3

    def rod(x, top, parts):
        for k, role in parts:
            s.rect(x, top, k * u - gap, 8, role)
            x += k * u
        return x

    def block(x0, y0, tot, t):
        n, r, f = tot["n"], tot["rank"], tot["level"]
        s.text(x0, y0, f"{n} cards", "label")
        top = y0 + 20
        s.text(x0, top, f"{r} + {r} + {f}", "big")
        rod(x0, top + 36, [(r, "xyz"), (r, "xyz"), (f, "fus")])
        top += 56
        s.text(x0, top, f"{r} + {f}", "big")
        rod(x0, top + 36, [(r, "xyz"), (f, "fus")])
        # Their monster under the pair it matches: exactly as long.
        s.rect(x0, top + 46, t * u - gap, 8, "eff")
        top += 64
        s.text(x0, top, f"Xyz Rank {r} ×2, Fusion Level {f}", "label")
        s.text(x0, top + 16, f"their monster, Level {t}", "label")
        return top + 16 + L

    room = big * u + 24
    if form == "desk":
        for t in LEAD:
            s.text(0, y, f"Level {t}", "big")
            if not lv.get(t):
                y = empty(s, cx(g, 2), y + 4, span(g, 5), t) + 16
                continue
            x, bottom = cx(g, 2), y
            for tot in lv[t]:
                bottom = max(bottom, block(x, y + 4, tot, t))
                x += max(room, span(g, 2)) + g["gut"]
            y = bottom + 16
    else:
        for t in LEAD:
            s.text(0, y, f"Level {t}", "big")
            y += 40
            if not lv.get(t):
                y = empty(s, 0, y, g["width"], t) + 8
                continue
            x, bottom = 0, y
            for tot in lv[t]:
                if x and x + room > g["width"]:
                    x, y = 0, bottom + 8
                bottom = max(bottom, block(x, y, tot, t))
                x += max(room, g["width"] // 2)
            y = bottom + 16
    y = others(s, g, data, y + 8)
    cards(s, g, y + 8)
    return s


# ---- Take 3, towers: the pieces stacked upright, their monster standing beside them as tall as the lower two -------------

def towers(form, data):
    g = GRID[form]
    s = Svg(g["width"])
    y = head(s, g, form, 0)
    lv = levels(data)
    big = max(t["n"] for e in LEAD for t in lv.get(e, []))
    u = 8
    col = 24 if form == "desk" else 16
    step = 40 if form == "desk" else 28
    words = form == "desk"

    def tower(x, base, parts):
        top = base
        for k, role in parts:
            top -= k * u
            s.rect(x, top + 2, col, k * u - 2, role)
        return top

    def panel(x0, y0, t, width):
        s.text(x0, y0, f"Level {t}", "big")
        if not lv.get(t):
            return empty(s, x0, y0 + 40, width, t)
        base = y0 + 40 + big * u + 8
        # Their monster first, then a tower a total: Fusion at the foot, the Xyz on it — together exactly as tall as theirs.
        s.rect(x0, base - t * u + 2, col, t * u - 2, "eff")
        s.text(x0 + col / 2, base + 8, str(t), "body", anchor="middle")
        if words:
            s.text(x0, base + 8 + L, "theirs", "label")
        x = x0 + col + (28 if words else 20)
        for tot in lv[t]:
            n, r, f = tot["n"], tot["rank"], tot["level"]
            tower(x, base, [(f, "fus"), (r, "xyz"), (r, "xyz")])
            # Each piece's number beside its own height, in ink on paper.
            s.text(x + col + 4, base - f * u / 2 - 8, str(f), "label")
            s.text(x + col + 4, base - (f + r / 2) * u - 8, str(r), "label")
            s.text(x + col + 4, base - (f + 1.5 * r) * u - 8, str(r), "label")
            s.text(x + col / 2, base + 8, str(n), "body", anchor="middle", weight=500)
            if words:
                s.text(x, base + 8 + L, "cards", "label")
            x += col + step
        return base + 8 + (2 if words else 1) * L

    if form == "desk":
        bottom = max(panel(cx(g, 1 + 2 * i), y, t, span(g, 2)) for i, t in enumerate(LEAD))
        bottom += 8
        s.text(0, bottom, "In each tower, from the foot: the Fusion (its Level), then two Xyz (their Rank). Their monster is as tall as the Fusion and one Xyz.", "label")
        bottom += L
    else:
        need = [max(80, col + 20 + len(lv.get(t, [])) * (col + step)) for t in LEAD]
        spare = (g["width"] - sum(need)) / (len(LEAD) - 1)
        xs = [sum(need[:i]) + i * spare for i in range(len(LEAD))]
        bottom = max(panel(xs[i], y, t, need[i]) for i, t in enumerate(LEAD))
        bottom += 8
        note = ("Under each panel: their monster's Level, then the cards that pay it. In each tower, from the foot: the Fusion "
                "(its Level), then two Xyz (their Rank). Their monster is as tall as the Fusion and one Xyz.")
        for k, line in enumerate(wrap(note, g["width"])):
            s.text(0, bottom + 16 * k, line, "label")
        bottom += 16 * len(wrap(note, g["width"]))
    bottom = others(s, g, data, bottom + 8)
    cards(s, g, bottom + 8)
    return s


TAKES = {
    "rods": ("Cannons by the Level you hit: rods", rods),
    "sums": ("Cannons by the Level you hit: sums", sums),
    "towers": ("Cannons by the Level you hit: towers", towers),
}

PAGE = """<!doctype html><html><head><meta charset="utf-8"><style>{fonts}
:root{{--paper:{paper};--ink:{ink};--fus:{fus};--xyz:{xyz};--eff:{eff}}}
*{{box-sizing:border-box}} body{{margin:0;background:var(--paper);color:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.page{{width:{pw}px;margin:0 auto;padding:{pad}px {m}px {pad}px}}
svg{{display:block;overflow:visible}} svg text{{fill:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.big{{font-size:24px;line-height:32px;letter-spacing:-0.01em;margin:0 0 {l}px}}
</style></head><body><div class="page" id="v"><p class="big">{title}</p>{svg}</div></body></html>"""


def page(name, form, mode, data):
    title, fn = TAKES[name]
    g = GRID[form]
    return PAGE.format(fonts=FONTS, pw=g["width"] + (96 if form == "desk" else 48), m=48 if form == "desk" else 24, pad=48,
                       l=L, title=esc(title), svg=fn(form, data).svg(), **PALETTE[mode])


count = 0
PIECES = [C]
for name in TAKES:
    for form in GRID:
        for mode in PALETTE:
            open(f"{out}/r2-{name}-{form}-{mode}.html", "w").write(page(name, form, mode, C["byTarget"]))
            count += 1
    # The same take with the Extra Deck less its Level 3 Fusion: the deck decides which Levels have a row.
    PIECES[0] = C["without"]
    for form in GRID:
        open(f"{out}/r2-{name}-{form}-without.html", "w").write(page(name, form, "light", C["without"]["byTarget"]))
        count += 1
    PIECES[0] = C
print("written", count)
