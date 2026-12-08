#!/usr/bin/env python3
"""The outside mark (NEUE-UI §17): Ai's still mark, alone, for every place outside the app — the published page's favicon and
icons, the connector's icon. Drawn from the app's own traced geometry (core/ai/avatar/AvatarGeometry.kt) through the
boards' avatar.py, as AiAvatar draws it at rest: never a stand-in. No text, no box, no border, no gradient.

    python3 docs/neue-ui/mark/make_mark.py        # writes every file beside this script

Needs Playwright's Chromium (NODE_PATH=/opt/node-tools/node_modules here) to draw the PNGs, and Pillow to check them. Each
PNG is drawn from an SVG made for its own size, since the app draws the white ring round the head thicker as the face gets
smaller; the SVGs kept here are the masters at their own sizes (16 for the head alone, 512 for the whole face).

  mark.svg           the master: the head as the app draws it under 40 px (body, white ring, eyes) — reads at 16 px
  mark-full.svg      the whole face (veins and cheeks), as the app draws it from 40 px
  mark-light.svg     the master on a square of paper, for a place that needs a tile on light grounds
  mark-dark.svg      the master on a square of ink, for the same on dark grounds
  mark-48/96/192/512.png   the whole face, transparent
  favicon.ico        16 and 32 (the master) and 48 (the whole face), each drawn at its own size
  apple-touch-icon.png     180 × 180, the whole face on an opaque square of paper

    python3 docs/neue-ui/mark/make_mark.py --app  # also the app's own icons (NEUE-UI §16: the installers' icons are Ai's)

  app/neue/icons/neue-ai.ico, .icns, .png        the installers' icons (Windows, macOS, Linux)
  app/neue/src/jvmMain/resources/icons/neue-ai.png   the window's icon (the basic one only while Ai is disabled)
  app/androidApp/src/main/res/drawable-nodpi/ic_launcher_ai.png, _mono.png   the APK's adaptive launcher icon: the face on
                                                     paper's layer, and its silhouette for themed icons (apk())
  app/neue/src/commonMain/composeResources/files/site/   the files the site's publish writes beside the page (SiteHead)
"""
import io, os, struct, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', 'boards', 'src'))
import avatar  # noqa: E402

PAPER, INK = '#FFFFFF', '#000000'


def mark(glyph, ground=None, px=None):
    """A square SVG of the face, centred on the head's own bounds so it fills the square: [glyph] the head alone; [ground]
    paints an opaque square under it; [px] the size it is drawn at, whose white ring the app draws thicker as the face gets
    smaller (AiAvatar) — a margin of a tenth each way keeps the ring whole at the tail's tip."""
    px = px or (16 if glyph else 512)
    margin = 0.10
    xs, ys = avatar.BODY_PTS[0::2], avatar.BODY_PTS[1::2]
    side = max(max(xs) - min(xs), max(ys) - min(ys))
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2
    half = side / 2 + side * margin
    box = f'{cx - half:.1f} {cy - half:.1f} {2 * half:.1f} {2 * half:.1f}'
    # The face as the boards draw it, its own viewBox swapped for this one.
    inner = avatar.svg(px, glyph=glyph)
    inner = inner[inner.index('>') + 1:inner.rindex('</svg>')]
    under = f'<rect x="{cx - half:.1f}" y="{cy - half:.1f}" width="{2 * half:.1f}" height="{2 * half:.1f}" fill="{ground}"/>' if ground else ''
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="{box}">{under}{inner}</svg>\n'


def write(name, text):
    with open(os.path.join(HERE, name), 'w') as f:
        f.write(text)


def png(glyph, px, out=None, ground=None):
    """Draws the face at [px] square through Chromium, its ring tuned to that size; returns the PNG's bytes, and keeps it
    as [out] when given."""
    env = dict(os.environ)
    env.setdefault('NODE_PATH', '/opt/node-tools/node_modules')
    with tempfile.TemporaryDirectory() as tmp:
        src, dest = os.path.join(tmp, 'm.svg'), os.path.join(tmp, 'm.png')
        with open(src, 'w') as f:
            f.write(mark(glyph, ground, px))
        subprocess.run(['node', os.path.join(HERE, 'render_mark.cjs'), src, dest, str(px)], check=True, env=env)
        data = open(dest, 'rb').read()
    if out:
        with open(os.path.join(HERE, out), 'wb') as f:
            f.write(data)
    return data


def ico(images):
    """An .ico holding each (size, PNG bytes) as its own image: PNG entries, which every current system reads."""
    head = struct.pack('<HHH', 0, 1, len(images))
    entries, blobs, offset = b'', b'', 6 + 16 * len(images)
    for size, data in images:
        entries += struct.pack('<BBBBHHII', size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        blobs += data
        offset += len(data)
    return head + entries + blobs


def main():
    write('mark.svg', mark(glyph=True))
    write('mark-full.svg', mark(glyph=False))
    write('mark-light.svg', mark(glyph=True, ground=PAPER))
    write('mark-dark.svg', mark(glyph=True, ground=INK))
    for px in (48, 96, 192, 512):
        png(False, px, f'mark-{px}.png')
    with open(os.path.join(HERE, 'favicon.ico'), 'wb') as f:
        f.write(ico([(16, png(True, 16)), (32, png(True, 32)), (48, png(False, 48))]))
    png(False, 180, 'apple-touch-icon.png', ground=PAPER)
    check()


def icns(images):
    """An .icns holding each (type, PNG bytes): macOS reads PNG entries for every type from icp4 (16) to ic10 (1024)."""
    body = b''.join(kind.encode() + struct.pack('>I', 8 + len(data)) + data for kind, data in images)
    return b'icns' + struct.pack('>I', 8 + len(body)) + body


def app():
    """The app's icons: Ai's mark for the installers, the window and the APK's launcher (the basic ones stay `neue.*`, by
    tools/neue/mark.py, for the window while Ai is disabled)."""
    root = os.path.join(HERE, '..', '..', '..', 'app', 'neue')
    icons = os.path.join(root, 'icons')

    def face(px):
        return png(px < 40, px)

    with open(os.path.join(icons, 'neue-ai.png'), 'wb') as f:
        f.write(face(512))
    with open(os.path.join(icons, 'neue-ai.ico'), 'wb') as f:
        f.write(ico([(px, face(px)) for px in (16, 24, 32, 48, 64, 128, 256)]))
    with open(os.path.join(icons, 'neue-ai.icns'), 'wb') as f:
        f.write(icns([('icp4', face(16)), ('icp5', face(32)), ('icp6', face(64)), ('ic07', face(128)),
                      ('ic08', face(256)), ('ic09', face(512)), ('ic10', face(1024))]))
    with open(os.path.join(root, 'src', 'jvmMain', 'resources', 'icons', 'neue-ai.png'), 'wb') as f:
        f.write(face(256))
    # The published site's files (core/site/SiteHead.ASSETS): the same bytes as here, carried in the app.
    site = os.path.join(root, 'src', 'commonMain', 'composeResources', 'files', 'site')
    os.makedirs(site, exist_ok=True)
    for name in ('favicon.svg', 'favicon.ico', 'apple-touch-icon.png', 'mark-192.png', 'mark-512.png'):
        src = os.path.join(HERE, 'mark.svg' if name == 'favicon.svg' else name)
        with open(src, 'rb') as a, open(os.path.join(site, name), 'wb') as b:
            b.write(a.read())
    from PIL import Image
    assert Image.open(os.path.join(icons, 'neue-ai.png')).size == (512, 512)
    assert sorted(Image.open(os.path.join(icons, 'neue-ai.ico')).info['sizes'])[-1] == (256, 256)
    assert Image.open(os.path.join(icons, 'neue-ai.icns')).size[0] >= 512
    apk()
    print('mark: the app\'s icons written and checked')


# The adaptive icon's layer is 108 dp; the launcher's mask may cut anything outside the 66 dp circle at its centre. The face,
# with its own margin of a tenth, is drawn 56 dp square, so the tail's tip stays inside that circle (31.5 dp out).
LAYER, FACE, APK_PX = 108, 56, 432


def apk():
    """The APK's launcher icon (kai, 2026-12-08: "the app icon itself though should be Ai"): adaptive, Ai's whole face in
    its own colour on paper, and a monochrome layer for the themed icons of Android 13 and later — the face's silhouette,
    its ring with it, the eyes cut out so it is still Ai. Drawn once at 432 px (108 dp at xxxhdpi) into drawable-nodpi,
    which the launcher scales to the layer."""
    from PIL import Image
    res = os.path.join(HERE, '..', '..', '..', 'app', 'androidApp', 'src', 'main', 'res', 'drawable-nodpi')
    os.makedirs(res, exist_ok=True)
    side = round(APK_PX * FACE / LAYER)
    face = Image.open(io.BytesIO(png(False, side))).convert('RGBA')
    layer = Image.new('RGBA', (APK_PX, APK_PX), (0, 0, 0, 0))
    at = ((APK_PX - side) // 2, (APK_PX - side) // 2)
    layer.paste(face, at, face)
    layer.save(os.path.join(res, 'ic_launcher_ai.png'))
    # The silhouette: every drawn pixel at full ink, but the eyes (the face's only light colour inside the body: its yellow,
    # where red and green are high and blue is low), which are let through.
    mono = Image.new('RGBA', (APK_PX, APK_PX), (0, 0, 0, 0))
    px, out = layer.load(), mono.load()
    for y in range(APK_PX):
        for x in range(APK_PX):
            r, g, b, a = px[x, y]
            eye = r > 150 and g > 120 and b < 110
            out[x, y] = (255, 255, 255, 0 if eye else a)
    mono.save(os.path.join(res, 'ic_launcher_ai_mono.png'))
    for name in ('ic_launcher_ai.png', 'ic_launcher_ai_mono.png'):
        im = Image.open(os.path.join(res, name)).convert('RGBA')
        assert im.size == (APK_PX, APK_PX), (name, im.size)
        assert im.getpixel((0, 0))[3] == 0, f'{name} has a ground'
        # Nothing outside the safe zone's circle.
        r = APK_PX * 33 / LAYER
        c = APK_PX / 2
        a = im.split()[3].load()
        assert all(a[x, y] < 8 for y in range(APK_PX) for x in range(APK_PX) if (x - c) ** 2 + (y - c) ** 2 > r * r), f'{name} leaves the safe zone'
    print('mark: the launcher\'s layers written and checked')


def check():
    """Every PNG is the size it says, the transparent ones have a transparent corner, the touch icon none."""
    from PIL import Image
    for px in (48, 96, 192, 512):
        im = Image.open(os.path.join(HERE, f'mark-{px}.png')).convert('RGBA')
        assert im.size == (px, px), (px, im.size)
        assert im.getpixel((0, 0))[3] == 0, f'mark-{px}.png has a ground'
    touch = Image.open(os.path.join(HERE, 'apple-touch-icon.png')).convert('RGBA')
    assert touch.size == (180, 180) and touch.getpixel((0, 0))[3] == 255, 'apple-touch-icon.png is not an opaque 180 square'
    sizes = sorted(Image.open(os.path.join(HERE, 'favicon.ico')).info['sizes'])
    assert sizes == [(16, 16), (32, 32), (48, 48)], sizes
    print('mark: every file written and checked')


if __name__ == '__main__':
    main()
    if '--app' in sys.argv[1:]:
        app()
