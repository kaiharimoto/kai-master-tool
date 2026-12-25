"""One of the two apps started and used through its window, on a virtual screen, and how long the screen took to answer
(`docs/release/SLOW.md`). Made-up data only: it is never pointed at a real folder.

    hands.py <who> <program> <XDG_DATA_HOME> <folder for pictures> <name>=<key:Control_L+2 | click:x,y | wheel:x,y | wait:seconds>...

It says each step's first change and its last, in seconds. As root on a Linux with version 1 control groups, with Xvfb at 1920 by 1080, a
window manager that opens windows whole, python3-xlib, numpy, Pillow, xdotool and iproute2. `MEM` is the memory in gigabytes. `SLOWDISK`
names a loop device (`7:0`) that is then read and written 80 times a second at most: the folder and the program both have to lie on it."""
import json, os, subprocess, sys, time, signal, shutil
import numpy as np
from Xlib import X, display, XK
from Xlib.ext import xtest

what, cmd, data, out = sys.argv[1:5]           # name, program, XDG_DATA_HOME, folder for pictures
steps = sys.argv[5:]
model = os.path.join(os.path.dirname(os.path.abspath(__file__)), "made-up-model.py")
mem = int(os.environ.get("MEM", "2"))
env = dict(os.environ, XDG_DATA_HOME=data, SKIKO_RENDER_API="SOFTWARE", HOME=os.environ.get("AHOME", data))
d = display.Display(os.environ["DISPLAY"]); root = d.screen().root
W, H = d.screen().width_in_pixels, d.screen().height_in_pixels
def shot():
    raw = root.get_image(0, 0, W, H, X.ZPixmap, 0xffffffff).data
    return np.frombuffer(raw, np.uint8).reshape(H, W, 4)[::2, ::2, :3].astype(np.int16)
def differs(a, b): return float((np.abs(a - b).max(axis=2) > 24).mean())
def picture(name, a):
    from PIL import Image
    Image.fromarray(a[:, :, ::-1].astype(np.uint8)).save(f"{out}/{what}-{name}.png")
g = f"/sys/fs/cgroup/memory/hands-{os.getpid()}"; os.mkdir(g); open(g + "/memory.limit_in_bytes", "w").write(str(mem << 30))
io = f"/sys/fs/cgroup/blkio/hands-{os.getpid()}"; os.mkdir(io)
if slow := os.environ.get("SLOWDISK"):
    for f in ("read_iops_device", "write_iops_device"): open(f"{io}/blkio.throttle.{f}", "w").write(f"{slow} 80\n")
def enter():
    for x in (g, io): open(x + "/cgroup.procs", "w").write(str(os.getpid()))
    os.setsid()
os.sched_setaffinity(0, {1, 2, 3})
blank = shot(); began = time.monotonic()
app = subprocess.Popen(["unshare", "-n", "sh", "-c", "ip link set lo up 2>/dev/null; taskset -c 1-3 python3 \"$1\" >/dev/null 2>&1 & exec taskset -c 0 \"$0\"", cmd, model], env=env, preexec_fn=enter, stdout=open(f"{out}/{what}.said", "w"), stderr=subprocess.STDOUT)
def settles(before, longest, still=0.7, least=0.002, all_=False):
    """How long until the screen is another, and until it stood still at the last of its changes."""
    t0 = time.monotonic(); first = last = None; was = before; now = before
    while time.monotonic() - t0 < longest:
        now = shot(); t = time.monotonic() - t0
        if differs(now, was) > least:
            first = first or t; last = t
        was = now
        if last is not None and t - last > still: break
        time.sleep(0.01)
    return first, last, now
said = {}
def key(name, *mods):
    codes = [d.keysym_to_keycode(XK.string_to_keysym(m)) for m in (*mods, name)]
    for c in codes: xtest.fake_input(d, X.KeyPress, c)
    for c in reversed(codes): xtest.fake_input(d, X.KeyRelease, c)
    d.sync()
def to(x, y): xtest.fake_input(d, X.MotionNotify, x=x, y=y); d.sync()
first, last, now = settles(blank, float(os.environ.get("LONGEST", "150")), still=3, least=0.01)
said["window"] = (first, last); picture("0-window", now)
to(W // 2, H - 60); time.sleep(1.0)
n = 0
for step in steps:
    n += 1; name, _, how = step.partition("=")
    before = shot()
    if how.startswith("key:"):
        *mods, k = how[4:].split("+"); key(k, *mods)
    elif how.startswith("wheel:"):
        x, y = map(int, how[6:].split(",")); to(x, y); time.sleep(0.5); before = shot()
        xtest.fake_input(d, X.ButtonPress, 5); xtest.fake_input(d, X.ButtonRelease, 5); d.sync()
    elif how.startswith("click:"):
        x, y = map(int, how[6:].split(",")); to(x, y); time.sleep(0.5); before = shot()
        xtest.fake_input(d, X.ButtonPress, 1); xtest.fake_input(d, X.ButtonRelease, 1); d.sync()
    elif how.startswith("wait:"): time.sleep(float(how[5:]))
    a, b, now = settles(before, 40, least=float(os.environ.get("LEAST", "0.002"))); said[name] = (a, b); picture(f"{n}-{name}", now)
try: said["peakMb"] = int(open(g + "/memory.max_usage_in_bytes").read()) >> 20; said["rssMb"] = int(open(g + "/memory.stat").read().split("total_rss ")[1].split()[0]) >> 20
except Exception as e: said["peakMb"] = str(e)
pids = open(g + "/cgroup.procs").read().split(); t0 = time.monotonic()
win = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "Neue"], capture_output=True, text=True).stdout.split()
if win:
    # As the window's own X is pressed: asked, and never killed.
    from Xlib.protocol import event
    w = d.create_resource_object("window", int(win[-1])); a = d.intern_atom
    w.send_event(event.ClientMessage(window=w, client_type=a("WM_PROTOCOLS"), data=(32, [a("WM_DELETE_WINDOW"), X.CurrentTime, 0, 0, 0]))); d.sync()
def alive():
    return [p for p in open(g + "/cgroup.procs").read().split() if b"made-up-model.py" not in open(f"/proc/{p}/cmdline", "rb").read()]
while time.monotonic() - t0 < 40 and alive(): time.sleep(0.02)
said["closing"] = round(time.monotonic() - t0, 2)
for p in open(g + "/cgroup.procs").read().split(): os.kill(int(p), signal.SIGKILL)
time.sleep(0.5)
for x in (g, io):
    try: os.rmdir(x)
    except OSError: pass
r = lambda v: [round(x, 2) if x is not None else None for x in v] if isinstance(v, tuple) else v
print(json.dumps({what: {k: r(v) for k, v in said.items()}}))
