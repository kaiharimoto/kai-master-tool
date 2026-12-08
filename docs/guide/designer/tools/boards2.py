"""Round two's boards: each take's desktop and phone compositions, light and dark, and the take on an Extra Deck that pays no Level 6."""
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


NOTE = ("Numbers from Lookups.Cannons.solve on the public sample (BookDesignerSamplesTest). Colour by card type: Fusion purple, "
        "Xyz black at 85 % (dark: white at 38 %), their monster an Effect Monster's brown; every role named in type.")
for key, title in [("rods", "Cannons by the Level you hit, take 1: rods"), ("sums", "Cannons by the Level you hit, take 2: sums"),
                   ("towers", "Cannons by the Level you hit, take 3: towers")]:
    board(f"cannons2-{key}", title, [
        [("Desktop composition, at 1366 · light", f"r2-{key}-desk-light.png"), ("dark", f"r2-{key}-desk-dark.png")],
        [("Phone composition, at 400 · light", f"r2-{key}-phone-light.png"), ("dark", f"r2-{key}-phone-dark.png")],
        [("The same Extra Deck less its Level 3 Fusion (Three-Star Chimera): desktop", f"r2-{key}-desk-without.png"),
         ("phone", f"r2-{key}-phone-without.png")],
    ], NOTE)
