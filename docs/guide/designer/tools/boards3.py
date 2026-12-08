"""Round three's boards: rods, every split, desktop and phone, light and dark; and on an Extra Deck less its Level 3 Fusion."""
import sys
from PIL import Image, ImageDraw, ImageFont

shots, fonts, out = sys.argv[1], sys.argv[2], sys.argv[3]
reg = lambda s: ImageFont.truetype(f"{fonts}/BookSans-400.ttf", s)
med = lambda s: ImageFont.truetype(f"{fonts}/BookSans-500.ttf", s)
M, GAP = 48, 40


def board(name, title, rows, note):
    rows = [[(c, Image.open(f"{shots}/{p}").convert("RGB")) for c, p in row] for row in rows]
    width = M * 2 + max(sum(im.width for _, im in row) + GAP * (len(row) - 1) for row in rows)
    height = M + 56 + 24 + sum(max(im.height for _, im in row) + 40 + GAP for row in rows) + M
    b = Image.new("RGB", (width, height), "white")
    d = ImageDraw.Draw(b)
    d.text((M, M), title, font=reg(30), fill="black")
    d.text((M, M + 44), note, font=med(14), fill="black")
    y = M + 56 + 32
    for row in rows:
        x = M
        for cap, im in row:
            d.text((x, y), cap, font=med(16), fill="black")
            b.paste(im, (x, y + 28))
            if im.getpixel((2, 2)) == (255, 255, 255):
                d.rectangle([x - 1, y + 27, x + im.width, y + 28 + im.height], outline=(200, 200, 200))
            x += im.width + GAP
        y += max(im.height for _, im in row) + 40 + GAP
    b.save(f"{out}/{name}.png", optimize=True)
    print(name, b.size)


NOTE = ("The sample range, as Ranks and Levels only (Xyz pairs at 2, 3, 4, 5, 7; Fusions at Levels 1 to 5), every split from "
        "Lookups.Cannons.splits (BookDesignerSamplesTest): full colour where it pays, fainter with what it needs where not.")
board("cannons3-rods", "Cannons by the Level or Rank you hit, round three: desktop", [
    [("Desktop composition, at 1366 · light", "r3-desk-light.png"), ("dark", "r3-desk-dark.png")],
], NOTE)
board("cannons3-rods-phone", "Cannons by the Level or Rank you hit, round three: the phone, a screen at a time", [
    [("Phone at 400 · light: the table", "r3-phone-0-light.png")] + [(f"Level or Rank {t}", f"r3-phone-{i + 1}-light.png") for i, t in enumerate((4, 6, 7, 8, 9, 10))],
    [("dark: the table", "r3-phone-0-dark.png")] + [(f"Level or Rank {t}", f"r3-phone-{i + 1}-dark.png") for i, t in enumerate((4, 6, 7, 8, 9, 10))],
], "The table of totals by Level or Rank is the first screen; then one Level or Rank a screen (10, the longest, is 960 px tall).")
board("cannons3-rods-one", "Cannons by the Level or Rank you hit, round three: desktop, the table and the one in view", [
    [("Desktop at 1366 · light, Level or Rank 7 in view (the default)", "r3-desk1-7-light.png"), ("dark", "r3-desk1-7-dark.png")],
    [("A press on the table's 8 · light", "r3-desk1-8-light.png"), ("dark", "r3-desk1-8-dark.png")],
], "The table of every target with each total's R·F under its mark, then one panel across the width for the one in view, at one "
   "square size for every target, its faint rows tighter. 1,136 px tall against the six panels' 2,000.")
