// The shader path's inputs, as goldens (docs/neue-ui/MATERIAL.md §4.3, §9): at seven steps of every golden case, what
// material.js's Ground.shaderInputs() hands material.sksl — every uniform's value exactly, and an FNV-1a hash of each of
// its three images' bytes — written to docs/neue-ui/material/golden/shader-inputs.json. The app's MaterialShaderInputs
// (core) is held to it by MaterialShaderInputsTest.   node tools/neue-ui-material/shader-golden.js
const path = require("path"), fs = require("fs");
const M = require(path.join(__dirname, "material.js"));
const OUT = path.join(__dirname, "../../docs/neue-ui/material/golden");
const cases = JSON.parse(fs.readFileSync(path.join(OUT, "cases.json"))).cases;
const AT = [0, 12, 24, 36, 48, 60, 80];
const items = [];
for (const c of cases) {
  const g = new M.Ground({ W: c.W, H: c.H, k: c.k, hold: c.hold || [], recede: !!c.recede });
  const take = i => {
    const s = g.shaderInputs();
    items.push({ case: c.name, step: i, uniforms: s.uniforms, field: [s.field.w, s.field.h, M.fnv(s.field.bytes)],
      lut: [s.lut.w, s.lut.h, M.fnv(s.lut.bytes)], hash: [s.hash.w, s.hash.h, M.fnv(s.hash.bytes)] });
  };
  g.step(0, 0); if (AT.includes(0)) take(0);
  c.inputs.forEach((e, i) => {
    if (e.ptr) g.pointer(e.ptr.x, e.ptr.y, true, e.ptr.nx, e.ptr.ny, e.now);
    if (e.leave) g.leave();
    g.ease(1 / 15, e.now); g.step(e.dt, e.now);
    if (AT.includes(i + 1)) take(i + 1);
  });
}
fs.writeFileSync(path.join(OUT, "shader-inputs.json"), JSON.stringify({ about: "material.js's shaderInputs() at steps " + AT.join(", ") + " of each golden case: uniforms exactly, and each image as [w, h, FNV-1a of its RGBA bytes]", items }, null, 1));
console.log(`shader inputs: ${items.length} steps written`);
