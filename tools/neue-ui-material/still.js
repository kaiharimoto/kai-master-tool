// One still of kai's Material as round five's page draws it (material.js, proved identical to the page by golden.js): the
// first step, time 0, no pointer, for a window of W × H points at k device pixels a point. Written as a PNG of the tile, to
// lay beside the app's own ground at the same moment (the studio's `--look=material --material-motion=false`).
//   node tools/neue-ui-material/still.js 1920 1080 1 out.png
const path = require("path"), fs = require("fs"), zlib = require("zlib");
const Material = require(path.join(__dirname, "material.js"));
const [W, H, k, out] = [Number(process.argv[2] || 1920), Number(process.argv[3] || 1080), Number(process.argv[4] || 1), process.argv[5] || "still.png"];
const g = new Material.Ground({ W, H, k });
const tile = g.step(0, 0);
const cols = g.cols, rows = g.rows;
const raw = Buffer.alloc((cols * 3 + 1) * rows);
for (let y = 0, o = 0; y < rows; y++) { raw[o++] = 0; for (let x = 0; x < cols; x++) { const v = tile[y * cols + x]; raw[o++] = v & 255; raw[o++] = (v >>> 8) & 255; raw[o++] = (v >>> 16) & 255; } }
const crcT = []; for (let n = 0; n < 256; n++) { let c = n; for (let i = 0; i < 8; i++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; crcT[n] = c >>> 0; }
const crc = b => { let c = 0xffffffff; for (const x of b) c = crcT[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
const chunk = (t, d) => { const l = Buffer.alloc(4); l.writeUInt32BE(d.length); const td = Buffer.concat([Buffer.from(t), d]); const c = Buffer.alloc(4); c.writeUInt32BE(crc(td)); return Buffer.concat([l, td, c]); };
const ih = Buffer.alloc(13); ih.writeUInt32BE(cols, 0); ih.writeUInt32BE(rows, 4); ih[8] = 8; ih[9] = 2;
fs.writeFileSync(out, Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ih), chunk("IDAT", zlib.deflateSync(raw, { level: 9 })), chunk("IEND", Buffer.alloc(0))]));
console.log(`still: ${cols} × ${rows} tile pixels (pixel ${g.pp} device px), hash ${Material.fnv(tile)}, written to ${out}`);
