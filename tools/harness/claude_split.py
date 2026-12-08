#!/usr/bin/env python3
"""Prove that a file was split by moves only.

The problem (docs/harness/PLAN.md, item 6): CLAUDE.md is 1,600 lines, part rulebook and part history, and every
session reads all of it. Its history moves to docs/HISTORY.md by moving whole lines, never by rewording them, so
this checks that every line of the old file is still somewhere in the new set and nothing was copied or reworded:

    python3 tools/harness/claude_split.py OLD NEW [NEW ...]

  - every non-blank line of OLD is in one of the NEW files, once (a line in two of them is a copy, not a move);
  - inside each NEW file the lines that came from OLD keep OLD's order;
  - every line a NEW file adds (a heading, a pointer) is listed, so a reviewer reads the only words that are new.

Exit 1 when a line is missing, copied or out of order. Blank lines are not counted either way.
"""
import difflib
import sys


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read().split("\n")


def split_check(old, news):
    """old: the old file's lines. news: [(name, lines)] in the order given. Returns a report dict."""
    claimed = {}                      # old index -> name of the file that took it
    added = []                        # (name, new line number, text)
    for name, new in news:
        free = [i for i in range(len(old)) if i not in claimed]
        seq = [old[i] for i in free]
        matcher = difflib.SequenceMatcher(None, seq, new, autojunk=False)
        matched_new = set()
        for a, b, size in matcher.get_matching_blocks():
            for k in range(size):
                claimed[free[a + k]] = name
                matched_new.add(b + k)
        for j, text in enumerate(new):
            if j not in matched_new and text.strip():
                added.append((name, j + 1, text))
    missing = [(i + 1, old[i]) for i in range(len(old)) if old[i].strip() and i not in claimed]
    added_texts = {t for _, _, t in added}
    # A missing line that a new file holds anyway was moved out of order, or copied where it was also kept.
    misplaced = [(n, t) for n, t in missing if t in added_texts]
    lost = [(n, t) for n, t in missing if t not in added_texts]
    misplaced_texts = {t for _, t in misplaced}
    added = [a for a in added if a[2] not in misplaced_texts]
    taken = {}
    for i, name in claimed.items():
        if old[i].strip():
            taken[name] = taken.get(name, 0) + 1
    # A line of OLD that the new set holds more often than OLD did was copied, wherever the copy sits.
    in_old, in_new, where = {}, {}, {}
    for text in old:
        if text.strip():
            in_old[text] = in_old.get(text, 0) + 1
    for name, new in news:
        for text in new:
            if text.strip():
                in_new[text] = in_new.get(text, 0) + 1
                where.setdefault(text, name)
    copied = {t for t, count in in_new.items() if t in in_old and count > in_old[t]}
    copies = [(where[t], t) for t in sorted(copied)]
    added = [a for a in added if a[2] not in copied]
    return {"taken": taken, "added": added, "lost": lost, "misplaced": misplaced, "copies": copies,
            "old": sum(1 for l in old if l.strip())}


def main(argv):
    if len(argv) < 3:
        print(__doc__.strip())
        return 2
    old = read(argv[1])
    news = [(path, read(path)) for path in argv[2:]]
    r = split_check(old, news)
    print(f"{argv[1]}: {r['old']} non-blank lines")
    for name, _ in news:
        print(f"  {name}: takes {r['taken'].get(name, 0)}")
    print(f"  added: {len(r['added'])} lines")
    for name, n, text in r["added"]:
        print(f"    + {name}:{n}: {text.strip()[:150]}")
    bad = False
    for n, text in r["lost"]:
        bad = True
        print(f"  LOST {argv[1]}:{n}: {text.strip()[:150]}")
    for n, text in r["misplaced"]:
        bad = True
        print(f"  OUT OF ORDER OR COPIED {argv[1]}:{n}: {text.strip()[:150]}")
    for name, text in r["copies"]:
        bad = True
        print(f"  COPIED into {name}: {text.strip()[:150]}")
    print("moves only" if not bad else "not a move: see above")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
