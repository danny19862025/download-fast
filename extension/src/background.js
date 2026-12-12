// Download Fast extension: a "Save with Download Fast" menu on links and media, a
// takeover of downloads started in the browser (on by default), and a toolbar button that opens
// the app. Chrome runs this as a service worker; Firefox loads logic.js first.

if (typeof importScripts === "function" && typeof shouldTakeOver === "undefined") {
  importScripts("logic.js");
}

const api = globalThis.browser ?? globalThis.chrome;

async function loadSettings() {
  const stored = await api.storage.local.get(DEFAULT_SETTINGS);
  return normaliseSettings(stored);
}

async function nativeBridge(message) {
  try {
    const reply = await api.runtime.sendNativeMessage(DOWNLOADFAST_HOST, message);
    return reply || { ok: false, error: "No answer from Download Fast." };
  } catch (e) {
    return { ok: false, unreachable: true, error: String((e && e.message) || e) };
  }
}

// The Microsoft Store version, while it is open: a local port in place of native messaging.
async function localBridge(message) {
  try {
    const r = await fetch(BRIDGE_URL, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(message),
      signal: AbortSignal.timeout(3000),
    });
    if (!r.ok) return { ok: false, unreachable: true, error: `HTTP ${r.status}` };
    return (await r.json()) || { ok: false, error: "No answer from Download Fast." };
  } catch (e) {
    return { ok: false, unreachable: true, error: String((e && e.message) || e) };
  }
}

async function bridge(message) {
  const reply = await nativeBridge(message);
  if (!reply.unreachable) return reply;
  const local = await localBridge(message);
  return local.unreachable ? reply : local;
}

function notify(title, message) {
  api.notifications
    .create({
      type: "basic",
      iconUrl: api.runtime.getURL("icons/icon-128.png"),
      title,
      message,
    })
    .catch(() => {});
}

async function sendToDownloadFast(urls, filename) {
  const reply = await bridge({ cmd: "add", urls, filename: filename || undefined });
  const d = describeReply(reply);
  const name = filename || baseName(new URL(urls[0]).pathname) || urls[0];
  notify(d.ok ? "Sent to Download Fast" : "Download Fast could not take the download", d.ok ? name : d.text);
  return reply;
}

// ── Context menu ──
async function setupMenus() {
  try {
    await api.contextMenus.removeAll();
  } catch {}
  api.contextMenus.create(
    { id: "downloadfast-download", title: "Save with Download Fast", contexts: ["link", "video", "audio"] },
    () => void api.runtime.lastError,
  );
}
api.runtime.onInstalled.addListener(setupMenus);
api.runtime.onStartup.addListener(setupMenus);

api.contextMenus.onClicked.addListener((info) => {
  if (info.menuItemId !== "downloadfast-download") return;
  const url = menuTarget(info);
  if (url) {
    sendToDownloadFast([url]);
  } else {
    notify("Download Fast", "Only http and https links can be downloaded.");
  }
});

// ── Toolbar button: open the app (or the settings if it is not connected) ──
api.action.onClicked.addListener(async () => {
  const reply = await bridge({ cmd: "show" });
  if (!reply.ok) api.runtime.openOptionsPage();
});

// ── Optional takeover of downloads started in the browser ──
// Links handed back to the browser after Download Fast refused them; never taken twice.
const handedBack = new Set();

async function waitForSize(id) {
  for (let i = 0; i < 8; i++) {
    await new Promise((r) => setTimeout(r, 250));
    const [item] = await api.downloads.search({ id });
    if (!item || item.totalBytes > 0 || item.state !== "in_progress") return item;
  }
  return null;
}

api.downloads.onCreated.addListener(async (created) => {
  const settings = await loadSettings();
  if (!settings.takeover) return;
  const url = created.finalUrl || created.url;
  if (handedBack.delete(url)) return;

  let item = created;
  let verdict = shouldTakeOver(item, settings, api.runtime.id);
  if (verdict === "unknown") {
    item = await waitForSize(created.id);
    verdict = item ? shouldTakeOver(item, settings, api.runtime.id) : false;
    // Size still unknown: leave it to the browser rather than guess.
    if (verdict === "unknown") verdict = false;
  }
  if (verdict !== true) return;

  await api.downloads.cancel(item.id).catch(() => {});
  await api.downloads.erase({ id: item.id }).catch(() => {});
  const reply = await sendToDownloadFast([item.finalUrl || item.url], baseName(item.filename));
  if (!reply.ok) {
    // Give the download back to the browser so nothing is lost.
    handedBack.add(item.finalUrl || item.url);
    api.downloads.download({ url: item.finalUrl || item.url }).catch(() => {});
  }
});

// Let the options page check the connection.
api.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg && msg.type === "ping") {
    bridge({ cmd: "ping" }).then(sendResponse);
    return true;
  }
  return false;
});
