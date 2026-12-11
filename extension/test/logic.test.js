// Run with: node --test extension/test
const test = require("node:test");
const assert = require("node:assert/strict");
const L = require("../src/logic.js");

const MB = 1024 * 1024;
const on = { takeover: true, minSizeMB: 10, skipSites: "" };
const item = (o) => Object.assign({ id: 1, url: "https://cdn.example.com/big.iso", state: "in_progress", totalBytes: 50 * MB }, o);

test("takeover is on by default, for every web download", () => {
  assert.equal(L.DEFAULT_SETTINGS.takeover, true);
  assert.equal(L.DEFAULT_SETTINGS.minSizeMB, 0);
  assert.equal(L.shouldTakeOver(item(), {}, "me"), true);
  assert.equal(L.shouldTakeOver(item({ totalBytes: 1 }), {}, "me"), true);
  // Size unknown: with no minimum there is nothing to wait for.
  assert.equal(L.shouldTakeOver(item({ totalBytes: 0 }), {}, "me"), true);
  assert.equal(L.shouldTakeOver(item({ url: "blob:https://x/1" }), {}, "me"), false);
  assert.equal(L.shouldTakeOver(item({ incognito: true }), {}, "me"), false);
  assert.equal(L.shouldTakeOver(item(), { takeover: false }, "me"), false);
});

test("takes over large web downloads only", () => {
  assert.equal(L.shouldTakeOver(item(), on, "me"), true);
  assert.equal(L.shouldTakeOver(item({ totalBytes: 9 * MB }), on, "me"), false);
  assert.equal(L.shouldTakeOver(item({ totalBytes: 10 * MB }), on, "me"), true);
  assert.equal(L.shouldTakeOver(item({ totalBytes: 0 }), on, "me"), "unknown");
  assert.equal(L.shouldTakeOver(item({ totalBytes: -1, fileSize: 20 * MB }), on, "me"), true);
  assert.equal(L.shouldTakeOver(item({ url: "blob:https://x/1" }), on, "me"), false);
  assert.equal(L.shouldTakeOver(item({ url: "data:text/plain,hi" }), on, "me"), false);
  assert.equal(L.shouldTakeOver(item({ url: "ftp://x/y.iso" }), on, "me"), false);
  assert.equal(L.shouldTakeOver(item({ finalUrl: "https://mirror.example.org/big.iso" }), on, "me"), true);
});

test("never takes back its own hand-back, private windows or finished items", () => {
  assert.equal(L.shouldTakeOver(item({ byExtensionId: "me" }), on, "me"), false);
  assert.equal(L.shouldTakeOver(item({ byExtensionId: "other" }), on, "me"), true);
  assert.equal(L.shouldTakeOver(item({ incognito: true }), on, "me"), false);
  assert.equal(L.shouldTakeOver(item({ state: "complete" }), on, "me"), false);
});

test("skipped sites stay in the browser", () => {
  const s = { ...on, skipSites: "intranet.local\n*.example.com, https://files.example.org/path" };
  assert.equal(L.shouldTakeOver(item(), s, "me"), false, "subdomain of example.com");
  assert.equal(L.shouldTakeOver(item({ url: "https://files.example.org/a.zip" }), s, "me"), false);
  assert.equal(L.shouldTakeOver(item({ url: "https://notexample.com/a.zip" }), s, "me"), true);
});

test("settings are cleaned up", () => {
  assert.deepEqual(L.normaliseSettings({ takeover: "yes", minSizeMB: "abc" }), { takeover: false, minSizeMB: 0, skipSites: "" });
  assert.equal(L.normaliseSettings({ minSizeMB: "0" }).minSizeMB, 0);
  assert.equal(L.normaliseSettings({ minSizeMB: -5 }).minSizeMB, 0);
});

test("menu clicks pick the link, then the media source", () => {
  assert.equal(L.menuTarget({ linkUrl: "https://a/b.zip", srcUrl: "https://a/v.mp4" }), "https://a/b.zip");
  assert.equal(L.menuTarget({ srcUrl: "https://a/v.mp4" }), "https://a/v.mp4");
  assert.equal(L.menuTarget({ linkUrl: "javascript:void(0)" }), null);
  assert.equal(L.menuTarget({ srcUrl: "blob:https://a/1" }), null);
  assert.equal(L.menuTarget({}), null);
});

test("file names and replies", () => {
  assert.equal(L.baseName("C:\\Users\\me\\Downloads\\a b.iso"), "a b.iso");
  assert.equal(L.baseName("/home/me/Downloads/x.tar.gz"), "x.tar.gz");
  assert.equal(L.baseName(undefined), "");
  assert.equal(L.describeReply({ ok: true, id: 3 }).ok, true);
  assert.match(L.describeReply({ ok: false, unreachable: true }).text, /setup-browser/);
  assert.equal(L.describeReply({ ok: false, error: "only http and https links are supported" }).text, "only http and https links are supported");
});

test("manifests agree with each other and with the app", () => {
  const fs = require("node:fs");
  const path = require("node:path");
  const read = (f) => JSON.parse(fs.readFileSync(path.join(__dirname, "..", f), "utf8"));
  const c = read("manifest.chrome.json");
  const f = read("manifest.firefox.json");
  assert.equal(c.version, f.version);
  assert.deepEqual(c.permissions, f.permissions);
  assert.equal(f.browser_specific_settings.gecko.id, "downloadfast@downloadfast.app");
  // The Chrome ID the app trusts is derived from this key.
  const crypto = require("node:crypto");
  const hex = crypto.createHash("sha256").update(Buffer.from(c.key, "base64")).digest("hex").slice(0, 32);
  const id = [...hex].map((ch) => String.fromCharCode(97 + parseInt(ch, 16))).join("");
  const hostRs = fs.readFileSync(path.join(__dirname, "../../crates/app/src/host.rs"), "utf8");
  assert.ok(hostRs.includes(`CHROME_ID: &str = "${id}"`), `host.rs must allow ${id}`);
  assert.ok(hostRs.includes(`HOST_NAME: &str = "${L.DOWNLOADFAST_HOST}"`));
  for (const m of [c, f]) {
    for (const icon of Object.values(m.icons)) assert.ok(fs.existsSync(path.join(__dirname, "../src", icon)), icon);
  }
});
