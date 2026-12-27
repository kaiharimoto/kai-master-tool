#!/usr/bin/env python3
"""The library a year of use leaves, all of it made up, for a night of the Rust app on it (night.py --library):

    tools/rewrite/stores.sh --home <folder>             the Kotlin app writes one of everything, at <folder>/home
    tools/soak/library.py <folder>/home <a new folder>  and this makes it a year's: 14,000 cards, 200 decks, 40 guides with books,
                                                        playbooks, proofs, marks and seminars, 300 replays, 500 conversations, a World

It is `year.py`'s folder with what `two_years.py` puts to it, under the names the Rust preview has for the same files. What would begin
work of its own (crews, courses, Heavy Swarm, schedules) is left out: the night has its own.
"""
import pathlib
import shutil
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "rewrite"))

# What works by itself, or is another device's or a door's; what the Kotlin app holds its folder by, and what it said.
LEFT = ("ai/crews", "ai/swarm", "ai/courses", "ai/schedules.json", "ai/remote", "browser", "cli-run", "operator", "secrets", "sync",
        "neue.lock", "logs", "crashes", "last-crash.txt")
KOTLINS, OURS = "kai_master_tool.db", "neue-rs-store.db"


def main(home, out):
    import two_years
    import year

    if out.exists():
        sys.exit(f"{out} is there already")
    with tempfile.TemporaryDirectory() as folder:
        alone = pathlib.Path(folder) / "alone"
        year.main(home, alone)
        two_years.filled(str(home), str(alone), str(out))
    for name in LEFT:
        shutil.rmtree(out / name, ignore_errors=True)
        if (out / name).is_file():
            (out / name).unlink()
    (out / KOTLINS).rename(out / OURS)
    # A folder with files is nobody's but whose mark is in it, and this one is made for the preview (neue-profile's `MARKER`).
    (out / "neue-rs-preview.json").write_text('{"what":"Neue (Rust preview) data folder","format":1}\n')
    size = [file.stat().st_size for file in out.rglob("*") if file.is_file()]
    print(f"{len(size)} files, {sum(size) >> 20} MB")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]))
