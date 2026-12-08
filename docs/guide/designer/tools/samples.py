"""The designer's samples (kai, 2026-12-08; docs/guide/DESIGNER.md): three explanatory visuals of Simultaneous Equation
Cannons and one tailored section, each a desktop and a phone composition, in light and dark.

    python3 -I samples.py <designer.json> <fonts.css> <out_dir>

Every number is read from designer.json, which BookDesignerSamplesTest writes from the app's Lookups and GuideFacts. What
is drawn: filled shapes and type, nothing else (no strokes, no outlines, no boxes). Type is frame A's three sizes in ink;
colour is three roles (Fusion's Level, the Xyz's Rank, their monster) from the validated palette, each named in type
beside its marks, so colour is never the only carrier.
"""
import html
import json
import sys

src, fonts_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
D = json.load(open(src))
FONTS = open(fonts_path).read()
C = D["cannons"]
B = C["board"]
O = D["odds"]
L = 24

GRID = {
    "desk": dict(col=104, gut=16, width=704),
    "phone": dict(col=52, gut=8, width=352),
}

# The palette (docs/guide/DESIGNER.md §5): the reference palette's first three slots, the only three that pass every pair in
# both modes. Light on paper #ffffff, dark on the reader's ink paper #000000. Ink and its tint are the guide's own.
PALETTE = {
    "light": dict(paper="#ffffff", ink="#000000", tint="#e6e6e6", f="#257de0", r="#f47230", t="#00b894"),
    "dark": dict(paper="#000000", ink="#ffffff", tint="#2b2b2b", f="#338ced", r="#e76624", t="#00a888"),
}
CAP = 0.7  # Instrument Sans: a capital's height for its size, near enough for a sample


def esc(s):
    return html.escape(str(s))


class Svg:
    def __init__(self, width):
        self.w = width
        self.h = 0
        self.ops = []

    def rect(self, x, y, w, h, role):
        self.ops.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="var(--{role})"/>')
        self.h = max(self.h, y + h)

    def text(self, x, top, s, kind="body", anchor="start", weight=None):
        size = {"label": 12, "body": 16, "big": 24}[kind]
        wt = weight or (500 if kind == "label" else 400)
        track = ' letter-spacing="-0.24"' if kind == "big" else ""
        base = top + CAP * size
        a = f' text-anchor="{anchor}"' if anchor != "start" else ""
        self.ops.append(f'<text x="{x:.1f}" y="{base:.1f}" font-size="{size}" font-weight="{wt}"{track}{a}>{esc(s)}</text>')
        self.h = max(self.h, top + (L if kind != "big" else 32))

    def svg(self):
        h = (int(self.h + L - 1) // L) * L
        return f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{h}" viewBox="0 0 {self.w} {h}">' + "".join(self.ops) + "</svg>"


def cx(g, n):
    return (n - 1) * (g["col"] + g["gut"])


# ---- 1. Two sums, as lengths: N = F + 2R and T = F + R, every card a unit ---------------------------------------------

def wrap(text, width, size=12, per=0.56):
    """Words broken to [width] at [size] (an estimate of the face's average advance: a sample's, not the app's measure)."""
    out, line = [], ""
    for w in text.split():
        t = (line + " " + w).strip()
        if len(t) * size * per <= width or not line:
            line = t
        else:
            out.append(line)
            line = w
    if line:
        out.append(line)
    return out


def sums(form):
    g = GRID[form]
    s = Svg(g["width"])
    n, t, r, f = B["n"], B["t"], B["rank"], B["level"]
    zones = [("Their", "hand", B["them"]["hand"]), ("Their", "field", len(B["them"]["monsters"]) + len(B["them"]["spells"])),
             ("Your", "hand", B["you"]["hand"]), ("Your", "field", len(B["you"]["monsters"]) + len(B["you"]["spells"]))]
    target = B["target"]
    rows = [
        ("N", f"every card in both hands and on the field", [("ink", n, None)], zones, f"= {n}"),
        ("F + 2R", "paid from your Extra Deck", [("f", f, f"Fusion, Level {f}"), ("r", r, f"Xyz, Rank {r}"), ("r", r, f"Xyz, Rank {r}")], None, f"{f} + {r} + {r} = {n}"),
        ("F + R", "paid again, from what you banished", [("f", f, f"Fusion, Level {f}"), ("r", r, f"Xyz, Rank {r}")], None, f"{f} + {r} = {t}"),
        ("T", "the Level of their monster", [("t", t, f"{target}, Level {t}")], None, f"= {t}"),
    ]
    if form == "desk":
        x0, pitch, cell = cx(g, 2), 40, 38
        y = 0
        for sym, words, runs, zl, eq in rows:
            s.text(cx(g, 1), y, sym, "big")
            for k, line in enumerate(wrap(words, g["col"])):
                s.text(cx(g, 1), y + 32 + 16 * k, line, "label")
            x = x0
            for role, k, name in runs:
                for i in range(k):
                    s.rect(x + i * pitch, y, cell, L, role)
                if name:
                    s.text(x, y + 32, name, "label")
                x += k * pitch
            if zl:
                zx = x0
                for a, b, k in zl:
                    s.text(zx, y + 32, f"{a} {b} {k}", "label")
                    zx += k * pitch
            s.text(x + 16, y, eq, "body")
            y += 5 * L
    else:
        x0, pitch, cell = 0, 30, 28
        y = 0
        for sym, words, runs, zl, eq in rows:
            s.text(0, y, sym, "big")
            s.text(cx(g, 3), y, eq, "body")
            y += 32 + 8
            for k, line in enumerate(wrap(words, g["width"])):
                s.text(0, y + 16 * k, line, "label")
            y += L
            x = x0
            names = []
            for role, k, name in runs:
                for i in range(k):
                    s.rect(x + i * pitch, y, cell, L, role)
                names.append((x, k, name))
                x += k * pitch
            if zl:
                zx = x0
                for a, b, k in zl:
                    s.text(zx, y + 32, a, "label")
                    s.text(zx, y + 48, f"{b} {k}", "label")
                    zx += k * pitch
                y += 72
            else:
                for nx, k, name in names:
                    short = name if len(name) * 12 * 0.56 <= k * pitch - 4 else name.split(",")[0] + " " + name.split()[-1]
                    s.text(nx, y + 32, short, "label")
                y += 56
            y += L
    return s


# ---- 2. Which totals can pay: a field of marks, a mark where a pair makes the total ------------------------------------

def field(form):
    g = GRID[form]
    s = Svg(g["width"])
    rows = C["rows"]
    ranks = sorted(int(k) for k in C["ranks"])
    n, t = B["n"], B["t"]
    solved = (B["rank"], B["level"])
    none = [str(row["n"]) for row in rows if not row["pairs"]]

    def mark(x, top, total, rank, level):
        hit = (rank, level) == solved and total == n
        s.rect(x, top, L, L, "t" if hit else "ink")
        # The Fusion's Level beside the mark, its capitals centred on the mark's height.
        s.ops.append(f'<text x="{x + L + 6:.1f}" y="{top + (L + 11.2) / 2:.1f}" font-size="16">{level}</text>')

    def notes(x, top, width):
        lines = wrap(f"Beside a mark, the Fusion's Level that makes the total with two Xyz of that Rank. No pair makes {', '.join(none[:-1])} or {none[-1]}.", width) + [""] + \
            wrap(f"Your board's {n}: three pairs. The one in colour also adds to their monster's {t}: {solved[1]} + {solved[0]} + {solved[0]} = {n}, {solved[1]} + {solved[0]} = {t}.", width)
        for k, line in enumerate(lines):
            if line:
                s.text(x, top + 16 * k, line, "label")

    if form == "desk":
        x0 = cx(g, 2)
        pitch = (g["width"] - x0) / len(rows)
        s.text(cx(g, 1), 0, "Total", "label")
        for i, row in enumerate(rows):
            s.text(x0 + i * pitch, 0, str(row["n"]), "body", weight=500 if row["n"] == n else 400)
        s.text(x0 + rows.index(next(r for r in rows if r["n"] == n)) * pitch, L - 4, "your board", "label")
        for j, rank in enumerate(ranks):
            top = 2 * L + j * 2 * L
            s.text(cx(g, 1), top, f"Two Rank {rank}", "label")
            for i, row in enumerate(rows):
                for p in row["pairs"]:
                    if p["rank"] == rank:
                        mark(x0 + i * pitch, top, row["n"], rank, p["level"])
        notes(x0, 2 * L + len(ranks) * 2 * L, g["width"] - x0)
    else:
        s.text(0, 0, "Total", "label")
        for j, rank in enumerate(ranks):
            s.text(cx(g, 2 + j), 0, f"Rank {rank}", "label")
        for i, row in enumerate(rows):
            top = L + 8 + i * 32
            s.text(0, top, str(row["n"]), "body", weight=500 if row["n"] == n else 400)
            if row["n"] == n:
                s.text(cx(g, 5), top + 4, "your board", "label")
            for p in row["pairs"]:
                mark(cx(g, 2 + ranks.index(p["rank"])), top, row["n"], p["rank"], p["level"])
        notes(0, L + 8 + len(rows) * 32 + 8, g["width"])
    return s


# ---- 3. The two payments, in three moves --------------------------------------------------------------------------------

def moves(form):
    g = GRID[form]
    s = Svg(g["width"])
    n, t, r, f = B["n"], B["t"], B["rank"], B["level"]
    them, you = B["them"], B["you"]
    tf = len(them["monsters"]) + len(them["spells"])
    yf = len(you["monsters"]) + len(you["spells"])
    H = 1.4583

    def cards(x, y, k, role, w, gap=4):
        for i in range(k):
            s.rect(x + i * (w + gap), y, w, w * H, role)
        return x + k * (w + gap)

    def big_card(x, y, w, role, number, name):
        s.rect(x, y, w, w * H, role)
        s.text(x, y + w * H + 8, number, "big")
        if name:
            s.text(x, y + w * H + 40, name, "label")

    def count(x, y, small):
        s.text(x, y, "1  Count", "label")
        s.text(x, y + L, f"{n} cards", "big")
        yy = y + 2 * L + 16
        cx_ = cards(x, yy, them["hand"], "ink", small)
        cards(cx_ + 8, yy, tf, "ink", small)
        s.text(x, yy + small * H + 8, f"Theirs: hand {them['hand']}, field {tf}", "label")
        yy += small * H + 40
        cx_ = cards(x, yy, you["hand"], "ink", small)
        cards(cx_ + 8, yy, yf, "ink", small)
        s.text(x, yy + small * H + 8, f"Yours: hand {you['hand']}, field {yf}", "label")
        return yy + small * H + 32

    def pay(x, y, w, gap):
        s.text(x, y, f"2  Pay {n}", "label")
        yy = y + L
        big_card(x, yy, w, "f", str(f), "Fusion")
        big_card(x + w + gap, yy, w, "r", str(r), "Xyz")
        big_card(x + 2 * (w + gap), yy, w, "r", str(r), "Xyz")
        s.text(x, yy + w * H + 64, "from your Extra Deck, banished", "label")
        return yy + w * H + 88

    def again(x, y, w, gap, small):
        s.text(x, y, f"3  Pay again {t}", "label")
        yy = y + L
        big_card(x, yy, w, "f", str(f), "Fusion")
        big_card(x + w + gap, yy, w, "r", str(r), "Xyz")
        big_card(x + 2 * (w + gap) + 2 * gap, yy, w, "t", str(t), "their monster")
        yy += w * H + 72
        cards(x, yy, tf, "tint", small)
        s.text(x, yy + small * H + 8, f"Their field, {tf} cards: banished", "label")
        return yy + small * H + 32

    if form == "desk":
        count(cx(g, 1), 0, 16)
        pay(cx(g, 3), 0, 40, 8)
        again(cx(g, 5), 0, 40, 8, 16)
    else:
        y = count(0, 0, 16)
        y = pay(0, y + 8, 48, 12)
        again(0, y + 8, 48, 12, 16)
    return s


VISUALS = {
    "sums": ("Two sums, as lengths", sums, "Every card in play is a unit; the three monsters paid make the same length, and two of them make their monster's."),
    "field": ("Which totals can pay", field, "The table as a field: a mark where a pair makes the total."),
    "moves": ("The two payments", moves, "The board counted, paid from the Extra Deck, then paid again from what was banished."),
}

PAGE = """<!doctype html><html><head><meta charset="utf-8"><style>{fonts}
:root{{--paper:{paper};--ink:{ink};--tint:{tint};--f:{f};--r:{r};--t:{t}}}
*{{box-sizing:border-box}} body{{margin:0;background:var(--paper);color:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.page{{width:{pw}px;margin:0 auto;padding:{pad}px {m}px {pad}px}}
svg{{display:block;overflow:visible}} svg text{{fill:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.big{{font-size:24px;line-height:32px;letter-spacing:-0.01em;margin:0 0 {l}px {hang}px}}
.lab{{font-size:12px;line-height:24px;font-weight:500;margin:0}}
</style></head><body><div class="page" id="v"><p class="big">{title}</p>{svg}</div></body></html>"""


def page(name, form, mode):
    title, fn, _ = VISUALS[name]
    g = GRID[form]
    p = PALETTE[mode]
    hang = cx(g, 2) if form == "desk" else 0
    return PAGE.format(fonts=FONTS, pw=g["width"] + (96 if form == "desk" else 48), m=48 if form == "desk" else 24, pad=48,
                       l=L, hang=hang, title=esc(title), svg=fn(form).svg(), **p)


for name in VISUALS:
    for form in GRID:
        for mode in PALETTE:
            open(f"{out}/{name}-{form}-{mode}.html", "w").write(page(name, form, mode))
print("written", len(VISUALS) * 4)
