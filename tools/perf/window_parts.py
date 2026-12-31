#!/usr/bin/env python3
"""The app in a real window under Xvfb, a hand at random over it: what stands on the screen after a move, painted in part, is what
stands there once the window was made larger and as it was again, which paints it whole (docs/rust/handoff/painted-in-part.md).

    python3 -I tools/perf/window_parts.py <the app> <a scene, or a data folder it may write in> [turns=30] [seed=1] [WxH=1920x1080]
        [left,top,right,bottom of what moves by itself, Ai's face]

Needs Xvfb, xdotool, ImageMagick's `import` and Python's PIL. What moves by itself differs without a fault: it is measured by a third picture, and
those points are not judged."""
import os
import random
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageChops

app, scene = sys.argv[1:3]
turns, seed = int((sys.argv + ["30"])[3] if len(sys.argv) > 3 else 30), int(sys.argv[4]) if len(sys.argv) > 4 else 1
size = sys.argv[5] if len(sys.argv) > 5 else "1920x1080"
wide, tall = map(int, size.split("x"))
aside = tuple(map(int, sys.argv[6].split(","))) if len(sys.argv) > 6 else None
random.seed(seed)
display = f":{90 + os.getpid() % 9}"
out = tempfile.mkdtemp(prefix="parts-")
env = {**os.environ, "DISPLAY": display, "NEUE_RS_DATA_DIR": f"{out}/data"}
env.pop("WAYLAND_DISPLAY", None)
os.makedirs(f"{out}/data")
screen = subprocess.Popen(["Xvfb", display, "-screen", "0", f"{size}x24"], stderr=subprocess.DEVNULL)
time.sleep(1)
words = [app, "--scene", scene] if os.path.exists(f"{scene}/pool.json") else [app]
window = subprocess.Popen(words, env=env, stdout=open(f"{out}/said.txt", "w"), stderr=subprocess.STDOUT)


def hand(*what):
    subprocess.run(["xdotool", *map(str, what)], env=env, check=True)


def sized(of):
    said = subprocess.run(["xdotool", "getwindowgeometry", "--shell", of], env=env, capture_output=True, text=True).stdout
    sides = dict(line.split("=") for line in said.split() if "=" in line)
    return sides["WIDTH"], sides["HEIGHT"]


def picture(name):
    subprocess.run(["import", "-window", "root", f"{out}/{name}.ppm"], env=env, check=True)
    return Image.open(f"{out}/{name}.ppm").convert("RGB")


faults = moved = 0
lived = []
try:
    time.sleep(12)
    x, y = wide // 3, tall // 2
    for turn in range(turns):
        for _ in range(random.randint(1, 12)):
            far = wide if random.random() < 0.1 else 70
            x = min(max(x + random.randint(-far, far), 2), wide - 3)
            y = min(max(y + random.randint(-far, far), 2), tall - 3)
            hand("mousemove", x, y)
            time.sleep(0.02)
        if random.random() < 0.25:
            hand("click", random.choice([4, 5]))
        # A card that leaned lies flat again a second after.
        time.sleep(1.2)
        soon = picture("soon")
        if turn == 0:
            found = subprocess.run(["xdotool", "search", "--name", "."], env=env, capture_output=True, text=True).stdout.split()
            shown = [w for w in found if int(sized(w)[0]) > 400][-1]
            across, down = sized(shown)
        hand("windowsize", shown, int(across) + 1, down)
        time.sleep(0.4)
        hand("windowsize", shown, across, down)
        time.sleep(0.9)
        whole = picture("whole")
        time.sleep(0.4)
        again = picture("again")
        differs = ImageChops.difference(soon, whole).convert("L").point(lambda v: 255 if v else 0)
        lives = ImageChops.difference(whole, again).convert("L").point(lambda v: 255 if v else 0)
        if aside:
            differs.paste(0, aside)
        moved += lives.getbbox() is not None
        lived += [lives.getbbox()] if lives.getbbox() else []
        box = ImageChops.subtract(differs, lives).getbbox()
        if box:
            faults += 1
            soon.save(f"{out}/{turn}-soon.png")
            whole.save(f"{out}/{turn}-whole.png")
            print(f"turn {turn}, the pointer at {x}, {y}: {box}, and what moved by itself {lives.getbbox()}")
        if window.poll() is not None:
            sys.exit(f"the app ended: {open(f'{out}/said.txt').read()[-600:]}")
    whole.save(f"{out}/last.png")
finally:
    window.terminate()
    screen.terminate()
print(f"{turns} turns, {faults} differ, {moved} where something moved by itself; {out}")
if lived:
    # What was not judged is no larger than this, so a wide one says that little was held to anything.
    print("what moved by itself lay within", (min(b[0] for b in lived), min(b[1] for b in lived), max(b[2] for b in lived), max(b[3] for b in lived)))
sys.exit(faults > 0)
