#!/usr/bin/env python3
"""Make the boards small enough to keep in git: each PNG to 256 colours, dithered (card art survives it at 2x)."""
import glob, os
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
for path in sorted(glob.glob(os.path.join(HERE, '..', '*.png'))):
    im = Image.open(path)
    if im.mode == 'P':
        continue
    before = os.path.getsize(path)
    im.convert('RGB').quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.FLOYDSTEINBERG).save(path, optimize=True)
    print(os.path.basename(path), before // 1024, '->', os.path.getsize(path) // 1024, 'KB')
