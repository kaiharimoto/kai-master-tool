// Material's same-pixels proof and goldens.
//  1. In Chromium, round five's page (kai's state set through materialState) and material.js are driven through the same
//     steps: a still start, the pointer arriving, crossing, resting and leaving; a menu held; a dialog. The tile they write
//     must be identical, word for word, at every step. This proves material.js is the page kai chose from.
//  2. In Node, material.js writes docs/neue-ui/material/golden/: each case's inputs step by step, each step's tile hash
//     (FNV-1a over its bytes), the final tile as a PNG, and kai's colour table. The app's port must reproduce every hash.
//   node tools/neue-ui-material/golden.js            (both)       node tools/neue-ui-material/golden.js --write   (2 only)
const path = require("path"), fs = require("fs"), zlib = require("zlib");
const ROOT = path.resolve(__dirname, "../..");
const MAT = path.join(__dirname, "material.js");
const OUT = path.join(ROOT, "docs/neue-ui/material/golden");
const Material = require(MAT);
const { Ground, KAI, STEPS, fnv } = Material;

/* the pointer's path, the same for every case: still for 10 steps, then in and across, resting, then out */
function inputs(n, W, H, rate = 1) {
  const out = []; let now = 0;
  for (let i = 0; i < n; i++) {
    now += 1000 / STEPS; const e = { i, now: +now.toFixed(6), dt: KAI.speed * rate / STEPS };
    if (i >= 10 && i < 50) { const u = (i - 10) / 40; e.ptr = { x: W * (0.15 + 0.7 * u), y: H * (0.5 + 0.25 * Math.sin(u * 6)), inside: true }; e.ptr.nx = e.ptr.x / W * 2 - 1; e.ptr.ny = e.ptr.y / H * 2 - 1; }
    else if (i >= 50 && i < 70) { e.ptr = null; }                       // resting inside: no move events
    else if (i === 70) e.leave = true;
    out.push(e);
  }
  return out;
}
function run(g, seq) {
  const hashes = [fnv(g.step(0, 0))];
  for (const e of seq) {
    if (e.ptr) g.pointer(e.ptr.x, e.ptr.y, true, e.ptr.nx, e.ptr.ny, e.now);
    if (e.leave) g.leave();
    g.ease(1 / STEPS, e.now);
    hashes.push(fnv(g.step(e.dt, e.now)));
  }
  return hashes;
}
const CASES = [
  { name: "desk-640x360-k1", W: 640, H: 360, k: 1, steps: 90 },
  { name: "desk-640x360-k1.5", W: 640, H: 360, k: 1.5, steps: 90 },
  { name: "phone-412x916-k2.625", W: 412, H: 916, k: 2.625, steps: 60 },
  { name: "menu-held", W: 640, H: 360, k: 1, steps: 30, hold: [{ x: 400, y: 40, w: 200, h: 180 }] },
  { name: "dialog-recede", W: 640, H: 360, k: 1, steps: 30, recede: true },
];

function png(file, cols, rows, u32) {
  const raw = Buffer.alloc((cols * 3 + 1) * rows);
  for (let y = 0, o = 0; y < rows; y++) { raw[o++] = 0; for (let x = 0; x < cols; x++) { const v = u32[y * cols + x]; raw[o++] = v & 255; raw[o++] = (v >>> 8) & 255; raw[o++] = (v >>> 16) & 255; } }
  const crcT = []; for (let n = 0; n < 256; n++) { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; crcT[n] = c >>> 0; }
  const crc = b => { let c = 0xffffffff; for (const x of b) c = crcT[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
  const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]); };
  const ih = Buffer.alloc(13); ih.writeUInt32BE(cols, 0); ih.writeUInt32BE(rows, 4); ih[8] = 8; ih[9] = 2;
  fs.writeFileSync(file, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ih), chunk("IDAT", zlib.deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]));
}

function write() {
  fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(OUT)) fs.unlinkSync(path.join(OUT, f));
  const index = { about: "Material's goldens, from tools/neue-ui-material/material.js (kai's round-five state). For each case: build a Ground of W × H points at k device pixels a point (canvas Math.round(W·k) × Math.round(H·k)), take one step of dt 0 at now 0, then for each input: pointer (if any), leave (if set), ease(1/15, now), step(dt, now). hashes[0] is the first step's tile, hashes[i+1] the tile after input i. A hash is FNV-1a 32 over the tile's bytes, each pixel little-endian R, G, B, 255.", settings: KAI, cases: [] };
  for (const c of CASES) {
    const g = new Ground({ W: c.W, H: c.H, k: c.k, hold: c.hold || [], recede: !!c.recede }), seq = inputs(c.steps, c.W, c.H, c.recede ? 0.4 : 1);
    const hashes = run(g, seq);
    png(path.join(OUT, `${c.name}.png`), g.cols, g.rows, g.tile);
    index.cases.push({ ...c, tile: [g.cols, g.rows], pp: g.pp, sh: g.sh, inputs: seq, hashes });
  }
  const g = new Ground({ W: 640, H: 360, k: 1 }), d = new Ground({ W: 640, H: 360, k: 1, recede: true });
  index.lut = { rows: "48 mixes, ink A to ink B", cols: "160 lightness offsets, -0.14 to +0.18 from the ground", hash: fnv(g.LUT), recedeHash: fnv(d.LUT) };
  index.tables = { enc: fnv(new Uint32Array(Uint8Array.from(Material.ENC).buffer)), perm: fnv(new Uint32Array(Uint8Array.from(Material.PERM).buffer)) };
  // the proof: 1920 × 1080 at k 1, the field at 25 moments over 120 s, the pointer at nine places, every reaction at full strength
  const G = new Ground({ W: 1920, H: 1080, k: 1 }); G.step(0, 0); let lo = 1, hi = 0; const times = []; for (let t = 0; t <= 120; t += 5) times.push(t);
  for (const x of [0.1, 0.5, 0.9]) for (const y of [0.1, 0.5, 0.9]) { const [l, h] = G.band(times, { x: x * 1920, y: y * 1080 }); lo = Math.min(lo, l); hi = Math.max(hi, h); }
  index.proof = { sweep: "1920 × 1080, k 1; field moments 0…120 s every 5 s; pointer at 10/50/90 % each way, envelope 1, a full trail", band: [lo, hi], ink: G.ink, ...Material.proof(lo, hi, G.ink, KAI.quiet) };
  fs.writeFileSync(path.join(OUT, "cases.json"), JSON.stringify(index, null, 1));
  fs.writeFileSync(path.join(OUT, "lut.json"), JSON.stringify({ about: "kai's colour table: LUT[mix * 160 + lightness], packed little-endian RGBA as unsigned 32-bit", lut: Array.from(g.LUT), recede: Array.from(d.LUT) }));
  console.log(`goldens: ${CASES.length} cases in ${path.relative(ROOT, OUT)}; proof ink ${index.proof.ink.toFixed(2)} : 1, quiet ${index.proof.quiet.toFixed(2)} : 1`);
}

async function same() {
  const { chromium } = require("playwright");
  const b = await chromium.launch(); const pg = await b.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 }); const errors = [];
  pg.on("pageerror", e => errors.push(String(e)));
  await pg.goto("file://" + path.join(ROOT, "docs/neue-ui/material/round-5.html")); await pg.waitForTimeout(1200);
  await pg.evaluate(k => materialState.set(k), KAI); await pg.waitForTimeout(400);
  await pg.addScriptTag({ path: MAT });
  const res = await pg.evaluate(([seqDesk]) => {
    const real = performance.now.bind(performance); let fake = 0; performance.now = () => fake; S.frozenByHand = true;
    const out = [];
    try {
      for (const mode of ["none", "menu", "dialog"]) {
        S.over = mode; CLK.t = 0; CLK.field = 0; CLK.off = [0, 0, 0, 0, 0, 0];
        Object.assign(PT, { x: -1e4, y: -1e4, nx: 0, ny: 0, snx: 0, sny: 0, env: 0, inside: false, lastMove: -1e9, trail: [], ripples: [] });
        fake = 0; layout();                                          // the page's own build: a lane, a field, one full step
        const g = new Material.Ground({ W: L.W, H: L.H, k: L.k, cw: L.cw, ch: L.ch, hold: mode === "menu" && holdRect ? [holdRect] : [], recede: mode === "dialog" });
        g.step(0, 0);
        let first = -1; const n = mode === "none" ? seqDesk.length : 30, rate = mode === "dialog" ? 0.4 : 1;
        const cmp = i => { const a = L.tile32, bb = g.tile; if (a.length !== bb.length) return "size"; for (let p = 0; p < a.length; p++) if (a[p] !== bb[p]) return p; return -1; };
        let r = cmp(-1); if (r !== -1 && first < 0) first = 0;
        for (let i = 0; i < n; i++) {
          const e = seqDesk[i]; fake = e.now;
          if (e.ptr) { const x = e.ptr.x * L.W / 640, y = e.ptr.y * L.H / 360; pointerAt({ x, y, in: true, nx: e.ptr.nx, ny: e.ptr.ny }, fake); g.pointer(x, y, true, e.ptr.nx, e.ptr.ny, fake); }
          if (e.leave) { PT.inside = false; g.leave(); }
          pointerTick(1 / 15, fake); g.ease(1 / 15, fake);
          const dt = S.speed * rate / 15; fullStep(dt); g.step(dt, fake);
          r = cmp(i); if (r !== -1 && first < 0) first = i + 1;
        }
        out.push({ mode, tile: [L.cols, L.rows], k: +L.k.toFixed(4), pp: L.pp, steps: n + 1, firstDifference: first, envMax: 1 });
      }
    } finally { performance.now = real; S.frozenByHand = false; S.over = "none"; }
    return out;
  }, [inputs(90, 640, 360)]);
  for (const r of res) console.log(`page vs material.js, ${r.mode.padEnd(6)} tile ${r.tile.join("×")} (k ${r.k}, pixel ${r.pp} device px): ${r.firstDifference < 0 ? `identical at all ${r.steps} steps` : `FIRST DIFFERENCE at step ${r.firstDifference}`}`);
  console.log(errors.length ? "ERRORS\n" + errors.join("\n") : "no page errors");
  await b.close();
  return res.every(r => r.firstDifference < 0) && !errors.length;
}

(async () => {
  if (!process.argv.includes("--write")) { const ok = await same(); if (!ok) { console.log("material.js does not draw the page's pixels: goldens not written"); process.exit(1); } }
  write();
})();
