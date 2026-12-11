#!/usr/bin/env node
// Assemble the Firefox and Chrome extensions from src/ and zip them.
// Output: dist/{firefox,chrome}/ (load these unpacked) and dist/downloadfast-<browser>-<version>.zip
// Needs only Node (18+); no packages.

const fs = require("node:fs");
const path = require("node:path");
const zlib = require("node:zlib");

const root = __dirname;
const src = path.join(root, "src");
const dist = path.join(root, "dist");

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc32(buf) {
  let c = 0xffffffff;
  for (const b of buf) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** A minimal ZIP writer (deflate, no extras): enough for browser stores. */
function zip(files) {
  const parts = [];
  const central = [];
  let offset = 0;
  // A fixed timestamp keeps builds reproducible: 2026-01-01 00:00.
  const time = 0;
  const date = ((2026 - 1980) << 9) | (1 << 5) | 1;
  for (const { name, data } of files) {
    const nameBuf = Buffer.from(name, "utf8");
    const deflated = zlib.deflateRawSync(data, { level: 9 });
    const crc = crc32(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6); // UTF-8 names
    local.writeUInt16LE(8, 8);
    local.writeUInt16LE(time, 10);
    local.writeUInt16LE(date, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(deflated.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(nameBuf.length, 26);
    local.writeUInt16LE(0, 28);
    parts.push(local, nameBuf, deflated);

    const cen = Buffer.alloc(46);
    cen.writeUInt32LE(0x02014b50, 0);
    cen.writeUInt16LE(20, 4);
    cen.writeUInt16LE(20, 6);
    cen.writeUInt16LE(0x0800, 8);
    cen.writeUInt16LE(8, 10);
    cen.writeUInt16LE(time, 12);
    cen.writeUInt16LE(date, 14);
    cen.writeUInt32LE(crc, 16);
    cen.writeUInt32LE(deflated.length, 20);
    cen.writeUInt32LE(data.length, 24);
    cen.writeUInt16LE(nameBuf.length, 28);
    cen.writeUInt32LE(offset, 42);
    central.push(cen, nameBuf);
    offset += local.length + nameBuf.length + deflated.length;
  }
  const centralBuf = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(centralBuf.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, centralBuf, end]);
}

function listFiles(dir, base = dir) {
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .flatMap((e) => (e.isDirectory() ? listFiles(path.join(dir, e.name), base) : [path.relative(base, path.join(dir, e.name))]))
    .map((p) => p.split(path.sep).join("/"))
    .sort();
}

fs.rmSync(dist, { recursive: true, force: true });
for (const browser of ["firefox", "chrome"]) {
  const manifest = fs.readFileSync(path.join(root, `manifest.${browser}.json`));
  const version = JSON.parse(manifest).version;
  const out = path.join(dist, browser);
  const files = [{ name: "manifest.json", data: manifest }];
  for (const rel of listFiles(src)) {
    files.push({ name: rel, data: fs.readFileSync(path.join(src, rel)) });
  }
  for (const f of files) {
    fs.mkdirSync(path.dirname(path.join(out, f.name)), { recursive: true });
    fs.writeFileSync(path.join(out, f.name), f.data);
  }
  const zipPath = path.join(dist, `downloadfast-${browser}-${version}.zip`);
  fs.writeFileSync(zipPath, zip(files));
  console.log(`${path.relative(process.cwd(), zipPath)}  (${files.length} files)`);
}

// Store uploads. The Chrome Web Store and Edge Add-ons refuse a manifest with a
// "key" (the store assigns the ID), so the store copy leaves it out. Firefox's
// copy is the same as above; addons.mozilla.org signs it.
const storeDir = path.join(dist, "store");
fs.mkdirSync(storeDir, { recursive: true });
for (const [browser, stores] of [["chrome", ["chrome-web-store", "edge-addons"]], ["firefox", ["firefox-addons"]]]) {
  const manifest = JSON.parse(fs.readFileSync(path.join(root, `manifest.${browser}.json`), "utf8"));
  delete manifest.key;
  const files = [{ name: "manifest.json", data: Buffer.from(JSON.stringify(manifest, null, 2) + "\n") }];
  for (const rel of listFiles(src)) {
    files.push({ name: rel, data: fs.readFileSync(path.join(src, rel)) });
  }
  for (const store of stores) {
    const zipPath = path.join(storeDir, `downloadfast-${store}-${manifest.version}.zip`);
    fs.writeFileSync(zipPath, zip(files));
    console.log(`${path.relative(process.cwd(), zipPath)}  (${files.length} files)`);
  }
}
