
import zlib from 'node:zlib';
import fs from 'node:fs';
const size = 1024;
const rgba = Buffer.alloc(size * size * 4);
function crc32(buf) {
  let c = ~0;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xEDB88320 & -(c & 1));
  }
  return ~c >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}
for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
  const i = (y * size + x) * 4;
  const r = 220; // rounded rect corner radius
  const dx = Math.max(r - x, 0, x - (size - 1 - r));
  const dy = Math.max(r - y, 0, y - (size - 1 - r));
  const dist = Math.hypot(dx, dy);
  if (dist > r) { rgba[i+3] = 0; continue; }
  const t = (x + y) / (2 * size);
  // violet -> indigo gradient
  let cr = 124 + Math.round((99 - 124) * t);
  let cg = 92 + Math.round((102 - 92) * t);
  let cb = 255 + Math.round((241 - 255) * t);
  // two overlapping white rounded bars forming an X-like mark
  const nx = (x - size / 2) / size, ny = (y - size / 2) / size;
  const diag1 = Math.abs(nx - ny) < 0.055 && Math.abs(nx) < 0.27;
  const diag2 = Math.abs(nx + ny) < 0.055 && Math.abs(nx) < 0.27;
  const glass = Math.hypot(nx, ny) < 0.36;
  if (diag1 || diag2) { cr = 255; cg = 255; cb = 255; }
  else if (glass) { cr = Math.round(cr + (255 - cr) * 0.16); cg = Math.round(cg + (255 - cg) * 0.16); cb = Math.round(cb + (255 - cb) * 0.16); }
  rgba[i] = cr; rgba[i+1] = cg; rgba[i+2] = cb; rgba[i+3] = 255;
}
const raw = Buffer.alloc((size * 4 + 1) * size);
for (let y = 0; y < size; y++) {
  raw[y * (size * 4 + 1)] = 0;
  rgba.copy(raw, y * (size * 4 + 1) + 1, y * size * 4, (y + 1) * size * 4);
}
const ihdr = Buffer.alloc(13);
ihdr.writeUInt32BE(size, 0); ihdr.writeUInt32BE(size, 4);
ihdr[8] = 8; ihdr[9] = 6; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
const png = Buffer.concat([
  Buffer.from([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
  chunk('IHDR', ihdr),
  chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
  chunk('IEND', Buffer.alloc(0)),
]);
fs.writeFileSync('app-icon.png', png);
console.log('app-icon.png', png.length);
