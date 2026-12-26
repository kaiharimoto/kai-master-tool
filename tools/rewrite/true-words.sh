#!/usr/bin/env bash
# Kotlin's names of places in Settings leave the pages' tests, once, after `switched.sh` (B950). Until the switch a window is held to
# Kotlin's picture of it, so it is drawn there with Kotlin's words for a place, which a person never reads (`neue_pages::places`).
# From here on the pictures are ours: the words are the true ones, each picture that said the others is drawn again by the app, and
# the same tests are asked once more with nothing written.
#
#   tools/rewrite/true-words.sh --do-it         some half an hour: it builds the pages' tests. It commits nothing
#   tools/rewrite/true-words.sh --words-only    the words alone, and no picture: for try-the-switch.sh
#
# The tests below have to pass before it, or it would write whatever else is wrong.
#
# Look at every picture it wrote beside the old one (`git difftool`, or `git show HEAD:<file>.png > /tmp/old.png`). What may be another is the
# sentence that sends to Settings, and what a longer one moves: a line more, a box taller, what stands under it lower. **Where anything
# else is another, or a sentence is cut, runs out of its box or lies over something, the app is wrong and not the picture.** Then:
#   1. put the old one back, with its words: `git checkout -- <file>.png <file>.semantics.jsonl`;
#   2. mend the page, and look at it (`NEUE_SHOTS_OUT=/tmp/shots cargo test -p neue-pages --test <its test>`);
#   3. have it written again: `NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --test <its test>`, and the same once more without it.
# Never commit one that looks wrong to have the test green: from then on it is what every later version is held to.
#
# Its last line in `fixtures/SWITCHED` says that it went through, and `after-the-switch.sh` stops where that is not there.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
case "${1:-}" in
    --do-it | --words-only) ;;
    *) sed -n '2,22p' "$0"; exit 2 ;;
esac
[ -z "$(git status --porcelain)" ] || { echo "true-words: the tree has changes of its own. Commit them first; if they are a run's that stopped: git reset --hard && git clean -fd fixtures rust" >&2; exit 1; }
[ -e fixtures/SWITCHED ] || { echo "true-words: fixtures/SWITCHED is not there: tools/rewrite/switched.sh comes first" >&2; exit 1; }
! grep -q "true-words" fixtures/SWITCHED || { echo "true-words: fixtures/SWITCHED says that it has been run" >&2; exit 1; }
case "$(git branch --show-current)" in
    main) echo "true-words: not on main: on a branch, to be checked" >&2; exit 1 ;;
esac
# Every test that holds what is kept with Kotlin's words in it.
tests=(--test ai_shots --test duel_shots --test reader_shots --test settings_shots --test chessy_takeover --test present_asked --test present_page_asked)
asked() { (cd rust && cargo test --locked -p neue-pages --no-fail-fast "${tests[@]}"); }
[ "$1" = --words-only ] || asked

python3 - true-words <<'P'
import re, sys
from pathlib import Path

sys.path.insert(0, "tools/rewrite")
from tree import *

pages = f"{crates}/neue-pages"
Path(f"{pages}/src/places.rs").write_text('''//! Where a setting is, said as Settings draws it: *Settings › Assistant › Permissions* (B950).

use neue_core::settings::settings_catalog::SettingsTopic;

/// The place of `topic`, and of its row `row`.
#[must_use]
pub fn to(topic: SettingsTopic, row: Option<&str>) -> String {
    let row = row.map_or_else(String::new, |row| format!(" \\\\u{203a} {row}"));
    format!("Settings \\\\u{203a} {} \\\\u{203a} {}{row}", topic.family().title(), topic.title())
}
'''.replace("\\\\u", "\\u"))
said = 0
for file in git("ls-files", f"{crates}/*.rs").splitlines():
    text = Path(file).read_text()
    if "places::" not in text or file == f"{pages}/src/places.rs":
        continue
    new, n = re.subn(r'(places::to\(\s*SettingsTopic::\w+,\s*(?:None|Some\("[^"]*"\))),\s*"[^"]*",?(\s*\))', r"\1\2", text)
    said += n
    new = re.sub(r"(?:[ \t]*//(?!/)[^\n]*\n)*[ \t]*(?:neue_pages|crate)::places::as_the_studio\((?:true|false)\);\n", "", new)
    if new != text:
        Path(file).write_text(new)
if said < 10:
    stop(f"only {said} sentences give Kotlin's words beside their own")
left = [file for file in git("ls-files", f"{crates}/*.rs").splitlines() if re.search(r"places::as_the_studio", Path(file).read_text())]
if left:
    stop(f"these ask for Kotlin's words still: {left}")
# Nor may a test put Kotlin's words in the place of the app's by itself.
left = [file for file in git("ls-files", f"{pages}/tests/*.rs").splitlines()
        if re.search(r"replace\([^;]*Settings (?:\\u\{203a\}|›) [^;]*Settings (?:\\u\{203a\}|›) ", Path(file).read_text())]
if left:
    stop(f"these say one place in Settings for another: {left}")
# What the page was asked is kept in words, and no picture.
kept = Path("fixtures/pages/present.json")
text = kept.read_text()
if "Settings › Sync" not in text:
    stop(f"{kept} sends nobody to Settings › Sync")
kept.write_text(text.replace("Settings › Sync", "Settings › Data & offline › Device sync"))
P
(cd rust && cargo fmt --all)
[ "$1" = --do-it ] || exit 0

(cd rust && NEUE_ANSWERS_WRITE=1 NEUE_ASKED_WRITE=1 cargo test --locked -p neue-pages --no-fail-fast "${tests[@]}") || true
asked
# What after-the-switch.sh asks for, written once every test above is green and not before.
echo "The app has drawn again what said Kotlin's names of places in Settings (true-words.sh)." >> fixtures/SWITCHED
echo "true-words: these were drawn or written again. Look at each beside the one before it; the head of this script says what to do where one is wrong:"
git status --short fixtures rust/crates/neue-pages/tests
