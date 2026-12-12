// Decisions the extension makes, kept free of browser APIs so they can be tested.

const DOWNLOADFAST_HOST = "app.downloadfast.host";
// The Microsoft Store version cannot register a native-messaging host, so while it is
// open it listens here instead (127.0.0.1 only). Keep in step with crates/app/src/bridge.rs.
const BRIDGE_URL = "http://127.0.0.1:47873/v1";

const DEFAULT_SETTINGS = Object.freeze({
  // Hand downloads started in the browser over to Download Fast.
  takeover: true,
  // ...but only files at least this large (MiB); 0 = every download.
  minSizeMB: 0,
  // Sites whose downloads always stay in the browser, one per line.
  skipSites: "",
});

function isWebUrl(u) {
  try {
    const p = new URL(u);
    return p.protocol === "http:" || p.protocol === "https:";
  } catch {
    return false;
  }
}

function baseName(path) {
  return String(path || "").split(/[\\/]/).pop();
}

function siteList(text) {
  return String(text || "")
    .split(/[\s,]+/)
    .map((s) => s.trim().toLowerCase().replace(/^\*\./, "").replace(/^https?:\/\//, "").replace(/\/.*$/, ""))
    .filter(Boolean);
}

function onSkippedSite(url, skipSites) {
  let host;
  try {
    host = new URL(url).hostname.toLowerCase();
  } catch {
    return false;
  }
  return siteList(skipSites).some((d) => host === d || host.endsWith("." + d));
}

function normaliseSettings(s) {
  const out = Object.assign({}, DEFAULT_SETTINGS, s || {});
  out.takeover = out.takeover === true;
  const n = Number(out.minSizeMB);
  out.minSizeMB = Number.isFinite(n) && n >= 0 ? n : DEFAULT_SETTINGS.minSizeMB;
  out.skipSites = String(out.skipSites || "");
  return out;
}

/**
 * Should a download the browser just started go to Download Fast instead?
 * Returns true, false, or "unknown" when the size is not known yet.
 */
function shouldTakeOver(item, settings, ownExtensionId) {
  const s = normaliseSettings(settings);
  if (!s.takeover || !item) return false;
  // Our own hand-back after Download Fast refused, and private windows, stay in the browser.
  if (item.byExtensionId && item.byExtensionId === ownExtensionId) return false;
  if (item.incognito) return false;
  if (item.state && item.state !== "in_progress") return false;
  const url = item.finalUrl || item.url;
  if (!isWebUrl(url)) return false;
  if (onSkippedSite(url, s.skipSites)) return false;
  if (s.minSizeMB === 0) return true;
  const size = item.totalBytes > 0 ? item.totalBytes : item.fileSize > 0 ? item.fileSize : 0;
  if (!size) return "unknown";
  return size >= s.minSizeMB * 1024 * 1024;
}

/** The link a context-menu click refers to. */
function menuTarget(info) {
  for (const u of [info && info.linkUrl, info && info.srcUrl]) {
    if (isWebUrl(u)) return u;
  }
  return null;
}

/** A sentence for the person, from a bridge reply or a messaging error. */
function describeReply(reply) {
  if (reply && reply.ok) return { ok: true, text: "Sent to Download Fast." };
  if (!reply || reply.unreachable) {
    return {
      ok: false,
      text: "Download Fast is not connected. Open Download Fast, or if you installed it without the Microsoft Store, run: downloadfast setup-browser",
    };
  }
  return { ok: false, text: String(reply.error || "Download Fast refused the link.") };
}

if (typeof module !== "undefined") {
  module.exports = {
    DOWNLOADFAST_HOST,
    BRIDGE_URL,
    DEFAULT_SETTINGS,
    isWebUrl,
    baseName,
    onSkippedSite,
    normaliseSettings,
    shouldTakeOver,
    menuTarget,
    describeReply,
  };
}
