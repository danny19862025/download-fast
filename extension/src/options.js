const api = globalThis.browser ?? globalThis.chrome;
const $ = (id) => document.getElementById(id);

async function checkConnection() {
  const status = $("status");
  status.textContent = "Checking…";
  status.className = "status";
  let reply;
  try {
    reply = await api.runtime.sendMessage({ type: "ping" });
  } catch (e) {
    reply = { ok: false, unreachable: true, error: String(e) };
  }
  if (reply && reply.ok) {
    const state = reply.window ? "open" : reply.running ? "running in the background" : "ready (starts when needed)";
    status.textContent = `Connected to Download Fast ${reply.version}: ${state}.`;
    status.className = "status ok";
    $("help").hidden = true;
  } else {
    status.textContent = describeReply(reply).text;
    status.className = "status bad";
    $("help").hidden = false;
  }
}

async function load() {
  const s = normaliseSettings(await api.storage.local.get(DEFAULT_SETTINGS));
  $("takeover").checked = s.takeover;
  $("minSizeMB").value = s.minSizeMB;
  $("skipSites").value = s.skipSites;
  syncEnabled();
}

function syncEnabled() {
  const on = $("takeover").checked;
  $("minSizeMB").disabled = !on;
  $("skipSites").disabled = !on;
}

let savedTimer;
async function save() {
  const s = normaliseSettings({
    takeover: $("takeover").checked,
    minSizeMB: $("minSizeMB").value,
    skipSites: $("skipSites").value,
  });
  await api.storage.local.set(s);
  syncEnabled();
  $("saved").textContent = "Saved.";
  clearTimeout(savedTimer);
  savedTimer = setTimeout(() => ($("saved").textContent = ""), 1500);
}

for (const id of ["takeover", "minSizeMB", "skipSites"]) {
  $(id).addEventListener("change", save);
}
$("check").addEventListener("click", checkConnection);
load();
checkConnection();
