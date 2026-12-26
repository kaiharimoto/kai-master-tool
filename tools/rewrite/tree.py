"""What `switched.sh` and `after-the-switch.sh` change the tree with: each change stops at the first thing that is not as it was
when it was written."""
import re, subprocess, sys
from pathlib import Path

def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout

def stop(why):
    sys.exit(f"{sys.argv[1]}: {why}")

def move(old, new):
    if not Path(old).exists():
        stop(f"{old} is not there")
    Path(new).parent.mkdir(parents=True, exist_ok=True)
    git("mv", old, new)

def edit(file, *changes):
    """Each (old, new) of `file`, which has `old` once."""
    text = Path(file).read_text()
    for old, new in changes:
        if text.count(old) != 1:
            stop(f"{file} has {text.count(old)} of: {old[:90]}")
        text = text.replace(old, new)
    Path(file).write_text(text)

def cut(file, start, end=None, new=""):
    """`file` without what stands from `start` up to `end`, which stays, or to its own end."""
    text = Path(file).read_text()
    if text.count(start) != 1:
        stop(f"{file} has {text.count(start)} of: {start[:90]}")
    at = text.index(start)
    to = text.find(end, at + len(start)) if end else len(text)
    if to < 0:
        stop(f"{file}: nothing ends what starts at: {start[:90]}")
    Path(file).write_text(text[:at] + new + text[to:])

def gone(*paths):
    git("rm", "-r", "-q", *paths)

crates = "rust/crates"
flows = ".github/workflows"
RUST = f"{flows}/rust.yml"

def job(name, file=RUST):
    """The job `name` of a workflow, and the comment over it, taken out."""
    text = Path(file).read_text()
    found = re.search(rf"\n(?:  #[^\n]*\n)*  {name}:\n(?:(?:    [^\n]*)?\n)*?(?=(?:  #[^\n]*\n)*  [a-z-]+:\n|\Z)", text)
    if not found:
        stop(f"{file} has no job {name}")
    Path(file).write_text(text[:found.start()] + "\n" + text[found.end():])

def step(name, file=RUST):
    """Every step called `name`, and the comment over it, taken out."""
    text = Path(file).read_text()
    pattern = rf"(?:      #[^\n]*\n)*      - name: {re.escape(name)}\n(?:(?:        [^\n]*)?\n)*?(?=(?:      #[^\n]*\n)*      - |(?:  #[^\n]*\n)*  [a-z-]+:\n|\Z)"
    new, count = re.subn(pattern, "", text)
    if not count:
        stop(f"{file} has no step {name!r}")
    Path(file).write_text(new)
