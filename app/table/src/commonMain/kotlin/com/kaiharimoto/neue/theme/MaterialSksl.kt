package com.kaiharimoto.neue.theme

/**
 * Material's ground as a runtime shader (`docs/neue-ui/MATERIAL.md` §4.3, the primary path): `tools/neue-ui-material/material.sksl`
 * word for word, which `MaterialSkslTest` holds it to. Its inputs are core's `MaterialShaderInputs`; `MaterialShaderParityTest`
 * holds what it draws to the CPU path's tile. Generated: change the `.sksl`, then this.
 */
object MaterialSksl {
    const val SOURCE: String = """// Material's ground as a runtime shader: docs/neue-ui/MATERIAL.md §3–§4, kai's choice, one pixel of the tile at a time.
// SkSL as Skia's runtime effects take it (the desktop, through :builder's StageShader seam) and AGSL as Android 13+ takes
// it. Held to what both allow: GLSL ES 1.0's features, so no bitwise operators, no unsigned integers, loops of constant
// bound. Its inputs are made each step on the CPU by material.js's Ground.shaderInputs() (the port: MaterialShaderInputs):
// three small opaque images, sampled at texel centres with no filtering, and the uniforms below.
// shader-parity.py renders it on Skia's CPU raster backend and compares it with material.js's own tile.

uniform shader field;      // 2·fc × fr: (2i, j) the wash N, (2i+1, j) the fine octave NF, each 24-bit fixed point over [−2, 2)
uniform shader lut;        // 160 × 48: kai's colour table, lightness across, mix down, opaque sRGB bytes
uniform shader hash;       // a window of the near layer's cells: floor(h·2²²)·4 + the speck's place in its cell (0–3)

uniform float2 uTile;      // the tile, in tile pixels (cols, rows)
uniform float uPP;         // device pixels a tile pixel
uniform float uS;          // tile pixels a dp
uniform float uStep;       // node spacing in tile pixels (2^sh)
uniform float uHalf;       // 2^(sh−1)
uniform float2 uWH;        // the window in dp
uniform float2 uGrid;      // the fine grid's size (fc, fr)
uniform float2 uC4;        // the hold grid's size (c4, r4), 4 dp cells
uniform float4 uBand;      // sx, sy, s, w: the band's direction, its place and its width
uniform float uBs;         // the band's strength
uniform float4 uAmb;       // Weather: grow, breath, bright, shear
uniform float uBreath;     // 2πt/11, reduced mod 2π on the CPU
uniform float4 uLook;      // A (the dots), range (the clusters), spark (the specks), intensity
uniform float uQ;          // the screen's pitch, px
uniform float uK2;         // Q²/π
uniform float uSc;         // 159 / (LUT_HI − LUT_LO)
uniform float uRecede;     // 0, or 0.7 under a dialog
uniform float uHolds;      // held rects in use, 0–2
uniform float4 uHold0;     // x, y, w, h in dp
uniform float4 uHold1;
uniform float3 uPtr;       // the pointer, dp, and its envelope
uniform float2 uLight;     // strength, radius (0, 0 when off)
uniform float2 uWake;      // strength, radius
uniform float uTrailN;     // trail points in use, 0–40
uniform float3 uTrail[40]; // x, y (dp), weight
uniform float2 uScreen;    // (fx − fy) mod Q and (fx + fy) mod Q, from the far layer's offsets
uniform float4 uDots;      // the middle layer's offset: fraction across, fraction down, and the parities of its whole parts
uniform float4 uSpeck;     // the near layer's ox, oy (0 or 1), and the hash window's origin relative to the cells in view
uniform float2 uHashSize;  // the hash window's size in cells

const float LUT_LO = -0.14;

float fall(float d2, float r) {
    if (r <= 0.0 || d2 >= r * r) return 0.0;
    float u = 1.0 - d2 / (r * r);
    return u * u;
}
float3 bytes(float3 c) { return floor(c * 255.0 + 0.5); }
float fixed24(float2 at) {
    float3 b = bytes(float3(field.eval(at).rgb));
    return (b.r * 65536.0 + b.g * 256.0 + b.b) / 4194304.0 - 2.0;
}
float lightIndex(float dl) { return clamp(floor((dl - LUT_LO) * uSc + 0.5), 0.0, 159.0); }
half4 colour(float mi, float dl) { return lut.eval(float2(lightIndex(dl) + 0.5, mi + 0.5)); }
float parity(float n) { return n - 2.0 * floor(n * 0.5); }
float held(float x, float y, float4 r) {
    float dx = max(max(r.x - x, 0.0), x - r.x - r.z), dy = max(max(r.y - y, 0.0), y - r.y - r.w);
    return clamp(1.0 - sqrt(dx * dx + dy * dy) / 28.0, 0.0, 1.0);
}

// A node: every amount a pixel near it takes (MATERIAL.md §3, "The nodes").
void node(float ni, float nj, out float thr, out float lean, out float mi, out float dot, out float sd, out float g,
          out float x, out float y) {
    x = min(uWH.x, (ni * uStep + uHalf) / uS);
    y = min(uWH.y, (nj * uStep + uHalf) / uS);
    // the field at the node: bilinear over the fine grid
    float fx = x / 16.0 + 1.0, fy = y / 16.0 + 1.0;
    float i = min(uGrid.x - 2.0, max(0.0, floor(fx))), j = min(uGrid.y - 2.0, max(0.0, floor(fy)));
    float tx = clamp(fx - i, 0.0, 1.0), ty = clamp(fy - j, 0.0, 1.0);
    float w00 = (1.0 - tx) * (1.0 - ty), w10 = tx * (1.0 - ty), w01 = (1.0 - tx) * ty, w11 = tx * ty;
    float2 b = float2(2.0 * i + 0.5, j + 0.5);
    float sn = fixed24(b) * w00 + fixed24(b + float2(2.0, 0.0)) * w10 + fixed24(b + float2(0.0, 1.0)) * w01 + fixed24(b + float2(2.0, 1.0)) * w11;
    float snf = fixed24(b + float2(1.0, 0.0)) * w00 + fixed24(b + float2(3.0, 0.0)) * w10 + fixed24(b + float2(1.0, 1.0)) * w01 + fixed24(b + float2(3.0, 1.0)) * w11;
    float snc = (sn - 0.38 * snf) / 0.62;
    float d = (x * uBand.x + y * uBand.y - uBand.z) / uBand.w;
    float sb = uBs * exp(-d * d);
    // a menu's hold, on its 4 dp grid, and a dialog's recede
    float c4 = clamp(floor(x / 4.0), 0.0, uC4.x - 1.0), r4 = clamp(floor(y / 4.0), 0.0, uC4.y - 1.0), hx = (c4 + 0.5) * 4.0, hy = (r4 + 0.5) * 4.0;
    float ch = 0.0;
    if (uHolds > 0.5) ch = max(ch, held(hx, hy, uHold0));
    if (uHolds > 1.5) ch = max(ch, held(hx, hy, uHold1));
    g = 1.0 - max(ch, uRecede);
    // darkness: the slow wash, the band, the breath; the pointer's light and wake
    float dark = 0.42 - 0.7 * snc + (uAmb.x * sb + uAmb.y * sin(uBreath + 4.0 * snc));
    float dx = x - uPtr.x, dy = y - uPtr.y, d2 = dx * dx + dy * dy;
    bool live = uPtr.z > 0.01;
    float lf = (live && d2 < uLight.y * uLight.y) ? fall(d2, uLight.y) : 0.0;
    if (lf > 0.0) dark -= uLight.x * 0.3 * lf * uPtr.z;
    if (uTrailN > 0.5) {
        float wk = 0.0;
        for (int k = 0; k < 40; k++) {
            if (float(k) < uTrailN) { float ex = x - uTrail[k].x, ey = y - uTrail[k].y; wk += fall(ex * ex + ey * ey, uWake.y) * uTrail[k].z; }
        }
        dark -= uWake.x * 0.45 * min(1.0, wk);
    }
    thr = clamp(dark, 0.03, 0.8) * uK2;
    lean = uAmb.w * sb * uQ * 0.3;
    float m = clamp(0.5 + 0.9 * sn + 0.45 * sb, 0.0, 1.0);
    mi = min(floor(m * 47.0 + 0.5), 47.0);
    dot = (uLook.x * (0.7 * sn + 0.75 * sb * uAmb.z) + 0.024) * g;
    sd = (0.01 + 0.06 * sb + 0.025 * max(0.0, snf - 0.1)) * (0.5 + 0.9 * uLook.w) * 0.8 * g;
    if (lf > 0.0) sd *= 1.0 + 4.0 * uLight.x * lf * uPtr.z;
}

half4 main(float2 p) {
    float u = floor(p.x / uPP), v = floor(p.y / uPP);
    float ni = floor((u + uHalf) / uStep), nj = floor((v + uHalf) / uStep);
    float thr, lean, mi, dot, sd, g, x, y;
    node(ni, nj, thr, lean, mi, dot, sd, g, x, y);
    // the far layer: inside a cluster of the 45° screen, or the ground between
    float q = uQ, h = q * 0.5 - 0.5;
    float a = mod(uScreen.x - v + u, q), c = mod(uScreen.y + v + u, q);
    float la = a + lean;
    la = la >= q ? la - q : (la < 0.0 ? la + q : la);
    float da = la - h, dc = c - h;
    bool inside = da * da + dc * dc < thr;
    float fo = inside ? -0.055 * uLook.y * g : 0.0;
    // Drift's dots: one pixel in each 2 × 2, shared by area with the middle layer's fraction
    float wx = parity(u + uDots.z) == 0.0 ? 1.0 - uDots.x : uDots.x;
    float wy = parity(v + uDots.w) == 0.0 ? 1.0 - uDots.y : uDots.y;
    float w = wx * wy;
    float dO = 0.41 * fo + 0.59 * dot;
    half4 res = w <= 0.02 ? colour(mi, fo) : colour(mi, fo + (dO - fo) * w);
    // the specks: this pixel is its cell's speck place, and the speck's chance is passed here
    float cu = u + uSpeck.x, cv = v + uSpeck.y, ci = floor(cu * 0.5), cj = floor(cv * 0.5);
    float3 hb = bytes(float3(hash.eval(float2(ci + uSpeck.z + 0.5, cj + uSpeck.w + 0.5)).rgb));
    float n = hb.r * 65536.0 + hb.g * 256.0 + hb.b, place = n - 4.0 * floor(n * 0.25), hh = floor(n * 0.25) / 4194304.0;
    float pu = parity(place), pv = floor(place * 0.5);
    if (cu - 2.0 * ci == pu && cv - 2.0 * cj == pv) {
        // the cell's own first chance, read at its corner's node (as the CPU skips most cells)
        float kx = clamp(2.0 * ci - uSpeck.x, 0.0, uTile.x - 1.0), ky = clamp(2.0 * cj - uSpeck.y, 0.0, uTile.y - 1.0);
        float kni = floor((kx + uHalf) / uStep), knj = floor((ky + uHalf) / uStep), ksd = sd;
        if (kni != ni || knj != nj) { float t0, t1, t2, t3, t4, t5, t6; node(kni, knj, t0, t1, t2, t3, ksd, t4, t5, t6); }
        if (hh < ksd * 1.25 && hh < sd) {
            float f = (sd - hh) / 0.008, s = f < 0.4 ? 0.35 : (f < 0.75 ? 0.6 : 0.9);
            res = colour(mi, (1.0 - s) * fo + s * uLook.z * g);
        }
    }
    return half4(res.rgb, 1.0);
}
"""
}
