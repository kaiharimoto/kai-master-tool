"""Ai's face for the boards, from the app's own traced geometry (core/ai/avatar/AvatarGeometry.kt), drawn as AiAvatar draws
it at rest: the white ring round the head, the body, the veins and cheeks (the full face only), the two superellipse eyes.
Colours are AiAvatar's (content, NEUE-UI §11). Never a stand-in: kai, 2026-12-07."""
import math, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
GEOM = os.path.join(HERE, '..', '..', '..', '..', 'app/core/src/commonMain/kotlin/com/kaiharimoto/mastertool/core/ai/avatar/AvatarGeometry.kt')
BODY, VEIN, EYE, RING = '#362E42', '#8747C2', '#FBF539', '#FFFFFF'
FULL, GLYPH = (36, -60, 470), (93, 0, 346)   # AvatarLayout.full and .glyph: x, y, side


def _floats(block):
    return [float(x) for x in re.findall(r'-?\d+(?:\.\d+)?(?=f)', block)]


def _load():
    t = open(GEOM).read()
    body = _floats(t[t.index('val body = floatArrayOf('):t.index('val veins')])
    veins = []
    for m in re.finditer(r'Vein\(\s*"[^"]*",\s*floatArrayOf\(([^)]*)\),\s*([\d.]+)f,\s*closed\s*=\s*(true|false)', t):
        veins.append((_floats(m.group(1)), float(m.group(2)), m.group(3) == 'true'))
    cheeks = [tuple(float(v) for v in m.groups()) for m in re.finditer(r'Oval\(([\d.]+)f, ([\d.]+)f, ([\d.]+)f, ([\d.]+)f, (-?[\d.]+)f\)', t)]
    eyes = [tuple(float(v) for v in m.groups()) for m in re.finditer(r'EyeBase\(([\d.]+)f, ([\d.]+)f, ([\d.]+)f, ([\d.]+)f, (-?[\d.]+)f, ([\d.]+)f\)', t)]
    return body, veins, cheeks, eyes


BODY_PTS, VEINS, CHEEKS, EYES = _load()


def _cubic_path(p, close):
    d = f'M{p[0]:.1f} {p[1]:.1f}'
    i = 2
    while i + 5 < len(p):
        d += f' C{p[i]:.1f} {p[i+1]:.1f} {p[i+2]:.1f} {p[i+3]:.1f} {p[i+4]:.1f} {p[i+5]:.1f}'
        i += 6
    return d + (' Z' if close else '')


def _eye(cx, cy, rx, ry, tilt, n, steps=64):
    pts = []
    for k in range(steps):
        t = 2 * math.pi * k / steps
        c, s = math.cos(t), math.sin(t)
        x = rx * math.copysign(abs(c) ** (2 / n), c)
        y = ry * math.copysign(abs(s) ** (2 / n), s)
        a = math.radians(tilt)
        pts.append((cx + x * math.cos(a) - y * math.sin(a), cy + x * math.sin(a) + y * math.cos(a)))
    return 'M' + ' L'.join(f'{x:.1f} {y:.1f}' for x, y in pts) + ' Z'


def svg(size, glyph=None):
    """An <svg> of Ai's face, [size] px square; the glyph (head alone, no veins) below 40 px as the app chooses."""
    glyph = size < 40 if glyph is None else glyph
    vx, vy, vs = GLYPH if glyph else FULL
    u = size / vs
    outline = 2 * min(max(2.6 * u, 1.4), 3) / u
    body = _cubic_path(BODY_PTS, True)
    parts = [f'<path d="{body}" fill="none" stroke="{RING}" stroke-width="{outline:.2f}" stroke-linejoin="round"/>',
             f'<path d="{body}" fill="{BODY}"/>']
    if not glyph:
        inner = ''.join(f'<path d="{_cubic_path(p, c)}" fill="none" stroke="{VEIN}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>' for p, w, c in VEINS)
        inner += ''.join(f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" transform="rotate({tl} {cx} {cy})" fill="{VEIN}"/>' for cx, cy, rx, ry, tl in CHEEKS)
        parts.append(f'<clipPath id="b{size}"><path d="{body}"/></clipPath><g clip-path="url(#b{size})">{inner}</g>')
    parts += [f'<path d="{_eye(*e)}" fill="{EYE}"/>' for e in EYES]
    return f'<svg width="{size}" height="{size}" viewBox="{vx} {vy} {vs} {vs}" style="overflow:visible">{"".join(parts)}</svg>'
