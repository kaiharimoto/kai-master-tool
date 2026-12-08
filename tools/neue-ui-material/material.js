// Material, as kai chose it in round five: the reference implementation the app's port is held to.
//
// This is round five's page engine (round-5.template.html: the field, ENG.nodes, ENG.rows, ENG.specks, the clock and the
// pointer) cut down to kai's choice and nothing else: Halftone, the Weather ambient, the pointer parting the layers,
// lighting the ground and leaving a wake, character 1, kai's own colour. No DOM and no clock of its own: the caller
// gives it the time. golden.js proves it draws the page's pixels exactly and writes the golden tiles the port must match.
// docs/neue-ui/MATERIAL.md is the spec; where they differ, this file is right and the spec is a bug.
//
// Numbers that are stored in a Float32Array here are stored as 32-bit floats in the port too (FloatArray, `.toFloat()`
// on store, `.toDouble()` on read); everything else is a 64-bit double. Trigonometry, exp and pow are fdlibm's
// (`StrictMath` on the JVM and Android), which is what V8 runs.
"use strict";
(function (root) {

/* ───────────── kai's settings, the round-five state, verbatim (2026-12-08) ───────────── */
const KAI = Object.freeze({
  round: 5, structure: "halftone", ambient: "weather",
  react: { part: { on: true, s: 1, r: 0 }, wake: { on: true, s: 0.6, r: 400 }, light: { on: true, s: 1, r: 400 } },
  character: 1, palette: "own", colourTime: "fixed", tint: 0, farScale: 4, boldness: 0.31, cell: 2, pixel: 1, specks: 0.055,
  intensity: 1, speed: 2.2, inkA: { hue: 147, chroma: 0.02 }, inkB: { hue: 320, chroma: 0.016 }, ground: 0.3, bandHue: 0,
  band: { every: 40, width: 0.4, angle: 0, strength: 1 }, words: "none", rule: "7", quiet: 0.62,
});
/* the Weather ambient's row */
const WEATHER = Object.freeze({ speed: 1.4, wash: 1.6, grow: 0.25, bright: 1.2, shear: 0.5, breath: 0.06, gust: 0.6 });
/* each layer's speed and heading at rest (round two's velocities: far, middle, near), as V8 computes hypot and atan2 */
const SPEED0 = [0.7433034373659252, 0.4657252408878007, 0.3807886552931954];
const HEAD0 = [0.3430239404207034, 2.8809902618424523, -1.1659045405098132];
const WANDER_P = [420, 660, 780];                                     // seconds of ground time for a heading to turn once
const PART_DEPTH = [3, 8, 16];                                        // points of parallax at the window's edge, far to near
const STEPS = 15;                                                     // steps a second

/* ───────────── colour: OKLab to sRGB bytes through two tables ───────────── */
const ENC = new Uint8ClampedArray(4096);
for (let i = 0; i < 4096; i++) { const c = i / 4095; ENC[i] = Math.round(255 * (c <= 0.0031308 ? 12.92 * c : 1.055 * Math.pow(c, 1 / 2.4) - 0.055)); }
const enc = v => ENC[v <= 0 ? 0 : v >= 1 ? 4095 : (v * 4095) | 0];
const DEC = new Float32Array(256);
for (let i = 0; i < 256; i++) { const c = i / 255; DEC[i] = c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); }
const TMP = new Float32Array(3);                                      // linear sRGB, rounded to 32-bit floats before encoding
function okLin(L, a, b) {
  const l_ = L + 0.3963377774 * a + 0.2158037573 * b, m_ = L - 0.1055613458 * a - 0.0638541728 * b, s_ = L - 0.0894841775 * a - 1.2914855480 * b;
  const l = l_ * l_ * l_, m = m_ * m_ * m_, s = s_ * s_ * s_;
  TMP[0] = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
  TMP[1] = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
  TMP[2] = -0.0041960863 * l - 0.7034186147 * m + 1.7076956850 * s;
}
/* a pixel is little-endian RGBA in a 32-bit word: r in the low byte, alpha 255 in the high */
const pack = (r, g, b) => ((255 << 24) | (b << 16) | (g << 8) | r) >>> 0;
let LY = 0;                                                           // the last packed colour's relative luminance
function okPack(L, a, b) { okLin(L, a, b); const r = enc(TMP[0]), g = enc(TMP[1]), bl = enc(TMP[2]); LY = 0.2126 * DEC[r] + 0.7152 * DEC[g] + 0.0722 * DEC[bl]; return pack(r, g, bl); }
const LUT_M = 48, LUT_L = 160, LUT_LO = -0.14, LUT_HI = 0.18;          // mix steps × lightness steps, lightness offsets
const DEG = Math.PI / 180;
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;

/* ───────────── noise: Perlin with a seeded table ───────────── */
const PERM = new Uint8Array(512), GX = new Float32Array(256), GY = new Float32Array(256);
(() => { let s = 1337; const rnd = () => (s = (s * 1664525 + 1013904223) >>> 0) / 4294967296;
  const p = [...Array(256).keys()]; for (let i = 255; i > 0; i--) { const j = (rnd() * (i + 1)) | 0; [p[i], p[j]] = [p[j], p[i]]; }
  for (let i = 0; i < 512; i++) PERM[i] = p[i & 255];
  for (let i = 0; i < 256; i++) { const a = rnd() * Math.PI * 2; GX[i] = Math.cos(a); GY[i] = Math.sin(a); } })();
function perlin(x, y) {
  const xi = Math.floor(x), yi = Math.floor(y), xf = x - xi, yf = y - yi, X = xi & 255, Yi = yi & 255;
  const u = xf * xf * xf * (xf * (xf * 6 - 15) + 10), v = yf * yf * yf * (yf * (yf * 6 - 15) + 10);
  const a = PERM[X + PERM[Yi]], b = PERM[X + 1 + PERM[Yi]], c = PERM[X + PERM[Yi + 1]], d = PERM[X + 1 + PERM[Yi + 1]];
  const n00 = GX[a] * xf + GY[a] * yf, n10 = GX[b] * (xf - 1) + GY[b] * yf, n01 = GX[c] * xf + GY[c] * (yf - 1), n11 = GX[d] * (xf - 1) + GY[d] * (yf - 1);
  const x1 = n00 + u * (n10 - n00), x2 = n01 + u * (n11 - n01);
  return 1.41 * (x1 + v * (x2 - x1));
}
function n3(x, y, z) { const zi = Math.floor(z), f = z - zi, s = f * f * (3 - 2 * f);
  const a = perlin(x + zi * 17.13, y + zi * 31.71), b = perlin(x + (zi + 1) * 17.13, y + (zi + 1) * 31.71); return a + s * (b - a); }
/* the specks' hash */
const ih = (x, y, s) => { let h = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(s, 2147483647) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };

/* ───────────── the field: a slow octave, a fine one, and the band ───────────── */
function makeField(W, H) {
  const g = 16, gc = 48, fc = Math.ceil(W / g) + 3, fr = Math.ceil(H / g) + 3, cc = Math.ceil(W / gc) + 3, cr = Math.ceil(H / gc) + 3;
  return { W, H, g, gc, fc, fr, cc, cr, NC: new Float32Array(cc * cr), NF: new Float32Array(fc * fr), N: new Float32Array(fc * fr),
    sx: 0, sy: 1, s: 0, w: 1, Bs: 1, t: 0, phase: 0, warm: false };
}
/* full: every row of the fine octave; else alternate rows, by the step's parity (the parity is part of the state) */
function stepField(Fd, band, t, full) {
  const { g, gc, fc, fr, cc, cr, NC, NF, N } = Fd, half = (Fd.phase = Fd.phase + 1) & 1;
  Fd.t = t;
  for (let j = 0, k = 0; j < cr; j++) for (let i = 0; i < cc; i++, k++) NC[k] = n3(((i - 1) * gc) / 300, ((j - 1) * gc) / 300 - t * 0.010, t * 0.022);
  for (let j = 0, k = 0; j < fr; j++) for (let i = 0; i < fc; i++, k++) {
    const x = (i - 1) * g, y = (j - 1) * g;
    if (full || (j & 1) === half) NF[k] = n3(x / 80 + t * 0.025, y / 80, t * 0.06 + 2);
    const cx = x / gc + 1, cy = y / gc + 1, ci = Math.min(cc - 2, Math.max(0, Math.floor(cx))), cj = Math.min(cr - 2, Math.max(0, Math.floor(cy))), tx = cx - ci, ty = cy - cj, q = cj * cc + ci;
    const nc = (NC[q] * (1 - tx) + NC[q + 1] * tx) * (1 - ty) + (NC[q + cc] * (1 - tx) + NC[q + cc + 1] * tx) * ty;
    N[k] = 0.62 * nc + 0.38 * NF[k];
  }
  const a = band.angle * DEG; Fd.sx = Math.sin(a); Fd.sy = Math.cos(a);
  const ps = [0, Fd.W * Fd.sx, Fd.H * Fd.sy, Fd.W * Fd.sx + Fd.H * Fd.sy], p0 = Math.min(...ps), span = Math.max(...ps) - p0;
  Fd.w = Math.max(40, band.width * span * 0.5);
  Fd.s = p0 - 1.6 * Fd.w + (((t / band.every) % 1 + 1) % 1) * (span + 3.2 * Fd.w);
  Fd.Bs = band.strength;
}
/* the field at a point: SN the wash, SNF its fine octave, SNC its slow one, SB the band (0…strength) */
let SN = 0, SNF = 0, SNC = 0, SB = 0;
function sample(Fd, x, y) {
  const fx = x / Fd.g + 1, fy = y / Fd.g + 1, fc = Fd.fc;
  const i = Math.min(Fd.fc - 2, Math.max(0, fx | 0)), j = Math.min(Fd.fr - 2, Math.max(0, fy | 0)), tx = clamp(fx - i, 0, 1), ty = clamp(fy - j, 0, 1), k = j * fc + i;
  const w00 = (1 - tx) * (1 - ty), w10 = tx * (1 - ty), w01 = (1 - tx) * ty, w11 = tx * ty, N = Fd.N, NF = Fd.NF;
  SN = N[k] * w00 + N[k + 1] * w10 + N[k + fc] * w01 + N[k + fc + 1] * w11;
  SNF = NF[k] * w00 + NF[k + 1] * w10 + NF[k + fc] * w01 + NF[k + fc + 1] * w11;
  SNC = (SN - 0.38 * SNF) / 0.62;
  const d = (x * Fd.sx + y * Fd.sy - Fd.s) / Fd.w; SB = Fd.Bs * Math.exp(-d * d);
}

/* ───────────── the ground ─────────────
   W × H: the window in points (dp); k: device pixels a point; cw × ch: the canvas in device pixels.
   hold: rects (points) a menu stands on, the layers fading out over 28 pt round each; recede: a dialog is open.      */
const BIAS = 840 * 10000, SPK = [0.35, 0.6, 0.9];
class Ground {
  constructor({ W, H, k = 1, cw = Math.round(W * k), ch = Math.round(H * k), settings = KAI, hold = [], recede = false }) {
    const st = settings, L = this; this.st = st;
    Object.assign(L, { W, H, k, cw, ch });
    const pp = Math.max(1, Math.round(st.pixel * k)); L.pp = pp; L.cols = Math.ceil(cw / pp); L.rows = Math.ceil(ch / pp);
    L.tile = new Uint32Array(L.cols * L.rows);
    L.sh = Math.max(1, Math.min(4, Math.round(Math.log2(16 * k / pp)))); L.nc = (L.cols >> L.sh) + 2; L.nr = (L.rows >> L.sh) + 2; const n = L.nc * L.nr;
    L.cF = new Uint32Array(n * 2); L.fO = new Float32Array(n * 2); L.dO = new Float32Array(n * 2); L.mI = new Int32Array(n);
    L.cS = new Uint32Array(n * 2 * 3); L.dS = new Float32Array(n); L.THRn = new Float32Array(n); L.LEANn = new Float32Array(n);
    L.lv = new Uint8Array(L.cols * L.rows); L.THR = new Float32Array(L.nc); L.LEAN = new Float32Array(L.nc);
    // the hold: a 4 pt grid, 1 inside a held rect, falling to 0 over 28 pt outside it
    L.c4 = Math.ceil(W / 4); L.r4 = Math.ceil(H / 4); L.CH = new Float32Array(L.c4 * L.r4);
    L.holds = hold.map(r => [r.x, r.y, r.w, r.h]);
    for (const r of hold) for (let j = 0, q = 0; j < L.r4; j++) for (let i = 0; i < L.c4; i++, q++) { const x = (i + 0.5) * 4, y = (j + 0.5) * 4;
      const dx = Math.max(r.x - x, 0, x - r.x - r.w), dy = Math.max(r.y - y, 0, y - r.y - r.h); L.CH[q] = Math.max(L.CH[q], clamp(1 - Math.hypot(dx, dy) / 28, 0, 1)); }
    L.Fd = makeField(W, H);
    L.CLK = { t: 0, field: 0, off: [0, 0, 0, 0, 0, 0] };              // the ground's own time: it stops while the ground rests
    L.PT = { x: -1e4, y: -1e4, nx: 0, ny: 0, snx: 0, sny: 0, env: 0, inside: false, lastMove: -1e9, trail: [] };
    L.setRecede(recede);
  }
  /* colours and amounts; a dialog moves the ground 0.03 toward the ink's opposite and keeps 30 % of every layer */
  setRecede(on) {
    const L = this, st = L.st, hA = st.inkA.hue * DEG, hB = st.inkB.hue * DEG;
    L.aA = st.inkA.chroma * Math.cos(hA); L.bA = st.inkA.chroma * Math.sin(hA); L.aB = st.inkB.chroma * Math.cos(hB); L.bB = st.inkB.chroma * Math.sin(hB);
    L.ink = Ground.inkFor(st.ground); L.recede = on ? 0.7 : 0; L.rate = on ? 0.4 : 1;
    L.b = st.ground + L.recede * (L.ink === "light" ? -0.03 : 0.025); L.A = 0.025 + 0.10 * st.intensity; L.Cm = 0.45 + 0.6 * st.intensity;
    L.F = Math.max(1, 1 + (2 * st.farScale - 1) * st.boldness); L.Q = Math.max(2, L.F * Math.SQRT2);
    L.range = (0.15 + 0.85 * st.boldness) * (0.025 + 0.10 * st.intensity) / 0.075; L.spark = st.specks;
    L.LUT = new Uint32Array(LUT_M * LUT_L); L.LUTY = new Float32Array(LUT_M * LUT_L);
    for (let mi = 0; mi < LUT_M; mi++) { const m = mi / (LUT_M - 1), a = (L.aA + (L.aB - L.aA) * m) * L.Cm, b = (L.bA + (L.bB - L.bA) * m) * L.Cm;
      for (let li = 0; li < LUT_L; li++) { const q = mi * LUT_L + li; L.LUT[q] = okPack(L.b + LUT_LO + (LUT_HI - LUT_LO) * li / (LUT_L - 1), a, b); L.LUTY[q] = LY; } }
  }
  static inkFor(ground) { okLin(ground, 0, 0); const y = 0.2126 * DEC[enc(TMP[0])] + 0.7152 * DEC[enc(TMP[1])] + 0.0722 * DEC[enc(TMP[2])]; return y < 0.18 ? "light" : "dark"; }

  /* ── the clock: dt is seconds of ground time (real awake time × speed × the dialog's 0.4) ── */
  velocity(l, t) {
    const a0 = HEAD0[l] + 2 * Math.PI * t / WANDER_P[l], gust = 1 + WEATHER.gust * 0.9 * Math.cos(2 * Math.PI * t / 37 + l);
    return [SPEED0[l] * Math.cos(a0) * WEATHER.speed * gust, SPEED0[l] * Math.sin(a0) * WEATHER.speed * gust];
  }
  advance(dt) {
    const C = this.CLK; C.t += dt; C.field += dt * WEATHER.wash;
    for (let l = 0; l < 3; l++) { const v = this.velocity(l, C.t); C.off[2 * l] += v[0] * dt; C.off[2 * l + 1] += v[1] * dt; }
  }

  /* ── the pointer: x, y in points; nx, ny the pointer across the window, −1…1 (or the tilt); now in ms of awake time ── */
  pointer(x, y, inside, nx, ny, now) {
    const PT = this.PT; PT.inside = inside; PT.nx = nx; PT.ny = ny;
    if (!inside) return;
    const last = PT.trail[PT.trail.length - 1], gap = Math.max(8, this.st.react.wake.r / 4);
    if (!last || Math.hypot(x - last.x, y - last.y) > gap) { PT.trail.push({ x, y, t: now }); if (PT.trail.length > 40) PT.trail.shift(); }
    PT.x = x; PT.y = y; PT.lastMove = now;
  }
  leave() { this.PT.inside = false; }
  /* every frame the window draws anyway (and every step): the envelope and the parallax ease, the trail ages */
  ease(dt, now) {
    const PT = this.PT, c = this.st.character, active = PT.inside && now - PT.lastMove < 3000, tau = 0.08 + 0.5 * c;
    PT.env += ((active ? 1 : 0) - PT.env) * (1 - Math.exp(-dt / (active ? tau : tau * 3)));
    const tp = 0.12 + 0.5 * c;
    PT.snx += (PT.nx - PT.snx) * (1 - Math.exp(-dt / tp)); PT.sny += (PT.ny - PT.sny) * (1 - Math.exp(-dt / tp));
    PT.trail = PT.trail.filter(p => now - p.t < 1600);
  }

  /* ── a step: the field, the nodes, the rows, the specks; dt seconds of ground time, now ms of awake time ── */
  step(dt, now) {
    const L = this, Fd = L.Fd;
    if (dt) L.advance(dt);
    stepField(Fd, L.st.band, L.CLK.field, !Fd.warm); Fd.warm = true;   // the first step of a field computes it whole
    L.lastP = L.params(now); L.nodes(L.lastP); L.rowsOf(0, L.rows); L.specks();
    return L.tile;
  }
  /* What the shader (material.sksl) is handed for the step just taken: its uniforms by name, and three small opaque
     images as RGBA bytes. The shader path calls stepField and params each step and this; it never calls nodes, rows or
     specks. Taken whole here, the hash window covers exactly the cells in view; the app keeps a wider window and makes
     it again only when the near layer has moved past its margin (MATERIAL.md §4). */
  shaderInputs() {
    const L = this, Fd = L.Fd, P = L.lastP, st = L.st, R = st.react, Q = L.Q;
    const field = new Uint8Array(Fd.fc * 2 * Fd.fr * 4);
    const fixed = (o, v) => { const n = Math.round((v + 2) * 4194304); field[o] = (n >>> 16) & 255; field[o + 1] = (n >>> 8) & 255; field[o + 2] = n & 255; field[o + 3] = 255; };
    for (let j = 0; j < Fd.fr; j++) for (let i = 0; i < Fd.fc; i++) { const k = j * Fd.fc + i, o = (j * Fd.fc * 2 + 2 * i) * 4; fixed(o, Fd.N[k]); fixed(o + 4, Fd.NF[k]); }
    const lut = new Uint8Array(LUT_L * LUT_M * 4);
    for (let i = 0; i < LUT_L * LUT_M; i++) { const c = L.LUT[i]; lut[4 * i] = c & 255; lut[4 * i + 1] = (c >>> 8) & 255; lut[4 * i + 2] = (c >>> 16) & 255; lut[4 * i + 3] = 255; }
    const nbx = (L.cols >> 1) + 2, nby = (L.rows >> 1) + 2, bx0 = L.nx >> 1, by0 = L.ny >> 1, hash = new Uint8Array(nbx * nby * 4);
    for (let j = 0; j < nby; j++) for (let i = 0; i < nbx; i++) {
      const n = Math.floor(ih(bx0 + i, by0 + j, 3) * 4194304) * 4 + (ih(bx0 + i, by0 + j, 4) < 0.5 ? 0 : 1) + 2 * (ih(bx0 + i, by0 + j, 5) < 0.5 ? 0 : 1), o = (j * nbx + i) * 4;
      hash[o] = (n >>> 16) & 255; hash[o + 1] = (n >>> 8) & 255; hash[o + 2] = n & 255; hash[o + 3] = 255; }
    const mxi = Math.floor(L.mx), myi = Math.floor(L.my), par = n => ((n % 2) + 2) % 2;
    const trail = []; for (let i = 0; i < 40; i++) { const p = P.trail[i]; trail.push(p ? p.x : 0, p ? p.y : 0, p ? p.w : 0); }
    const u = {
      uTile: [L.cols, L.rows], uPP: L.pp, uS: L.k / L.pp, uStep: 1 << L.sh, uHalf: 1 << (L.sh - 1), uWH: [L.W, L.H], uGrid: [Fd.fc, Fd.fr], uC4: [L.c4, L.r4],
      uBand: [Fd.sx, Fd.sy, Fd.s, Fd.w], uBs: Fd.Bs, uAmb: [WEATHER.grow, WEATHER.breath, WEATHER.bright, WEATHER.shear],
      uBreath: ((2 * Math.PI * P.t / 11) % (2 * Math.PI) + 2 * Math.PI) % (2 * Math.PI), uLook: [L.A, L.range, L.spark, st.intensity], uQ: Q, uK2: Q * Q / Math.PI,
      uSc: (LUT_L - 1) / (LUT_HI - LUT_LO), uRecede: L.recede, uHolds: (L.holds || []).length, uHold0: (L.holds || [])[0] || [0, 0, 0, 0], uHold1: (L.holds || [])[1] || [0, 0, 0, 0],
      uPtr: [P.x, P.y, P.env], uLight: R.light.on ? [R.light.s, R.light.r] : [0, 0], uWake: R.wake.on ? [R.wake.s, R.wake.r] : [0, 0],
      uTrailN: R.wake.on ? Math.min(40, P.trail.length) : 0, uTrail: trail,
      uScreen: [((L.fx - L.fy) % Q + Q) % Q, ((L.fx + L.fy) % Q + Q) % Q], uDots: [L.mx - mxi, L.my - myi, par(-mxi), par(-myi)],
      uSpeck: [L.nx & 1, L.ny & 1, 0, 0], uHashSize: [nbx, nby],
    };
    return { uniforms: u, field: { w: Fd.fc * 2, h: Fd.fr, bytes: field }, lut: { w: LUT_L, h: LUT_M, bytes: lut }, hash: { w: nbx, h: nby, bytes: hash } };
  }
  params(now) {
    const L = this, PT = L.PT, part = L.st.react.part, off = L.CLK.off.slice();
    if (part.on) for (let l = 0; l < 3; l++) { off[2 * l] += PT.snx * PART_DEPTH[l] * part.s * 1.6; off[2 * l + 1] += PT.sny * PART_DEPTH[l] * part.s * 1.6; }
    return { env: PT.env, x: PT.x, y: PT.y, t: L.CLK.t, off, trail: PT.trail.map(p => ({ x: p.x, y: p.y, w: Math.max(0, 1 - (now - p.t) / 1600) })) };
  }
  /* every colour and amount a pixel can take near each node (nodes 2^sh device pixels apart, about 16 pt) */
  nodes(P) {
    const L = this, { k, pp, nc, nr, sh, cF, fO, dO, mI, cS, dS, THRn, LEANn } = L, s = k / pp, hn = 1 << (sh - 1), R = L.st.react;
    const LT = L.LUT, LYt = L.LUTY, sc = (LUT_L - 1) / (LUT_HI - LUT_LO), top = LUT_L - 1, k2 = L.Q * L.Q / Math.PI, range = L.range;
    const env = P.env, px = P.x, py = P.y, live = env > 0.01, reach = live ? (R.light.on ? R.light.r : 0) : 0, reach2 = reach * reach;
    const tr = R.wake.on ? P.trail : [], wr = R.wake.r; let tx0 = 1e9, ty0 = 1e9, tx1 = -1e9, ty1 = -1e9;
    for (const p of tr) { if (p.x < tx0) tx0 = p.x; if (p.x > tx1) tx1 = p.x; if (p.y < ty0) ty0 = p.y; if (p.y > ty1) ty1 = p.y; }
    tx0 -= wr; ty0 -= wr; tx1 += wr; ty1 += wr;
    const at = (mi, dl) => { let li = ((dl - LUT_LO) * sc + 0.5) | 0; li = li < 0 ? 0 : li > top ? top : li; return mi + li; };
    const fall = (d2, r) => { if (r <= 0 || d2 >= r * r) return 0; const u = 1 - d2 / (r * r); return u * u; };
    let yLo = 1, yHi = 0, dMax = 0;
    for (let j = 0, q = 0; j < nr; j++) for (let i = 0; i < nc; i++, q++) {
      const x = Math.min(L.W, ((i << sh) + hn) / s), y = Math.min(L.H, ((j << sh) + hn) / s); sample(L.Fd, x, y);
      const c4 = clamp((x / 4) | 0, 0, L.c4 - 1), r4 = clamp((y / 4) | 0, 0, L.r4 - 1), g = 1 - Math.max(L.CH[r4 * L.c4 + c4], L.recede);
      const dx = x - px, dy = y - py, d2 = dx * dx + dy * dy, near = live && d2 < reach2;
      let dark = 0.42 - 0.7 * SNC + (WEATHER.grow * SB + WEATHER.breath * Math.sin(2 * Math.PI * P.t / 11 + 4 * SNC));
      if (near && R.light.on) dark -= R.light.s * 0.3 * fall(d2, R.light.r) * env;
      if (tr.length && x > tx0 && x < tx1 && y > ty0 && y < ty1) { let w = 0; for (const p of tr) { const ex = x - p.x, ey = y - p.y; w += fall(ex * ex + ey * ey, wr) * p.w; } dark -= R.wake.s * 0.45 * Math.min(1, w); }
      THRn[q] = clamp(dark, 0.03, 0.8) * k2;                          // a cluster's area in pixels², under which a pixel is in it
      LEANn[q] = 0; LEANn[q] += WEATHER.shear * SB * L.Q * 0.3;        // the band leans the screen as it crosses
      const M = clamp(0.5 + 0.9 * SN + 0.45 * SB, 0, 1);              // the mix, ink A (0) to ink B (1)
      const mi = (((clamp(M, 0, 1) * (LUT_M - 1)) + 0.5) | 0); mI[q] = Math.min(mi, LUT_M - 1) * LUT_L;
      const dot = (L.A * (0.7 * SN + 0.75 * SB * WEATHER.bright) + 0.024) * g, spk = L.spark * g;
      let sd = (0.01 + 0.06 * SB + 0.025 * Math.max(0, SNF - 0.1)) * (0.5 + 0.9 * L.st.intensity) * 0.8 * g;   // a speck's chance
      if (near && R.light.on) sd *= 1 + 4 * R.light.s * fall(d2, R.light.r) * env;
      dS[q] = sd; if (sd > dMax) dMax = sd;
      for (let kk = 0; kk < 2; kk++) {                                 // kk 0: inside a cluster; 1: the ground between
        const fo = (kk ? 0 : -0.055) * range * g, b = q * 2 + kk; fO[b] = fo; dO[b] = 0.41 * fo + 0.59 * dot;
        let a = at(mI[q], fo); cF[b] = LT[a]; if (LYt[a] < yLo) yLo = LYt[a]; if (LYt[a] > yHi) yHi = LYt[a];
        a = at(mI[q], dO[b]); if (LYt[a] > yHi) yHi = LYt[a];
        for (let lvl = 0; lvl < 3; lvl++) { a = at(mI[q], (1 - SPK[lvl]) * fo + SPK[lvl] * spk); cS[b * 3 + lvl] = LT[a]; if (LYt[a] > yHi) yHi = LYt[a]; }
      }
    }
    L.uLo = yLo; L.uHi = yHi; L.dMax = dMax;                          // the luminance this step can draw anywhere: the band
    const qz = Math.pow(2, -4 * L.st.character), qn = v => Math.round(v / qz) * qz;   // a sixteenth of a pixel at character 1
    L.fx = qn(P.off[0] * s) + BIAS; L.fy = qn(P.off[1] * s) + BIAS; L.mx = qn(P.off[2] * s); L.my = qn(P.off[3] * s);
    L.nx = Math.round(P.off[4] * s) + BIAS; L.ny = Math.round(P.off[5] * s) + BIAS; L.sCur = s;
  }
  /* the far layer (clusters on a 45° screen of pitch Q) and Drift's dots (one pixel in each 2 × 2, shared by area) */
  rowsOf(r0, r1) {
    const L = this, { cols, nc, sh, cF, fO, dO, mI, lv, THRn, LEANn, THR, LEAN, fx, fy } = L, d = L.tile, hn = 1 << (sh - 1), Q = L.Q, h = Q / 2 - 0.5;
    const LT = L.LUT, sc = (LUT_L - 1) / (LUT_HI - LUT_LO), top = LUT_L - 1;
    const mxi = Math.floor(L.mx), myi = Math.floor(L.my), fxm = L.mx - mxi, fym = L.my - myi;
    for (let v = r0; v < r1; v++) {
      const j = (v + hn) >> sh, r0n = j * nc, yy = v + fy, w0 = v * cols;
      for (let i = 0; i < nc; i++) { THR[i] = THRn[r0n + i]; LEAN[i] = LEANn[r0n + i]; }
      let a = ((fx - yy) % Q + Q) % Q, c = ((fx + yy) % Q + Q) % Q;
      const py = (v - myi) & 1, wy = py === 0 ? 1 - fym : fym;
      for (let u = 0; u < cols; u++) {
        const n = (u + hn) >> sh, la = a + LEAN[n], da = (la >= Q ? la - Q : la < 0 ? la + Q : la) - h, dc = c - h;
        const kk = da * da + dc * dc < THR[n] ? 0 : 1, q = r0n + n, b = q * 2 + kk; lv[w0 + u] = kk;
        const px_ = (u - mxi) & 1, w = (px_ === 0 ? 1 - fxm : fxm) * wy;
        if (w <= 0.02) d[w0 + u] = cF[b];
        else { const dl = fO[b] + (dO[b] - fO[b]) * w; let li = ((dl - LUT_LO) * sc + 0.5) | 0; li = li < 0 ? 0 : li > top ? top : li; d[w0 + u] = LT[mI[q] + li]; }
        a += 1; if (a >= Q) a -= Q; c += 1; if (c >= Q) c -= Q;
      }
    }
  }
  /* Drift's specks, in front: at most one in each 2 × 2 cell, at one of three strengths by how far its chance is passed */
  specks() {
    const L = this, { cols, rows, nc, sh, cS, dS, lv, nx, ny } = L, d = L.tile, hn = 1 << (sh - 1);
    const bx0 = nx >> 1, by0 = ny >> 1, ox = nx & 1, oy = ny & 1, nbx = (cols >> 1) + 2, nby = (rows >> 1) + 2, dMax = L.dMax;
    for (let j = 0; j < nby; j++) { const vc = clamp(j * 2 - oy, 0, rows - 1), qr = ((vc + hn) >> sh) * nc;
      for (let i = 0; i < nbx; i++) {
        const hh = ih(bx0 + i, by0 + j, 3); if (hh >= dMax || hh >= dS[qr + ((clamp(i * 2 - ox, 0, cols - 1) + hn) >> sh)] * 1.25) continue;
        const u = i * 2 + (ih(bx0 + i, by0 + j, 4) < 0.5 ? 0 : 1) - ox, v = j * 2 + (ih(bx0 + i, by0 + j, 5) < 0.5 ? 0 : 1) - oy;
        if (u < 0 || v < 0 || u >= cols || v >= rows) continue;
        const q = ((v + hn) >> sh) * nc + ((u + hn) >> sh);
        if (hh < dS[q]) { const f = (dS[q] - hh) / 0.008; d[v * cols + u] = cS[(q * 2 + lv[v * cols + u]) * 3 + (f < 0.4 ? 0 : f < 0.75 ? 1 : 2)]; }
      } }
  }

  /* ── the contrast proof's band: the luminance the ground can draw anywhere, every reaction at full strength ── */
  band(times = [0, 23, 61], at = null) {
    const L = this, keep = { CLK: JSON.parse(JSON.stringify(L.CLK)), PT: JSON.parse(JSON.stringify(L.PT)), phase: L.Fd.phase, warm: L.Fd.warm };
    const P = L.params(0); P.env = 1; P.x = at ? at.x : L.W / 2; P.y = at ? at.y : L.H / 2;
    P.trail = []; for (let i = 0; i < 40; i++) P.trail.push({ x: P.x - 200 + i * 10, y: P.y, w: 1 });
    let lo = 1, hi = 0; const F2 = makeField(L.W, L.H), Fd = L.Fd; L.Fd = F2;
    for (const dt of times) { stepField(F2, L.st.band, L.CLK.field + dt, true); P.t = L.CLK.t + dt; L.nodes(P); lo = Math.min(lo, L.uLo); hi = Math.max(hi, L.uHi); }
    L.Fd = Fd; L.CLK = keep.CLK; L.PT = keep.PT;
    return [lo, hi];
  }
}
const contrast = (y1, y2) => (Math.max(y1, y2) + 0.05) / (Math.min(y1, y2) + 0.05);
/* ink and quiet over a band of luminance: ink is white or black, quiet is ink at `quiet` blended with the ground's bytes */
function proof(lo, hi, ink, quiet) {
  const inkY = ink === "light" ? 1 : 0, inkB = ink === "light" ? 255 : 0; let ci = 99, cq = 99;
  for (const gy of [lo, hi]) { const gb = ENC[gy <= 0 ? 0 : gy >= 1 ? 4095 : (gy * 4095) | 0];
    ci = Math.min(ci, contrast(inkY, gy)); cq = Math.min(cq, contrast(DEC[Math.round(quiet * inkB + (1 - quiet) * gb)], gy)); }
  return { ink: ci, quiet: cq };
}
const fnv = u32 => { let h = 0x811c9dc5 | 0; const b = new Uint8Array(u32.buffer, u32.byteOffset, u32.byteLength); for (let i = 0; i < b.length; i++) { h ^= b[i]; h = Math.imul(h, 16777619); } return (h >>> 0).toString(16).padStart(8, "0"); };

const M = { KAI, WEATHER, SPEED0, HEAD0, WANDER_P, PART_DEPTH, STEPS, LUT_M, LUT_L, LUT_LO, LUT_HI, ENC, DEC, PERM, GX, GY, Ground, makeField, stepField, sample, perlin, n3, ih, proof, contrast, fnv };
if (typeof module !== "undefined" && module.exports) module.exports = M; else root.Material = M;
})(typeof globalThis !== "undefined" ? globalThis : this);
