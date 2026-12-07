#!/usr/bin/env python3
"""Builds docs/neue-ui/material/round-<n>.html: the round's template with its fonts and card pictures inlined.

    python3 tools/neue-ui-material/build.py --cache <dir>                 # round one, downloading the pictures once
    python3 tools/neue-ui-material/build.py --round 2 --data-from docs/neue-ui/material/round-1.html
                                                                          # round two, the pictures lifted from round one

Card pictures are YGOPRODeck's renders of the lab deck (lab.ydkx) and a few staples, downloaded into the cache once and
shrunk to what the mockup draws (136 px wide, the deck's card at 2x). Each card's mean colour in OKLab is computed here,
so the page needs no canvas readback of an image to let cards cast colour into the ground.
"""
import argparse, base64, io, json, math, os, re, sys, urllib.request
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
FONTS = os.path.join(ROOT, "app/neue/src/commonMain/composeResources/font")
HERE = os.path.dirname(os.path.abspath(__file__))

POOL = [14558127, 23434538, 97268402, 94145021, 10045474, 24224830, 65681983, 38814750, 89631139,
        81497285, 2347656, 73602965, 1225009, 37629703, 74018812, 5380979, 92714517, 80101899,
        6351147, 30748475, 25096909, 82956214, 40366667, 49238328]
INSPECT = 81497285


def deck():
    text = open(os.path.join(ROOT, "lab.ydkx")).read().split("#ydkx-extended")[0]
    main = re.search(r"#main(.*?)!side", text, re.S).group(1).split()
    side = re.search(r"!side(.*?)#extra", text, re.S).group(1).split()
    extra = re.search(r"#extra(.*)", text, re.S).group(1).split()
    return [int(x) for x in main], [int(x) for x in extra], [int(x) for x in side]


def fetch(url, path):
    if not os.path.exists(path):
        req = urllib.request.Request(url, headers={"User-Agent": "neue-ui-material-build"})
        with urllib.request.urlopen(req) as r, open(path, "wb") as f:
            f.write(r.read())
    return path


def lin(c):
    c /= 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def oklab(r, g, b):
    r, g, b = lin(r), lin(g), lin(b)
    l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b
    m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b
    s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b
    l, m, s = l ** (1 / 3), m ** (1 / 3), s ** (1 / 3)
    return (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)


def b64(path):
    return base64.b64encode(open(path, "rb").read()).decode()


def jpeg(img, q):
    buf = io.BytesIO()
    img.save(buf, "JPEG", quality=q, optimize=True, progressive=True)
    return base64.b64encode(buf.getvalue()).decode()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache")
    ap.add_argument("--round", type=int, default=1)
    ap.add_argument("--data-from", help="a page this script built, whose cards and fonts are reused instead of downloading")
    a = ap.parse_args()
    out = os.path.join(ROOT, f"docs/neue-ui/material/round-{a.round}.html")
    template = os.path.join(HERE, f"round-{a.round}.template.html")
    if a.data_from:
        page = open(a.data_from).read()
        i = page.index("const D = ") + len("const D = ")
        data = json.loads(page[i:page.index(";\nconst Q =", i)])
        return write(template, out, data)
    if not a.cache:
        ap.error("--cache or --data-from is needed")
    os.makedirs(a.cache, exist_ok=True)
    m, e, s = deck()
    ids = sorted(set(m + e + s + POOL))
    info = {}
    info_path = os.path.join(a.cache, "info.json")
    fetch("https://db.ygoprodeck.com/api/v7/cardinfo.php?id=" + ",".join(map(str, ids)), info_path)
    for c in json.load(open(info_path))["data"]:
        info[c["id"]] = c
    cards, chromas = {}, []
    for i in ids:
        p = fetch(f"https://images.ygoprodeck.com/images/cards_small/{i}.jpg", os.path.join(a.cache, f"{i}.jpg"))
        im = Image.open(p).convert("RGB")
        w = 168
        small = im.resize((w, round(w * 1185 / 813)), Image.LANCZOS)
        # the art window of a standard frame (ArtFrame.kt: 86,205 to 728,846 of 813x1185)
        W, H = im.size
        art = im.crop((round(86 / 813 * W), round(205 / 1185 * H), round(728 / 813 * W), round(846 / 1185 * H)))
        px = list(art.resize((24, 24), Image.BOX).get_flattened_data()) if hasattr(Image.Image, 'get_flattened_data') else list(art.resize((24, 24), Image.BOX).getdata())
        labs = [oklab(*p) for p in px]
        L = sum(x[0] for x in labs) / len(labs)
        A = sum(x[1] for x in labs) / len(labs)
        B = sum(x[2] for x in labs) / len(labs)
        chromas += [math.hypot(x[1], x[2]) for x in labs]
        c = info.get(i, {})
        sq = art.resize((96, 96), Image.LANCZOS)
        cards[i] = {"img": jpeg(small, 74), "sq": jpeg(sq, 76), "lab": [round(L, 4), round(A, 4), round(B, 4)],
                    "name": c.get("name", str(i)), "type": c.get("type", "")}
    chromas.sort()
    crop = fetch(f"https://images.ygoprodeck.com/images/cards_cropped/{INSPECT}.jpg",
                 os.path.join(a.cache, f"crop-{INSPECT}.jpg"))
    lady = info[INSPECT]
    data = {
        "main": m, "extra": e, "side": s, "pool": POOL, "cards": {str(k): v for k, v in cards.items()},
        "inspect": {"id": INSPECT, "name": lady["name"], "line": f"{lady['type']} · {lady.get('race','')} · Level {lady.get('level','')}",
                    "desc": lady["desc"], "atk": lady.get("atk"), "race": lady.get("race"), "def": lady.get("def"), "attr": lady.get("attribute", ""),
                    "card": jpeg(Image.open(fetch(f"https://images.ygoprodeck.com/images/cards/{INSPECT}.jpg", os.path.join(a.cache, f"big-{INSPECT}.jpg"))).convert("RGB").resize((484, 705), Image.LANCZOS), 80),
                    "art": jpeg(Image.open(crop).convert("RGB").resize((576, 576), Image.LANCZOS), 78)},
        "artChroma": {"median": round(chromas[len(chromas) // 2], 4), "p90": round(chromas[int(len(chromas) * 0.9)], 4)},
    }
    write(template, out, data)


def write(template, out, data):
    html = open(template).read()
    html = html.replace("__FONT_R__", b64(os.path.join(FONTS, "guide_instrumentsans_regular.ttf")))
    html = html.replace("__FONT_M__", b64(os.path.join(FONTS, "guide_instrumentsans_medium.ttf")))
    html = html.replace("/*__DATA__*/null", json.dumps(data, separators=(",", ":")))
    os.makedirs(os.path.dirname(out), exist_ok=True)
    open(out, "w").write(html)
    print(out, len(html) // 1024, "KB")


if __name__ == "__main__":
    main()
