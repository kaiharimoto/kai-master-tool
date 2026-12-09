#!/usr/bin/env python3
"""Builds docs/neue-ui/layout/round-<n>.html: the round's template with its fonts, card pictures and Material's
reference implementation inlined, so the page needs no network.

    python3 tools/neue-ui-layout/build.py --round 1
    python3 tools/neue-ui-layout/build.py --page spec --out layout-2      (LAYOUT.md's reference page)

The pictures are the lab deck's, lifted from Material's round one (docs/neue-ui/material/round-1.html, built by
tools/neue-ui-material/build.py from YGOPRODeck's renders). Material's ground is tools/neue-ui-material/material.js at
kai's settings, drawn once per window size.
"""
import argparse, base64, json, os

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.dirname(os.path.abspath(__file__))
FONTS = os.path.join(ROOT, "app/neue/src/commonMain/composeResources/font")


def b64(path):
    return base64.b64encode(open(path, "rb").read()).decode()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", type=int, default=1)
    ap.add_argument("--page", help="another page: <page>.template.html, written to docs/neue-ui/layout/<out>.html")
    ap.add_argument("--out", help="the page's file name, without .html")
    a = ap.parse_args()
    page = open(os.path.join(ROOT, "docs/neue-ui/material/round-1.html")).read()
    i = page.index("const D = ") + len("const D = ")
    data = json.loads(page[i:page.index(";\nconst Q =", i)])
    html = open(os.path.join(HERE, f"{a.page}.template.html" if a.page else f"round-{a.round}.template.html")).read()
    html = html.replace("__FONT_R__", b64(os.path.join(FONTS, "guide_instrumentsans_regular.ttf")))
    html = html.replace("__FONT_M__", b64(os.path.join(FONTS, "guide_instrumentsans_medium.ttf")))
    html = html.replace("/*__MATERIAL__*/", open(os.path.join(ROOT, "tools/neue-ui-material/material.js")).read())
    html = html.replace("/*__DATA__*/null", json.dumps(data, separators=(",", ":")))
    out = os.path.join(ROOT, f"docs/neue-ui/layout/{a.out or a.page}.html" if a.page else f"docs/neue-ui/layout/round-{a.round}.html")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    open(out, "w").write(html)
    print(out, len(html) // 1024, "KB")


if __name__ == "__main__":
    main()
