"""The spacing boards: today, A and B side by side, one board a stretch and width.

    python3 -I boards.py <shots_dir> <font_dir> <out_dir>

Each panel is the stretch as a reader sees it at that window's width, scaled to fit; above it its name, and under the name
its height and the characters a line of its words reads (from measures.json). Greyscale, so the boards stay small.
"""
import json
import sys
from PIL import Image, ImageDraw, ImageFont

shots, fonts, out = sys.argv[1], sys.argv[2], sys.argv[3]
m = json.load(open(f"{shots}/measures.json"))
regular = lambda s: ImageFont.truetype(f"{fonts}/BookSans-400.ttf", s)
medium = lambda s: ImageFont.truetype(f"{fonts}/BookSans-500.ttf", s)

NAMES = {"current": "Today", "A": "A · density by block type", "B": "B · A with marginalia"}
STRETCH = {"prose": "Prose with callouts (Where it breaks)", "cards": "Card by card (How it works: Starters, Engine)",
           "maths": "Maths with formulas and a table (Cannons: Two sums, The table)"}
SCALE = {1920: 0.5, 1366: 0.62, 400: 1.0}
GAP, HEAD, MARGIN = 48, 112, 48

for key in STRETCH:
    for w in (1920, 1366, 400):
        panels = []
        for v in ("current", "A", "B"):
            im = Image.open(f"{shots}/{v}-{w}-{key}.png").convert("L")
            s = SCALE[w]
            panels.append((v, im.resize((round(im.width * s), round(im.height * s)), Image.LANCZOS)))
        width = MARGIN * 2 + sum(p.width for _, p in panels) + GAP * (len(panels) - 1)
        height = MARGIN + 64 + HEAD + max(p.height for _, p in panels) + MARGIN
        board = Image.new("L", (width, height), 255)
        d = ImageDraw.Draw(board)
        d.text((MARGIN, MARGIN), f"{STRETCH[key]}, {w} px wide", font=regular(28), fill=0)
        x = MARGIN
        for v, p in panels:
            st = m[f"{v}-{w}"]["stretches"][key]
            base = m[f"current-{w}"]["stretches"][key]["height"]
            pct = "" if v == "current" else f" ({round(100 * st['height'] / base)} % of today)"
            y = MARGIN + 64
            d.text((x, y), NAMES[v], font=medium(18), fill=0)
            d.text((x, y + 32), f"{st['height']:,} px tall{pct}", font=regular(16), fill=0)
            d.text((x, y + 56), f"{st['chars']} characters a line" if st["chars"] else "", font=regular(16), fill=0)
            board.paste(p, (x, y + HEAD - 8))
            # A hairline round each panel shows where the window's edges are; it is the board's, not the page's.
            d.rectangle([x - 1, y + HEAD - 9, x + p.width, y + HEAD - 8 + p.height], outline=200)
            x += p.width + GAP
        board.save(f"{out}/{key}-{w}.png", optimize=True)
        print(key, w, board.size)
