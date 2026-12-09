"""The guide's typeface, made reproducibly (kai, 2026-12-03: "Instrument Sans family").

Downloads Instrument Sans's variable font from Google Fonts' repository, checks it is the file these cuts were made
from, and writes the two static cuts the guide ships: Regular (400) and Medium (500), at the normal width (100), with
tabular figures baked into the digits' character map, so every painter (our own PDF writer, the HTML, Compose) lines
numbers up without asking for a font feature. The family has no Light; the guide reads in Regular.

The family lacks a few characters the app must draw as text (NEUE-UI §3.4): four that card names use (★ ☆ Ω α, of
14,711 names on 2026-12-07) and four of figures (≈ ± ≥ ≤). Compose has no fallback from one bundled family to another,
so the Lounge's browser page would draw an empty box; these are borrowed from Inter (the app's own cuts, OFL 1.1),
weight for weight, scaled to the family's em, so the family is one font. `tools/fonts/card_name_chars.txt` is the list
a test holds the cuts to (`FontCoverageTest`).

    python3 tools/fonts/instrument_sans.py            # writes the two files into Neue's resources
    python3 tools/fonts/instrument_sans.py --check    # fails if the committed files differ from a fresh build

Needs fontTools (pip install fonttools). Licence: SIL OFL 1.1, no Reserved Font Name (docs/fonts/OFL-instrumentsans.txt).
"""
import hashlib, io, sys, urllib.request
from pathlib import Path
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

SOURCE = "https://raw.githubusercontent.com/google/fonts/main/ofl/instrumentsans/InstrumentSans%5Bwdth%2Cwght%5D.ttf"
SOURCE_SHA256 = "b24f1812584816958afcf22e22d08e44318c5e51651e25d2438efdde389b33b1"
OUT = Path(__file__).resolve().parents[2] / "app/table/src/commonMain/composeResources/font"
CUTS = {"guide_instrumentsans_regular.ttf": 400, "guide_instrumentsans_medium.ttf": 500}
# Inter's cut of the same weight, from the app's own resources, for the characters the family lacks.
INTER = {400: "inter_regular.ttf", 500: "inter_medium.ttf"}
BORROWED = "★☆Ωα≈±≥≤"


def source() -> bytes:
    data = urllib.request.urlopen(SOURCE, timeout=60).read()
    got = hashlib.sha256(data).hexdigest()
    if got != SOURCE_SHA256:
        sys.exit(f"the source changed upstream ({got}); check it, then update SOURCE_SHA256 on purpose")
    return data


def tabular(font: TTFont) -> None:
    """Point 0–9 at the tnum glyphs, so the default figures are tabular."""
    gsub = font["GSUB"].table
    lookups = {i for fr in gsub.FeatureList.FeatureRecord if fr.FeatureTag == "tnum" for i in fr.Feature.LookupListIndex}
    swap = {}
    for i in lookups:
        for sub in gsub.LookupList.Lookup[i].SubTable:
            swap.update(getattr(sub, "mapping", {}))
    for table in font["cmap"].tables:
        if table.isUnicode():
            for cp in range(ord("0"), ord("9") + 1):
                if table.cmap.get(cp) in swap:
                    table.cmap[cp] = swap[table.cmap[cp]]


def borrow(font: TTFont, donor: TTFont, chars: str) -> None:
    """Copy [chars]' outlines from [donor] into [font], decomposed and scaled to its em, under names of their own."""
    k = font["head"].unitsPerEm / donor["head"].unitsPerEm
    donor_cmap = donor.getBestCmap()
    donor_glyphs = donor.getGlyphSet()
    glyf, hmtx = font["glyf"], font["hmtx"]
    for ch in chars:
        cp = ord(ch)
        if cp in font.getBestCmap():
            continue
        source = donor_cmap[cp]
        name = f"uni{cp:04X}.inter"
        pen = TTGlyphPen(None)
        donor_glyphs[source].draw(TransformPen(pen, (k, 0, 0, k, 0, 0)))
        glyph = pen.glyph()
        glyph.recalcBounds(glyf)
        glyf[name] = glyph  # added to the glyph order too: the table shares the font's list
        advance = round(donor["hmtx"][source][0] * k)
        hmtx[name] = (advance, getattr(glyph, "xMin", 0))
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap[cp] = name


def build(data: bytes, weight: int) -> bytes:
    font = instancer.instantiateVariableFont(TTFont(io.BytesIO(data)), {"wght": weight, "wdth": 100}, updateFontNames=True)
    tabular(font)
    borrow(font, TTFont(OUT / INTER[weight]), BORROWED)
    font["head"].modified = font["head"].created  # no build time in the file: the same input makes the same bytes
    font.recalcTimestamp = False
    out = io.BytesIO()
    font.save(out)
    return out.getvalue()


if __name__ == "__main__":
    data = source()
    stale = []
    for name, weight in CUTS.items():
        made, path = build(data, weight), OUT / name
        if "--check" in sys.argv:
            if not path.exists() or path.read_bytes() != made:
                stale.append(name)
        else:
            path.write_bytes(made)
            print("wrote", path.relative_to(Path(__file__).resolve().parents[2]), len(made), "bytes")
    if stale:
        sys.exit("differs from a fresh build: " + ", ".join(stale))
