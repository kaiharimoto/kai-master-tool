"""Writes tools/fonts/card_name_chars.txt: every character the card pool's names use (NEUE-UI §3.4).

    python3 tools/fonts/card_name_chars.py    # reads YGOPRODeck's public card list

FontCoverageTest holds the Instrument Sans cuts to the list. A new character there that the family lacks is borrowed from
Inter in tools/fonts/instrument_sans.py (BORROWED), never left to a fallback the browser does not have.
"""
import datetime, json, urllib.request
from pathlib import Path

OUT = Path(__file__).resolve().parent / "card_name_chars.txt"
data = json.load(urllib.request.urlopen("https://db.ygoprodeck.com/api/v7/cardinfo.php", timeout=120))["data"]
chars = sorted({ch for card in data for ch in card["name"] if not ch.isspace()})
OUT.write_text(
    f"# Every character the card pool's names use (YGOPRODeck cardinfo.php, {len(data):,} cards, {datetime.date.today()}), one line.\n"
    "# FontCoverageTest holds the Instrument Sans cuts to it (NEUE-UI §3.4); tools/fonts/card_name_chars.py writes it again.\n"
    + "".join(chars) + "\n",
    encoding="utf-8",
)
print("wrote", OUT, len(chars), "characters")
