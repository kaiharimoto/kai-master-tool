// For shader-parity.py: replays golden cases with material.js and prints, at chosen steps, the shader's inputs and the
// CPU path's tile, as JSON (bytes in base64). node tools/neue-ui-material/shader-inputs.js > inputs.json
const path = require("path"), fs = require("fs");
const M = require(path.join(__dirname, "material.js"));
const cases = JSON.parse(fs.readFileSync(path.join(__dirname, "../../docs/neue-ui/material/golden/cases.json"))).cases;
const AT = [0, 12, 24, 36, 48, 60, 80];
const b64 = u8 => Buffer.from(u8.buffer, u8.byteOffset, u8.byteLength).toString("base64");
const out = [];
for (const c of cases) {
  const g = new M.Ground({ W: c.W, H: c.H, k: c.k, hold: c.hold || [], recede: !!c.recede });
  const take = (i) => { const s = g.shaderInputs(); out.push({ case: c.name, step: i, uniforms: s.uniforms, field: { ...s.field, bytes: b64(s.field.bytes) }, lut: { ...s.lut, bytes: b64(s.lut.bytes) },
    hash: { ...s.hash, bytes: b64(s.hash.bytes) }, tile: { w: g.cols, h: g.rows, bytes: b64(new Uint8Array(g.tile.buffer)) } }); };
  g.step(0, 0); if (AT.includes(0)) take(0);
  c.inputs.forEach((e, i) => {
    if (e.ptr) g.pointer(e.ptr.x, e.ptr.y, true, e.ptr.nx, e.ptr.ny, e.now);
    if (e.leave) g.leave();
    g.ease(1 / 15, e.now); g.step(e.dt, e.now);
    if (AT.includes(i + 1)) take(i + 1);
  });
}
process.stdout.write(JSON.stringify(out));
