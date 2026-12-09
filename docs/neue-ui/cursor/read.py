import sys, time
from Xlib import display
from Xlib.ext import xfixes
d = display.Display()
d.xfixes_query_version()
img = d.xfixes_get_cursor_image(d.screen().root)
w, h = img.width, img.height
px = img.cursor_image
alphas = sorted({(p >> 24) & 0xff for p in px})
cols = sorted({p & 0xffffff for p in px if (p >> 24) & 0xff})
print(f"cursor {w}x{h} hot {img.xhot},{img.yhot} alphas {alphas} colours {[hex(c) for c in cols][:6]}")
for y in range(min(h, 20)):
    row = ''
    for x in range(min(w, 14)):
        p = px[y * w + x]; a = (p >> 24) & 0xff; c = p & 0xffffff
        row += ' ' if a == 0 else ('#' if c < 0x404040 else ('o' if a < 255 else '.'))
    print(row)
