"""The designer's boards: each visual's desktop and phone compositions, light and dark; the section today against designed."""
import sys
from PIL import Image, ImageDraw, ImageFont

shots, fonts, out = sys.argv[1], sys.argv[2], sys.argv[3]
reg = lambda s: ImageFont.truetype(f"{fonts}/BookSans-400.ttf", s)
med = lambda s: ImageFont.truetype(f"{fonts}/BookSans-500.ttf", s)
M, GAP = 48, 40


def board(name, title, panels, note):
    """[panels]: rows of (caption, image path)."""
    rows = [[(c, Image.open(f"{shots}/{p}").convert("RGB")) for c, p in row] for row in panels]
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
            x += im.width + GAP
        y += max(im.height for _, im in row) + 40 + GAP
    b.save(f"{out}/{name}.png", optimize=True)
    print(name, b.size)


for key, title in [("sums", "Cannons, visual 1: two sums, as lengths"), ("field", "Cannons, visual 2: which totals can pay"),
                   ("moves", "Cannons, visual 3: the two payments, in three moves")]:
    board(f"cannons-{key}", title, [
        [("Desktop composition, at 1366 · light", f"{key}-desk-light.png"), ("dark", f"{key}-desk-dark.png")],
        [("Phone composition, at 400 · light", f"{key}-phone-light.png"), ("dark", f"{key}-phone-dark.png")],
    ], "Every number from the app's code (Lookups, GuideFacts) on the public sample. Filled shapes and type only; each colour named in type beside it.")

board("section-1366", "A hand is drawn without replacement, at 1366: today and designed",
      [[("Today (the standard layout, board B)", "today-1366.png"), ("Designed", "section-desk.png")]],
      "Same words, numbers and blocks. Formulas side by side, the worked example as a ladder, the chart as six hundreds of hands.")
board("section-400", "A hand is drawn without replacement, at 400: today and designed",
      [[("Today", "today-400.png"), ("Designed (the phone's own composition)", "section-phone.png")]],
      "On a phone: formulas stacked as today, the ladder's words under its working, the six hundreds in one row.")
