"""The Cannons visual, round three (kai, 2026-12-08 ~17:50Z–18:00Z; docs/guide/DESIGNER.md §6¾): rods, every split.

For a target of Level or Rank T, every total N the card's arithmetic allows, from T (two Rank 0 Xyz) to 2T − 1 (a Level 1
Fusion), each with its one split: two Xyz of Rank R = N − T and a Fusion of Level F = 2T − N. The rows the deck pays are in
full colour; the rest are the same shapes, fainter, with what is missing in words — the reference and the deck's own answer
at once. The deck here is the sample range, as Ranks and Levels only (Xyz pairs at 2, 3, 4, 5 and 7; Fusions at Levels 1 to 5).

    python3 -I round3.py <designer.json> <fonts.css> <out_dir>   (then shoot.js, and boards3.py for the boards)

Desktop: a table of totals by Level or Rank, then the six panels three across. Phone: a screen with the table, then one
Level or Rank a screen. Every number and every word of what is missing is read from designer.json (BookDesignerSamplesTest,
from Lookups.Cannons.splits). Filled shapes and type only; words in ink on paper, never on a fill.
"""
import html
import json
import sys

src, fonts_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
D = json.load(open(src))
FONTS = open(fonts_path).read()
R = D["cannons"]["range"]
L = 24
LEAD = (4, 6, 7, 8, 9, 10)
GRID = {"desk": dict(col=104, gut=16, width=704), "phone": dict(col=52, gut=8, width=352)}

# Card-type colours (DESIGNER.md §5): Fusion purple, Xyz black at 85 % (dark: white at 38 %), their monster brown. A split the
# deck cannot pay keeps its shapes at `faint` of their colour, per theme so every faint shape stays at 1.5 : 1 or more on its
# paper (the faintest being the Fusion in light at 0.4, 1.56 : 1, and the Xyz in dark at 0.5, white at 19 %, 1.61 : 1); its
# words say what it needs, so faintness never carries alone.
PALETTE = {
    "light": dict(paper="#ffffff", ink="#000000", fus="#9B78D6", xyz="rgba(0,0,0,0.85)", eff="#A35E2B", faint="0.4"),
    "dark": dict(paper="#000000", ink="#ffffff", fus="#A98BDB", xyz="rgba(255,255,255,0.38)", eff="#C8834F", faint="0.5"),
}
CAP = 0.7


def esc(s):
    return html.escape(str(s))


class Svg:
    def __init__(self, width):
        self.w, self.h, self.ops = width, 0, []

    def rect(self, x, y, w, h, role, faint=False):
        o = ' style="fill-opacity:var(--faint)"' if faint else ""
        self.ops.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="var(--{role})"{o}/>')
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


def para(s, x, y, words, width):
    lines = wrap(words, width)
    for k, line in enumerate(lines):
        s.text(x, y + 16 * k, line, "label")
    return y + 16 * len(lines)


# The board draws from T + 1 (the lead, 18:50Z): the 0 + 0 + T row needs two Rank 0 Xyz, so it is drawn only where the deck
# pays it, and one line says so. Lookups keeps the game's true range (Ranks 0 to 13).
SP = {e["t"]: [r for r in e["rows"] if r["rank"] > 0 or r["paid"]] for e in R["splits"]}


def head(s, g, y):
    w = g["width"]
    rule = ("N is every card in both hands and on both fields as Cannons resolves; T is the Level or Rank of their monster. "
            "Every total from T + 1 to 2T − 1 has one split: banish two Xyz of Rank N − T and a Fusion of Level 2T − N, together "
            "N; one Xyz and the Fusion come back for their monster, T.")
    y = para(s, 0, y, rule, w) + 8
    y = para(s, 0, y, "At N = T the split is 0 + 0 + T, which needs two Rank 0 Xyz: drawn only for a deck that has them.", w) + 16
    x = 0
    for role, words in (("xyz", "Xyz Monster"), ("fus", "Fusion Monster"), ("eff", "their monster")):
        need = 20 + len(words) * 12 * 0.56 + 24
        if x and x + need > w:
            x, y = 0, y + L
        s.rect(x, y + CAP * 12 - 12, 12, 12, role)
        s.text(x + 20, y, words, "label")
        x += need
    y += L
    for i, role in enumerate(("xyz", "fus", "eff")):
        s.rect(i * 16, y + CAP * 12 - 12, 12, 12, role, True)
    y = para(s, 56, y, "Fainter: a split this Extra Deck cannot pay, and what it needs.", w - 56)
    return y + 16


def mark(s, x, y, paid, size):
    """A total's mark in the table: its two kinds of piece side by side, full colour where the deck pays it."""
    half = (size - 2) / 2
    s.rect(x, y, half, size, "xyz", not paid)
    s.rect(x + half + 2, y, half, size, "fus", not paid)


def table(s, g, form, y, view=None, numbers=False):
    """Totals by Level or Rank: a mark at every total in a target's range, so the row is what a player memorises. With
    [view], that target's row says it is the one drawn below (in words, beside its label: no box, no line)."""
    lo = min(r["n"] for t in LEAD for r in SP[t])
    hi = max(2 * t - 1 for t in LEAD)
    label = 104 + 16 if form == "desk" else 40
    cw = (g["width"] - label) / (hi - lo + 1)
    size = 16 if form == "desk" else 12
    s.text(0, y, "Their Level or Rank, by the total of cards" if form == "desk" else "Level or Rank, by total", "label")
    y += L
    for n in range(lo, hi + 1):
        s.text(label + (n - lo) * cw + size / 2, y, str(n), "label", anchor="middle")
    y += L
    for t in LEAD:
        s.text(0, y, str(t), "body", weight=500)
        if t == view:
            s.text(28, y + 2, "below", "label")
        for r in SP[t]:
            mark(s, label + (r["n"] - lo) * cw, y + 4, r["paid"], size)
            if numbers:
                # The total's own pieces under its mark, R·F, in ink: the table reads without the panel.
                s.text(label + (r["n"] - lo) * cw + size / 2, y + size + 8, f"{r['rank']}·{r['level']}", "label", anchor="middle")
        y += L + (8 if form == "desk" else 4) + (16 if numbers else 0)
    paid = "; ".join(f"{t} at {', '.join(str(r['n']) for r in SP[t] if r['paid'])}" for t in LEAD)
    under = " Under each mark, its pieces: the Xyz's Rank · the Fusion's Level." if numbers else ""
    y = para(s, 0, y + 4, f"A mark at every total that can pay: full colour where this Extra Deck pays it.{under} Paid: {paid}.", g["width"])
    return y + 24


def rods_panel(s, x0, y0, t, pw, form):
    gap = 4
    big = 2 * t - 1
    u = min(14 if form == "desk" else 20, (pw - 2 * gap) / big)
    cell = u - 2
    hh = 12 if form == "desk" else 14
    s.text(x0, y0, f"Level or Rank {t}", "big")
    yy = y0 + 40

    def piece(x, top, k, role, faint):
        for i in range(k):
            s.rect(x + i * u, top, cell, hh, role, faint)
        return x + k * u + (gap if k else 0)

    for r in SP[t]:
        n, rank, level, paid = r["n"], r["rank"], r["level"], r["paid"]
        wt = 500 if paid else 400
        s.text(x0, yy, f"{n}", "body", weight=wt)
        s.text(x0 + 32, yy, f"{rank} + {rank} + {level}", "body", weight=wt)
        if paid:
            s.text(x0 + pw, yy + 2, "Pays it", "label", anchor="end")
        yy += L
        xs = [x0]
        for k, role in ((rank, "xyz"), (rank, "xyz"), (level, "fus")):
            xs.append(piece(xs[-1], yy, k, role, not paid))
        # Their monster under the last two pieces: a full-height rod, as long as one Xyz and the Fusion together.
        tail = xs[1]
        for i in range(rank):
            s.rect(tail + i * u, yy + hh + 3, cell, hh, "eff", not paid)
        for i in range(level):
            s.rect(tail + rank * u + (gap if rank else 0) + i * u, yy + hh + 3, cell, hh, "eff", not paid)
        yy += 2 * hh + 3 + 6
        if not paid:
            words = r["needs"]
            yy = para(s, x0, yy, words[0].upper() + words[1:], pw)
        yy += 12
    return yy


def wide_panel(s, g, y0, t):
    """The Level or Rank in view, across the width: its notation in column 1, the rods from column 2 at one square size for
    every target (so a 5 is as long at Level 10 as at Level 6), and the words beside the rods."""
    gap = 4
    x0 = cx(g, 2)
    longest = max(2 * v - 1 for v in LEAD)
    u = min(24, (span(g, 5) - 2 * gap) / longest)
    cell = u - 2
    hh = 16
    s.text(0, y0, f"Level or Rank {t}", "big")
    yy = y0 + 48
    for r in SP[t]:
        n, rank, level, paid = r["n"], r["rank"], r["level"], r["paid"]
        wt = 500 if paid else 400
        s.text(0, yy + 6, f"{n}", "body", weight=wt)
        s.text(32, yy + 6, f"{rank} + {rank} + {level}", "body", weight=wt)
        x = x0
        for k, role in ((rank, "xyz"), (rank, "xyz"), (level, "fus")):
            for i in range(k):
                s.rect(x + i * u, yy, cell, hh, role, not paid)
            x += k * u + (gap if k else 0)
        tail = x0 + rank * u + (gap if rank else 0)
        for i in range(rank):
            s.rect(tail + i * u, yy + hh + 3, cell, hh, "eff", not paid)
        for i in range(level):
            s.rect(tail + rank * u + (gap if rank else 0) + i * u, yy + hh + 3, cell, hh, "eff", not paid)
        end = x0 + (2 * rank + level) * u + 2 * gap + 16
        words = "Pays it" if paid else r["needs"][0].upper() + r["needs"][1:]
        bottom = para(s, end, yy + 6, words, g["width"] - end)
        yy = max(yy + 2 * hh + 3, bottom) + (16 if paid else 8)
    return yy


def desk_one(view):
    """The desktop composition the lead asked after: the table, then only the Level or Rank in view."""
    g = GRID["desk"]
    s = Svg(g["width"])
    y = head(s, g, 0)
    y = table(s, g, "desk", y, view, numbers=True)
    y = wide_panel(s, g, y + 8, view)
    footer(s, g, y + 8)
    return s


def footer(s, g, y):
    rest = [(t, [r["n"] for r in rows if r["paid"]]) for t, rows in sorted(SP.items()) if t not in LEAD]
    rest = [(t, ns) for t, ns in rest if ns]
    words = "Any Level or Rank reads the same way. This Extra Deck also pays: " + \
        "; ".join(f"{t} at {', '.join(map(str, ns))}" for t, ns in rest) + "."
    y = para(s, 0, y, words, g["width"]) + 8
    ranks = ", ".join(map(str, R["ranks"]))
    levels = f"{R['levels'][0]} to {R['levels'][-1]}"
    return para(s, 0, y, f"This Extra Deck: two Xyz at each of Ranks {ranks}; a Fusion at each of Levels {levels}.", g["width"])


def desk():
    g = GRID["desk"]
    s = Svg(g["width"])
    y = head(s, g, 0)
    y = table(s, g, "desk", y)
    for row in (LEAD[:3], LEAD[3:]):
        y = max(rods_panel(s, cx(g, 1 + 2 * i), y, t, span(g, 2), "desk") for i, t in enumerate(row)) + 16
    footer(s, g, y)
    return s


def phone_screens():
    """The phone's composition, a screen at a time: the table first, then one Level or Rank a screen."""
    g = GRID["phone"]
    first = Svg(g["width"])
    y = head(first, g, 0)
    y = table(first, g, "phone", y)
    footer(first, g, y)
    screens = [first]
    for t in LEAD:
        s = Svg(g["width"])
        rods_panel(s, 0, 0, t, g["width"], "phone")
        screens.append(s)
    return screens


PAGE = """<!doctype html><html><head><meta charset="utf-8"><style>{fonts}
:root{{--paper:{paper};--ink:{ink};--fus:{fus};--xyz:{xyz};--eff:{eff};--faint:{faint}}}
*{{box-sizing:border-box}} body{{margin:0;background:var(--paper);color:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.page{{width:{pw}px;margin:0 auto;padding:{pad}px {m}px {pad}px}}
svg{{display:block;overflow:visible}} svg text{{fill:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.big{{font-size:24px;line-height:32px;letter-spacing:-0.01em;margin:0 0 {l}px}}
</style></head><body><div class="page" id="v">{title}{svg}</div></body></html>"""
TITLE = "Cannons by the Level or Rank you hit"


def page(form, mode, svg, title=True):
    g = GRID[form]
    t = f'<p class="big">{esc(TITLE)}</p>' if title else ""
    return PAGE.format(fonts=FONTS, pw=g["width"] + (96 if form == "desk" else 48), m=48 if form == "desk" else 24,
                       pad=48 if form == "desk" else 24, l=L, title=t, svg=svg.svg(), **PALETTE[mode])


n = 0
for mode in PALETTE:
    open(f"{out}/r3-desk-{mode}.html", "w").write(page("desk", mode, desk()))
    for view in (7, 8):
        open(f"{out}/r3-desk1-{view}-{mode}.html", "w").write(page("desk", mode, desk_one(view)))
        n += 1
    n += 1
    for i, s in enumerate(phone_screens()):
        open(f"{out}/r3-phone-{i}-{mode}.html", "w").write(page("phone", mode, s, title=(i == 0)))
        n += 1
print("written", n)
