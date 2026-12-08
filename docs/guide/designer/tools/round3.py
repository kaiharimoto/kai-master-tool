"""The Cannons visual, round three (kai, 2026-12-08 17:50Z–18:55Z; docs/guide/DESIGNER.md §6¾): rods, the splits the deck pays.

For a target of Level or Rank T, every total N from T to 2T − 1 has one split: two Xyz of Rank R = N − T and a Fusion of
Level F = 2T − N (at N = T, two Rank 0 Xyz). kai (18:55Z): the visual shows only the splits the deck's range pays, and no
faint rows. The deck here is the sample range, as Ranks and Levels only (Xyz pairs at 2, 3, 4, 5 and 7; Fusions at Levels
1 to 5).

    python3 -I round3.py <designer.json> <fonts.css> <out_dir>   (then shoot.js, and boards3.py for the boards)

Desktop, two compositions for kai to compare: the table of totals by Level or Rank and the six panels three across; or the
table and one panel across the width for the target in view (7 by default). Phone: the table, then the six panels in order.
One square size for every target in a composition. Every number is read from designer.json (BookDesignerSamplesTest, from
Lookups.Cannons.splits). Filled shapes and type only; words in ink on paper, never on a fill.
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

# Card-type colours (DESIGNER.md §5): Fusion purple, Xyz black at 85 % (dark: white at 38 %), their monster brown.
PALETTE = {
    "light": dict(paper="#ffffff", ink="#000000", fus="#9B78D6", xyz="rgba(0,0,0,0.85)", eff="#A35E2B"),
    "dark": dict(paper="#000000", ink="#ffffff", fus="#A98BDB", xyz="rgba(255,255,255,0.38)", eff="#C8834F"),
}
CAP = 0.7
# Only the splits the deck pays (kai, 18:55Z). Lookups keeps every split of the game's range, each with what it needs.
SP = {e["t"]: [r for r in e["rows"] if r["paid"]] for e in R["splits"]}
NONE = "No total pays a Level or Rank {t} with this Extra Deck."
if len(sys.argv) > 4:
    LEAD = tuple(int(t) for t in sys.argv[4].split(","))  # a check of the empty state: targets the range cannot pay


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


def para(s, x, y, words, width):
    lines = wrap(words, width)
    for k, line in enumerate(lines):
        s.text(x, y + 16 * k, line, "label")
    return y + 16 * len(lines)


def head(s, g, y):
    w = g["width"]
    rule = ("N is every card in both hands and on both fields as Cannons resolves; T is the Level or Rank of their monster. "
            "Every total from T to 2T − 1 has one split: banish two Xyz of Rank N − T and a Fusion of Level 2T − N, together "
            "N; one Xyz and the Fusion come back for their monster, T. Drawn here: only the splits this Extra Deck pays.")
    y = para(s, 0, y, rule, w) + 16
    x = 0
    for role, words in (("xyz", "Xyz Monster"), ("fus", "Fusion Monster"), ("eff", "their monster")):
        need = 20 + len(words) * 12 * 0.56 + 24
        if x and x + need > w:
            x, y = 0, y + L
        s.rect(x, y + CAP * 12 - 12, 12, 12, role)
        s.text(x + 20, y, words, "label")
        x += need
    return y + L + 16


def mark(s, x, y, size):
    """A paid total's mark in the table: its two kinds of piece side by side."""
    half = (size - 2) / 2
    s.rect(x, y, half, size, "xyz")
    s.rect(x + half + 2, y, half, size, "fus")


def table(s, g, form, y, view=None):
    """The totals this deck pays, by Level or Rank: a row is what a player memorises. Under each mark, its pieces (R·F).
    With [view], that target's row says it is the one drawn below (in words, beside its label: no box, no line)."""
    lo = min(r["n"] for t in LEAD for r in SP[t])
    hi = max(r["n"] for t in LEAD for r in SP[t])
    label = 104 + 16 if form == "desk" else 40
    # A target no total pays says so in its row, in words (kai, 18:55Z, through the lead).
    cw = (g["width"] - label) / (hi - lo + 1)
    size = 16 if form == "desk" else 14
    s.text(0, y, "Their Level or Rank, by the total of cards", "label")
    y += L
    for n in range(lo, hi + 1):
        s.text(label + (n - lo) * cw + size / 2, y, str(n), "label", anchor="middle")
    y += L
    for t in LEAD:
        s.text(0, y, str(t), "body", weight=500)
        if t == view:
            s.text(28, y + 2, "below", "label")
        if not SP[t]:
            s.text(label, y + 2, NONE.format(t=t), "label")
        for r in SP[t]:
            x = label + (r["n"] - lo) * cw
            mark(s, x, y + 4, size)
            s.text(x + size / 2, y + size + 8, f"{r['rank']}·{r['level']}", "label", anchor="middle")
        y += L + 16 + (8 if form == "desk" else 4)
    y = para(s, 0, y + 4, "A mark at each total this Extra Deck pays; under it, its pieces: the Xyz's Rank · the Fusion's Level.", g["width"])
    return y + 24


def unit(width, gap=4):
    """One square size for every target in a composition, so a 5 is as long at Level 10 as at Level 6."""
    longest = max(r["n"] for t in LEAD for r in SP[t])
    return min(24, (width - 2 * gap) / longest)


def rows(s, x0, yy, t, u, hh, notation_beside):
    """A target's paid splits: the total and kai's notation, then the rods — the N cards as two Xyz and the Fusion end to
    end, one square a card — and their monster's rod under the last two pieces, exactly as long."""
    gap = 4
    cell = u - 2
    if not SP[t]:
        return para(s, 0 if notation_beside else x0, yy, NONE.format(t=t), 560 if notation_beside else 224) + 16
    for r in SP[t]:
        n, rank, level = r["n"], r["rank"], r["level"]
        if notation_beside:
            s.text(0, yy + 6, f"{n}", "body", weight=500)
            s.text(32, yy + 6, f"{rank} + {rank} + {level}", "body")
        else:
            s.text(x0, yy, f"{n}", "body", weight=500)
            s.text(x0 + 32, yy, f"{rank} + {rank} + {level}", "body")
            yy += L
        x = x0
        for k, role in ((rank, "xyz"), (rank, "xyz"), (level, "fus")):
            for i in range(k):
                s.rect(x + i * u, yy, cell, hh, role)
            x += k * u + (gap if k else 0)
        tail = x0 + rank * u + (gap if rank else 0)
        for i in range(rank):
            s.rect(tail + i * u, yy + hh + 3, cell, hh, "eff")
        for i in range(level):
            s.rect(tail + rank * u + (gap if rank else 0) + i * u, yy + hh + 3, cell, hh, "eff")
        yy += 2 * hh + 3 + 16
    return yy


def footer(s, g, y):
    rest = [(t, [r["n"] for r in rows_]) for t, rows_ in sorted(SP.items()) if t not in LEAD and rows_]
    words = "Any Level or Rank reads the same way. This Extra Deck also pays: " + \
        "; ".join(f"{t} at {', '.join(map(str, ns))}" for t, ns in rest) + "."
    y = para(s, 0, y, words, g["width"]) + 8
    ranks = ", ".join(map(str, R["ranks"]))
    levels = f"{R['levels'][0]} to {R['levels'][-1]}"
    return para(s, 0, y, f"This Extra Deck: two Xyz at each of Ranks {ranks}; a Fusion at each of Levels {levels}.", g["width"])


def desk_six():
    g = GRID["desk"]
    s = Svg(g["width"])
    y = head(s, g, 0)
    y = table(s, g, "desk", y)
    u = unit(span(g, 2))
    for row in (LEAD[:3], LEAD[3:]):
        bottom = y
        for i, t in enumerate(row):
            x0 = cx(g, 1 + 2 * i)
            s.text(x0, y, f"Level or Rank {t}", "big")
            bottom = max(bottom, rows(s, x0, y + 40, t, u, 12, False))
        y = bottom + 8
    footer(s, g, y)
    return s


def desk_one(view):
    """The table, then only the target in view, across the width: notation in column 1, rods from column 2."""
    g = GRID["desk"]
    s = Svg(g["width"])
    y = head(s, g, 0)
    y = table(s, g, "desk", y, view)
    s.text(0, y + 8, f"Level or Rank {view}", "big")
    y = rows(s, cx(g, 2), y + 56, view, unit(span(g, 5)), 16, True)
    footer(s, g, y + 8)
    return s


def phone():
    g = GRID["phone"]
    s = Svg(g["width"])
    y = head(s, g, 0)
    y = table(s, g, "phone", y)
    u = unit(g["width"])
    for t in LEAD:
        s.text(0, y, f"Level or Rank {t}", "big")
        y = rows(s, 0, y + 40, t, u, 14, False) + 8
    footer(s, g, y)
    return s


PAGE = """<!doctype html><html><head><meta charset="utf-8"><style>{fonts}
:root{{--paper:{paper};--ink:{ink};--fus:{fus};--xyz:{xyz};--eff:{eff}}}
*{{box-sizing:border-box}} body{{margin:0;background:var(--paper);color:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.page{{width:{pw}px;margin:0 auto;padding:{pad}px {m}px {pad}px}}
svg{{display:block;overflow:visible}} svg text{{fill:var(--ink);font-family:BookSans,BookFallback,sans-serif}}
.big{{font-size:24px;line-height:32px;letter-spacing:-0.01em;margin:0 0 {l}px}}
</style></head><body><div class="page" id="v"><p class="big">{title}</p>{svg}</div></body></html>"""
TITLE = "Cannons by the Level or Rank you hit"


def page(form, mode, svg):
    g = GRID[form]
    return PAGE.format(fonts=FONTS, pw=g["width"] + (96 if form == "desk" else 48), m=48 if form == "desk" else 24,
                       pad=48 if form == "desk" else 24, l=L, title=esc(TITLE), svg=svg.svg(), **PALETTE[mode])


n = 0
for mode in PALETTE:
    open(f"{out}/r3-desk-{mode}.html", "w").write(page("desk", mode, desk_six()))
    open(f"{out}/r3-phone-{mode}.html", "w").write(page("phone", mode, phone()))
    for view in (7, 8):
        open(f"{out}/r3-desk1-{view}-{mode}.html", "w").write(page("desk", mode, desk_one(view)))
    n += 4
print("written", n)
