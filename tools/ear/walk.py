"""The walk of somebody who sees nothing, in the window of tools/ear/ear-linux.sh: what is pressed, and what the reader says of it.

    tools/ear/ear-linux.sh <neue-preview> <data folder> <out> tools/ear/walk.py <seeded|event|new|look> <heard.txt>

On Windows tools/ear/ear-windows.ps1 plays it, and it is NVDA that is heard.

`seeded` is a made-up home with a deck in it, `event` the same before a tournament, `new` an empty folder: the first start of somebody new. Nothing is judged here: a
person reads the file.
"""
import os
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
if os.name == "nt":
    from nvda import Ear  # noqa: E402
elif sys.platform == "darwin":
    from voiceover import Ear  # noqa: E402
else:
    from hear import Ear  # noqa: E402

SEEDED = [
    ("A deck changed", ["Tab", "Tab", "Tab", "slash", "=made-up r", "Down", "Return", "Escape", "Right", "Right", "Delete",
                        "ctrl+z", "ctrl+s"]),
    ("A menu", ["to:format", "Return", "Down", "Down", "Up", "Escape"]),
    ("The pages", ["ctrl+2", "Tab", "Tab", "Tab", "Tab", "Tab", "Tab", "ctrl+4", "Tab", "Tab", "Tab", "Tab", "Tab", "Tab"]),
    ("Siding", ["ctrl+3", "to:New opponent", "Return", "=Marsh", "Tab", "Tab", "Tab", "Return", "Tab", "Tab", "Tab",
                "to:Made-up", "Return", "Tab", "Return", "ctrl+z"]),
    ("A game logged", ["ctrl+5", "to:New event", "Return", "Tab", "to:Practice", "Return", "Tab", "Tab", "Tab", "Tab", "Tab",
                       "Tab", "to:Marsh", "Return", "to:Going second", "Return", "to:Won", "Return", "Tab"]),
    ("A turn played", ["ctrl+7", "to:Test hand", "Return", "d", "n", "ctrl+z", "Down", "Right", "Return", "Down", "Return",
                       "slash", "=life", "Return", "Escape", "Escape", "shift+n"]),
    ("Ai asked", ["ctrl+1", "ctrl+i", "=What do I cut?", "Return", ".4", "Tab", "Tab", "Tab", "ctrl+i"]),
    ("A card read", ["Right", "Return", ".1", "Tab", "Tab", "Tab", "Escape", "space", "Escape"]),
    ("The settings", ["ctrl+comma", "Tab", "Tab", "Tab", "Tab", "Tab", "Tab", "Down", "Tab", "Escape"]),
    ("The palette and the help", ["ctrl+k", "=side", "Down", "Down", "Escape", "F1", "Tab", "Escape"]),
    ("The guide", ["ctrl+1", "to:Guide", "Return", ".2", "Tab", "Tab", "Tab", "Tab", "Tab", "Tab", "Escape"]),
]
EVENT = [
    ("The day", ["ctrl+5", "to:New event", "Return", "to:The day", "Return", "to:On.", "space", "Tab", "Tab", "to:Their deck", "=Marsh",
                 "Tab", "Tab", "Tab", "shift+Tab", "Return", "Tab"]),
    ("The plan", ["to:Plan", "Return", "to:Event", "Tab", "Tab", "Down", "Tab", "to:Choose", "to:The rest", "Tab", "Tab"]),
    ("A web", ["ctrl+4", "to:New web", "Return", "Tab", "to:Add from library", "Return", "Tab", "Return", "Escape", "to:The event",
               "Return", "Tab", "Tab", "to:Matchups", "Return", "Tab", "Tab"]),
    ("The settings, a row at a time", ["ctrl+comma", "to:Light", "Tab", "Tab", "Tab", "Tab", "Tab", "Tab", "Return", "to:Data", "Return",
                                       "Tab", "Tab", "Tab", "Tab", "Tab", "Tab", "to:Find", "=foil", "Down", "Tab", "Return", "Tab"]),
]
# What NVDA itself makes of the first start as it opens, before any key (B1507): its own word for a developer, written in its log.
LOOK = [("What stands there", [".5", "Insert+F1", ".5"])]
NEW = [
    ("The first start", [".2", "Tab", "Tab", "to:Next", "Return", "Tab", "to:Next", "Return", "Tab", "to:Next", "Return",
                         "Tab", "to:Later", "Return", ".2", "Tab", "Tab", "Tab"]),
    ("An empty builder", ["Right", "slash", "=dragon", "Return", "Escape"]),
]


def to(ear, name, most=60):
    """Tab until what is said begins with `name`, and only that said."""
    for _ in range(most):
        said = ear.does("Tab")
        if any(k == "says" and w.startswith(name) for k, w in said):
            return said
    return [("says", f"(never come to by Tab in {most})")]


def main():
    which, kept = sys.argv[1], pathlib.Path(sys.argv[2])
    ear = Ear(kept.parent if os.name == "nt" or sys.platform == "darwin" else pathlib.Path(os.environ["EAR_SAYS"]).parent)
    model = None
    if which in ("seeded", "event"):
        model = subprocess.Popen([sys.executable, str(pathlib.Path(__file__).parent / "answers.py"), "18765"])
    # No key before the window is there: a window manager gives none to one that opens while something is typed.
    opens = []
    for _ in range(20):
        opens += [w for k, w in ear.new(3.0, 30.0) if k == "says"]
        if any(word in w for w in opens for word in ("Builder", "frame", "dialog")):
            break
    lines = ["(as it opens) " + " | ".join(opens)]
    try:
        for title, steps in {"seeded": SEEDED, "event": EVENT, "new": NEW, "look": LOOK}[which]:
            lines += ["", f"## {title}"]
            # Out of whatever the last one left open; the first is what the app itself opened.
            for _ in range(2 if len(lines) > 3 else 0):
                ear.does("Escape")
            for step in steps:
                said = to(ear, step[3:]) if step.startswith("to:") else ear.does(step)
                # The panel may stand open from before.
                if step == "ctrl+i" and any("closed" in w for _, w in said):
                    said += ear.does(step)
                words = " | ".join(w for k, w in said if k == "says")
                lines.append(f"{step:14} {words or '(nothing)'}")
                kept.write_text("\n".join(lines) + "\n", encoding="utf-8")
    finally:
        if model:
            model.kill()


if __name__ == "__main__":
    main()
