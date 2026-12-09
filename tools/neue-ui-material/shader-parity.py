#!/usr/bin/env python3
"""Material's shader path against its CPU path (docs/neue-ui/MATERIAL.md §9).

Renders tools/neue-ui-material/material.sksl with Skia's CPU raster backend (skia-python, which runs runtime effects in
32-bit floats as a GPU does) from the inputs material.js hands it, at seven steps of every golden case, and compares it
pixel for pixel with material.js's own tile. Prints, per case, the share of pixels that are identical, and how far apart
the others are.

    python3 -m venv /tmp/sk && /tmp/sk/bin/pip install skia-python numpy      (on Linux also: apt-get install libegl1)
    /tmp/sk/bin/python tools/neue-ui-material/shader-parity.py                (SAVE=dir keeps each differing step)
"""
import base64, json, os, subprocess
import numpy as np
import skia

HERE = os.path.dirname(os.path.abspath(__file__))
SKSL = open(os.path.join(HERE, "material.sksl")).read()
WIDTH = {skia.RuntimeEffect.UniformType.kFloat: 1, skia.RuntimeEffect.UniformType.kFloat2: 2,
         skia.RuntimeEffect.UniformType.kFloat3: 3, skia.RuntimeEffect.UniformType.kFloat4: 4}
ARRAYS = {"uTrail": 40}


def image(d):
    raw = np.frombuffer(base64.b64decode(d["bytes"]), dtype=np.uint8).reshape(d["h"], d["w"], 4)
    return skia.Image.fromarray(raw.copy(), colorType=skia.kRGBA_8888_ColorType, alphaType=skia.kOpaque_AlphaType)


def shader(effect, item):
    # the uniforms, packed tightly in the order they are declared, an array's elements one after another
    flat = []
    item["uniforms"]["uPP"] = 1.0                            # drawn here at the tile's own size: one device pixel a tile pixel
    for u in effect.uniforms():
        v = item["uniforms"][u.name]
        v = v if isinstance(v, list) else [v]
        assert len(v) == WIDTH[u.type] * ARRAYS.get(u.name, 1), u.name
        flat += [float(x) for x in v]
    children = [skia.RuntimeEffectChildPtr(image(item[n]).makeShader(skia.TileMode.kClamp, skia.TileMode.kClamp,
                                                                      skia.SamplingOptions(skia.FilterMode.kNearest)))
                for n in ("field", "lut", "hash")]
    vec = skia.VectorRuntimeEffectChildPtr(children)          # kept alive while the span over it is used
    span = skia.SpanRuntimeEffectChildPtr(vec)
    made = effect.makeShader(skia.Data.MakeWithCopy(np.array(flat, dtype=np.float32).tobytes()), span)
    return made, (vec, children)


def main():
    data = json.loads(subprocess.check_output(["node", os.path.join(HERE, "shader-inputs.js")]))
    effect = skia.RuntimeEffect.MakeForShader(SKSL)
    totals, worst = {}, 1.0
    for item in data:
        w, h = item["tile"]["w"], item["tile"]["h"]
        surface = skia.Surface.MakeRaster(skia.ImageInfo.Make(w, h, skia.kRGBA_8888_ColorType, skia.kPremul_AlphaType))
        made, keep = shader(effect, item)
        surface.getCanvas().drawRect(skia.Rect.MakeWH(w, h), skia.Paint(Shader=made))
        got = surface.makeImageSnapshot().toarray(colorType=skia.kRGBA_8888_ColorType)
        want = np.frombuffer(base64.b64decode(item["tile"]["bytes"]), dtype=np.uint8).reshape(h, w, 4)
        diff = np.any(got[:, :, :3] != want[:, :, :3], axis=2)
        n = int(diff.sum())
        far = np.abs(got[:, :, :3].astype(int) - want[:, :, :3].astype(int)).max(axis=2)[diff] if n else np.zeros(0, int)
        t = totals.setdefault(item["case"], [0, 0, 0, 0])
        t[0] += w * h; t[1] += n; t[2] = max(t[2], int(far.max()) if n else 0); t[3] += int((far <= 2).sum())
        worst = min(worst, 1 - n / (w * h))
        if n and os.environ.get("SAVE"):
            np.save(os.path.join(os.environ["SAVE"], f"{item['case']}-{item['step']}.npy"), np.stack([got, want]))
    for name, (px, n, mx, small) in totals.items():
        print(f"{name:24s} identical {100 * (1 - n / px):8.4f} %   differing {n:6d} of {px:8d}   "
              f"largest difference {mx:3d} of 255   within 2 of 255: {small}")
    print(f"the worst single step: {100 * worst:.4f} % identical")


if __name__ == "__main__":
    main()
