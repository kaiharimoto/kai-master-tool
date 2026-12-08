"""Mock pages for the guide's spacing boards (kai, 2026-12-08): directions A and B on three stretches of the public sample.

    python3 -I gen.py <textbook.json> <fonts.css> <out_dir>

Writes A.html and B.html. Content comes from the sample book only. Frame A's rules: Instrument Sans in three sizes
(label 12 Medium/24, body 16/24, big 24/32), no boxes or rules, whole lines of 24. Cards are grey stand-ins.
"""
import html
import json
import re
import sys

src, fonts_path, out = sys.argv[1], sys.argv[2], sys.argv[3]
book = json.load(open(src))
fonts = open(fonts_path).read()
chapters = {c["id"]: c for c in book["chapters"]}
number = {c["id"]: i + 1 for i, c in enumerate(book["chapters"])}

KIND = {"choke": "Choke point", "tip": "Tip", "ruling": "Ruling", "misplay": "Common misplay"}
CARD_RE = re.compile(r"\[\[([^\]#^|]+)\]\]")


def esc(t):
    return html.escape(t, quote=False)


def words(t):
    """[[Card]] as its name after a small grey tile, as frame A marks a name; newlines as paragraphs."""
    out = []
    for para in t.split("\n"):
        p = esc(para)
        p = CARD_RE.sub(lambda m: f'<span class="mk"></span>{m.group(1)}', p)
        out.append(f"<p>{p}</p>")
    return "".join(out)


def named(t):
    return CARD_RE.findall(t)


def art(cls="art"):
    return f'<div class="{cls}"></div>'


def callout(b):
    return (
        f'<div class="callout">{art("cart")}<div><div class="lab">{KIND.get(b.get("kind"), "Note")} · {esc(b.get("card", ""))}</div>'
        f'{words(b["text"])}</div></div>'
    )


def cards(b):
    rows = []
    for c in b["cards"]:
        rows.append(
            f'<div class="entry">{art()}<div><div class="nm">{esc(c["card"])} <span class="x">×{c.get("copies", 1)}</span></div>'
            f'<p>{esc(c.get("note", ""))}</p></div></div>'
        )
    return f'<div class="cards wide">{"".join(rows)}</div>'


CANNONS = [  # the sample's made-up Extra Deck, as BookSample.cannonsExtra makes it (Lookups.cannons)
    (5, ["1|clears 3", "", ""]), (6, None), (7, ["3|clears 5", "1|clears 4", ""]), (8, None),
    (9, ["5|clears 7", "3|clears 6", "1|clears 5"]), (10, None), (11, ["7|clears 9", "5|clears 8", "3|clears 7"]), (12, None),
    (13, ["", "7|clears 10", "5|clears 9"]), (14, None), (15, ["", "", "7|clears 11"]),
]


KEY = [  # the key under the table, as Lookups.cannons makes it from the same Extra Deck: each Rank, then each Level
    ("Rank 2", [("Two-Star Sentry", 2)]), ("Rank 3", [("Three-Star Lancer", 1), ("Three-Star Herald", 1)]),
    ("Rank 4", [("Four-Star Archer", 2)]), ("Level 1", [("One-Star Wisp", 1)]), ("Level 3", [("Three-Star Chimera", 1)]),
    ("Level 5", [("Five-Star Hydra", 1)]), ("Level 7", [("Seven-Star Golem", 1)]),
]


def lookup():
    head = '<div class="tr th"><div class="lab">Cards</div>' + "".join(f'<div class="lab">Rank {r}</div>' for r in (2, 3, 4)) + "</div>"
    rows = []
    for n, cells in CANNONS:
        if cells is None:
            rows.append(f'<div class="tr"><div class="rh">{n}</div><div class="none">No pair makes it.</div></div>')
            continue
        cs = "".join(
            (f'<div><div>{c.split("|")[0]}</div><div class="lab">{c.split("|")[1]}</div></div>' if c else "<div></div>") for c in cells
        )
        rows.append(f'<div class="tr"><div class="rh">{n}</div>{cs}</div>')
    lead = (
        '<div class="lab">The Fusion\'s Level, by the Rank of the two Xyz</div>'
        "<p>Under each Level, “clears” gives the Level or Rank a face-up monster of theirs must have for that pair to banish their whole field as well.</p>"
    )
    note = (
        '<div class="lab">How to read it</div>'
        "<p>Find the cards in both hands and on the field in the first column, then read across: each Level is a Fusion to banish "
        "with the two Xyz of its column's Rank. Under it, the Level or Rank of a face-up monster of theirs the pair can then clear. "
        "A row that says no pair is a total this Extra Deck cannot make: the Cannons cannot resolve at it. A blank under a Rank in a "
        "row with pairs means this Extra Deck has no Fusion of the Level that Rank would need there.</p>"
    )
    key = "".join(
        f'<div class="kg"><div class="kh"><span class="lab">{esc(h)}</span><span class="lab">{sum(n for _, n in cs)}</span></div>'
        + "".join(f'<div class="kr"><span class="kn">{n}</span><span>{esc(c)}</span></div>' for c, n in cs)
        + "</div>"
        for h, cs in KEY
    )
    return f'<div class="lookup wide">{lead}<div class="tbl">{head}{"".join(rows)}</div>{note}<div class="key">{key}</div></div>'


def formula(b, numbered):
    m = esc(b["math"]).replace(" - ", " − ")
    num = f'<span class="eq">({numbered})</span>' if numbered else ""
    return f'<div class="formula wide"><div class="math"><span>{m}</span>{num}</div></div>', words(b.get("words", ""))


def row(main, aside="", kind="", keep=False):
    """One block: [main] in the measure or the grid, [aside] what B puts in the margin beside it (flow elsewhere)."""
    a = f'<div class="aside {kind}">{aside}</div>' if aside else ""
    return f'<div class="row{" keep" if keep else ""}">{a}<div class="mainb">{main}</div></div>'


def section(s, chapter_no):
    blocks = s["blocks"]
    out = [f'<h3 class="big">{esc(s["title"])}</h3>']
    i = 0
    while i < len(blocks):
        b = blocks[i]
        t = b["type"]
        if t == "callout":
            nxt = blocks[i + 1] if i + 1 < len(blocks) and blocks[i + 1]["type"] == "text" else None
            if nxt is not None:
                # B: the callout in the margin beside the paragraph it belongs to.
                lab = f'<div class="hang lab">{esc(nxt.get("label", ""))}</div>' if nxt.get("label") else ""
                out.append(row(f'<div class="prose">{lab}{words(nxt["text"])}</div>', callout(b), "co"))
                i += 2
                continue
            out.append(row(f'<div class="prose">{callout(b)}</div>'))
        elif t == "text":
            lab = f'<div class="hang lab">{esc(b.get("label", ""))}</div>' if b.get("label") else ""
            thumbs = "".join(f'<div class="thumb">{art("tart")}<div class="lab">{esc(n)}</div></div>' for n in dict.fromkeys(named(b["text"])))
            out.append(row(f'<div class="prose">{lab}{words(b["text"])}</div>', thumbs, "th"))
        elif t == "cards":
            out.append(row(cards(b), keep=True))
        elif t == "formula":
            no = f"{chapter_no}.1" if b.get("ref") == "eq-cannons" else None
            m, w = formula(b, no)
            out.append(row(m + f'<div class="prose fw">{w}</div>', f'<div class="fwm">{w}</div>', "fm"))
        elif t == "lookup":
            out.append(row(lookup(), keep=True))
        i += 1
    return f'<section class="section" id="{s["id"]}">{"".join(out)}</section>'


def chapter(cid, sections=None, opener=True):
    c = chapters[cid]
    n = number[cid]
    secs = [s for s in c["sections"] if sections is None or s["id"] in sections]
    head = (
        f'<div class="opener"><div class="hang big num">{n:02d}</div><div><h2 class="big">{esc(c["title"])}</h2>'
        f'<p class="sum">{esc(c.get("summary", ""))}</p></div></div>'
        if opener else ""
    )
    return head + "".join(section(s, n) for s in secs)


STRETCHES = [
    ("prose", chapter("where-it-breaks")),
    ("cards", chapter("how-it-works", ["how-it-works/starters-14-cards", "how-it-works/engine-6-cards"], opener=False)),
    (
        "maths",
        chapter(
            "simultaneous-equation-cannons-from-zero",
            ["simultaneous-equation-cannons-from-zero/two-sums-so-two-equations", "simultaneous-equation-cannons-from-zero/the-table-for-this-extra-deck"],
            opener=False,
        ),
    ),
]

RAIL = "".join(f'<li><span class="n">{i + 1:02d}</span><span>{esc(c["title"])}</span></li>' for i, c in enumerate(book["chapters"]))

CSS = """
*{box-sizing:border-box} body{margin:0;background:#fff;color:#000;font-family:BookSans,BookFallback,sans-serif;font-size:16px;line-height:24px}
p{margin:0} h2,h3{margin:0;font-weight:400}
.big{font-size:24px;line-height:32px;letter-spacing:-0.01em}
.lab{font-size:12px;line-height:24px;font-weight:500}
.mk{display:inline-block;width:8px;height:12px;background:#cfcfcf;margin:0 4px 0 1px;vertical-align:-1px}
.art{width:52px;height:76px;background:#dcdcdc;flex:none} .cart{width:40px;height:58px;background:#dcdcdc;flex:none}
.tart{width:40px;height:58px;background:#dcdcdc}
/* the vertical scale: 1 line between blocks, 2 before a section, 4 before a chapter */
.stretch{padding:0 0 24px} .stretch+.stretch{margin-top:96px}
.opener+.section{margin-top:48px} .section+.section{margin-top:48px}
.section>h3+.row{margin-top:24px} .row+.row{margin-top:24px}
.opener{display:grid;grid-template-columns:60px 1fr} .sum{margin-top:8px}
.rail{display:none}
/* phone: only headings hang; body takes the whole width */
.page{width:400px;max-width:100%;margin:0 auto;padding:24px 24px 48px}
.row{display:flex;flex-direction:column;gap:24px}
.aside.th,.aside.fm{display:none}
.hang.lab{display:block}
.callout{display:flex;gap:8px}
.cards{display:grid;grid-template-columns:1fr;row-gap:24px}
.entry{display:flex;gap:8px} .nm{font-weight:500} .x{font-weight:400}
.formula .math{display:flex;justify-content:space-between;align-items:baseline}
.fw{margin-top:0}
.tbl .tr{display:grid;grid-template-columns:52px repeat(3,1fr);column-gap:8px}
.tbl .tr .none{grid-column:2/-1}
.lookup p{margin-bottom:24px}
.lookup .tbl{margin-bottom:24px}
.key{display:grid;grid-template-columns:1fr;row-gap:24px}
.kh{display:flex;justify-content:space-between} .kr{display:grid;grid-template-columns:28px 1fr} .kn{font-weight:500}
@media (min-width:800px){
  .key{grid-template-columns:repeat(4,1fr);column-gap:24px;max-width:none}
  .page{width:auto;max-width:none;padding:72px 48px 96px;display:flex;justify-content:center;gap:48px}
  .main{width:min(1200px,100%);padding-left:120px;position:relative}
  .hang{position:absolute;left:-120px;width:96px}
  .opener{display:block;position:relative} .opener .num{top:0}
  .prose{position:relative;max-width:600px}
  .prose .hang.lab{top:0}
  .callout{gap:16px} .cart{width:52px;height:76px}
  .cards{grid-template-columns:1fr 1fr;column-gap:24px}
  .entry{gap:16px} .art{width:64px;height:93px}
  .row>.aside{max-width:600px}
  .tbl .tr{grid-template-columns:96px repeat(3,160px);column-gap:24px}
  .lookup p{max-width:600px}
  .formula{max-width:600px}
}
@media (min-width:1232px){
  .rail{display:block;width:256px;flex:none;position:sticky;top:24px;align-self:start}
  .rail ol{list-style:none;margin:0;padding:0} .rail li{display:grid;grid-template-columns:40px 1fr} .rail li+li{margin-top:8px} .rail .n{font-weight:500}
  .main{width:min(1200px,calc(100% - 304px))}
}
"""

# B: marginalia from 1500 px: the measure, then a margin of its own beside it.
CSS_B = """
@media (min-width:1500px){
  .row{display:grid;grid-template-columns:600px minmax(0,1fr);column-gap:48px;align-items:start}
  .row>.mainb{grid-column:1;grid-row:1} .row>.aside{grid-column:2;grid-row:1;max-width:none}
  .row.keep{display:block}
  .aside.th{display:flex;gap:16px;flex-wrap:wrap} .thumb{width:120px} .thumb .lab{line-height:16px;margin-top:4px}
  .aside.fm{display:block} .row:has(.aside.fm) .fw{display:none}
  .aside.co .callout{gap:16px}
  .wide.formula{max-width:600px}
}
"""

for name, extra in (("A", ""), ("B", CSS_B)):
    body = "".join(f'<div class="stretch" id="stretch-{k}">{v}</div>' for k, v in STRETCHES)
    page = (
        f'<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">'
        f"<title>Spacing {name}</title><style>{fonts}\n{CSS}\n{extra}</style></head>"
        f'<body><div class="page"><nav class="rail"><div class="lab">Contents</div><ol>{RAIL}</ol></nav><main class="main">{body}</main></div></body></html>'
    )
    open(f"{out}/{name}.html", "w").write(page)
print("written")
