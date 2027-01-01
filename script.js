// Download Fast website interactions:
// - Mobile navigation menu
// - Interactive product stage (live 1–32 connection segment-stealing demo + screenshots)
// - 1-vs-8 segment-stealing comparison
// - Scoped 6-theme desktop preview inside the Appearance card
// - Linux distro switcher, CLI tabs, and clipboard copy controls
(() => {
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

  function whenVisible(el, start, stop) {
    if (!el) return;
    new IntersectionObserver(([entry]) => (entry.isIntersecting ? start() : stop()), {
      threshold: 0.1,
    }).observe(el);
  }

  // ── 0. Writing headline ──────────────────────────────────
  // The headline types itself in short bursts, pausing at the comma and the
  // line break, like chunks landing over several connections. A hidden copy
  // keeps its space so nothing below moves; screen readers get the full text.
  const title = $("#hero-title");
  if (title && still) $$(".mark", title).forEach((m) => m.classList.add("drawn"));
  if (title && !still) {
    const lines = title.innerHTML.split(/<br\s*\/?>/i).map((l) => l.trim());
    const plain = (html) => {
      const d = document.createElement("div");
      d.innerHTML = html;
      return d.textContent;
    };
    const full = lines.map(plain).join("\n");
    const spoken = document.createElement("span");
    spoken.className = "sr-only";
    spoken.textContent = lines.map(plain).join(" ");
    const ghost = document.createElement("span");
    ghost.className = "type-ghost";
    ghost.setAttribute("aria-hidden", "true");
    ghost.innerHTML = lines.join("<br>");
    const live = document.createElement("span");
    live.className = "type-live";
    live.setAttribute("aria-hidden", "true");
    const caret = document.createElement("span");
    caret.className = "caret";
    title.replaceChildren(spoken, ghost, live);

    let shown = 0;
    const render = () => {
      const parts = full.slice(0, shown).split("\n");
      const nodes = [];
      parts.forEach((part, k) => {
        if (k) nodes.push(document.createElement("br"));
        nodes.push(document.createTextNode(part));
      });
      live.replaceChildren(...nodes, caret);
    };
    const tick = () => {
      shown = Math.min(full.length, shown + 1 + Math.floor(Math.random() * 3));
      render();
      if (shown < full.length) {
        const last = full[shown - 1];
        setTimeout(tick, ",،，".includes(last) || last === "\n" ? 280 : 38 + Math.random() * 48);
      } else {
        // Swap in the marked-up text so the underline can draw under "downloads".
        live.innerHTML = lines.join("<br>");
        live.append(caret);
        requestAnimationFrame(() =>
          requestAnimationFrame(() => $$(".mark", live).forEach((m) => m.classList.add("drawn"))),
        );
        caret.classList.add("settle");
        caret.addEventListener("animationend", () => caret.classList.add("gone"), { once: true });
      }
    };
    render();
    (document.fonts ? document.fonts.ready : Promise.resolve()).then(() => setTimeout(tick, 320));
  }

  // ── 1. Mobile Navigation ─────────────────────────────────
  const navLinks = $("#nav-links");
  const navToggle = $("#nav-toggle");
  if (navToggle && navLinks) {
    navToggle.addEventListener("click", () => {
      const open = navLinks.classList.toggle("open");
      navToggle.setAttribute("aria-expanded", String(open));
    });
    $$("a", navLinks).forEach((link) => {
      link.addEventListener("click", () => {
        navLinks.classList.remove("open");
        navToggle.setAttribute("aria-expanded", "false");
      });
    });
  }

  // ── 2. Product Stage Tabs ────────────────────────────────
  const stage = $("#stage");
  const stageTabs = $$("[data-stage]");
  const stagePanels = $$("[data-stage-panel]");
  stageTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const key = tab.dataset.stage;
      stageTabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle("active", active);
        t.setAttribute("aria-selected", String(active));
      });
      stagePanels.forEach((p) => {
        p.classList.toggle("active", p.dataset.stagePanel === key);
      });
    });
  });

  // ── 3. Live Multi-Stream Engine Simulator ────────────────
  const SIZE_MB = 1434;
  const bar = $("#segbar");
  const doneEl = $("#demo-done");
  const pctEl = $("#demo-pct");
  const speedEl = $("#demo-speed");
  const connsEl = $("#demo-conns");
  const mirrorEl = $("#demo-mirror");
  const pulseEl = $("#demo-pulse");
  const slider = $("#conn-slider");
  const connLabel = $("#conn-label");
  const pauseBtn = $("#demo-pause");
  const failoverBtn = $("#demo-failover");
  const resetBtn = $("#demo-reset");
  const sparkCanvas = $("#sparkline");
  const sCtx = sparkCanvas ? sparkCanvas.getContext("2d") : null;

  let targetConns = 8;
  let segs = [];
  let nextId = 0;
  let demoRaf = 0;
  let demoLast = 0;
  let holdUntil = 0;
  let shownSpeed = 0;
  let paused = false;
  let failoverTimer = 0;
  let mirrorIdx = 1;
  const HISTORY_LEN = 72;
  const speedHistory = new Array(HISTORY_LEN).fill(0);

  function perConnRate() {
    const totalSpeedMb = 15 + Math.min(targetConns, 16) * 6.8 + Math.max(0, targetConns - 16) * 2.3;
    const baseFraction = totalSpeedMb / SIZE_MB / Math.max(1, targetConns);
    return baseFraction * (0.68 + Math.random() * 0.64);
  }

  function resetDemo() {
    segs = Array.from({ length: targetConns }, (_, i) => ({
      id: nextId++,
      start: i / targetConns,
      end: (i + 1) / targetConns,
      pos: i / targetConns,
      rate: perConnRate(),
      fresh: false,
    }));
    if (bar) bar.replaceChildren();
    holdUntil = 0;
    shownSpeed = 0;
    speedHistory.fill(0);
    renderDemo();
  }

  function drawSparkline() {
    if (!sCtx || !sparkCanvas) return;
    const w = sparkCanvas.width;
    const h = sparkCanvas.height;
    const padLeft = 46;
    const padRight = 8;
    const padTop = 8;
    const padBottom = 8;
    const plotW = w - padLeft - padRight;
    const plotH = h - padTop - padBottom;

    sCtx.clearRect(0, 0, w, h);

    const peak = Math.max(80, ...speedHistory);
    const maxV = Math.ceil(peak / 20) * 20;

    // Quiet muted horizontal grid + mono Y-axis labels
    sCtx.font = '400 11px "JetBrains Mono", ui-monospace, monospace';
    sCtx.fillStyle = "#7e879c";
    sCtx.textAlign = "right";
    sCtx.textBaseline = "middle";
    sCtx.strokeStyle = "rgba(238, 240, 245, 0.06)";
    sCtx.lineWidth = 1;

    [0, 0.5, 1].forEach((ratio) => {
      const y = Math.round(padTop + plotH * (1 - ratio)) + 0.5;
      sCtx.beginPath();
      sCtx.moveTo(padLeft, y);
      sCtx.lineTo(w - padRight, y);
      sCtx.stroke();
      const val = Math.round(maxV * ratio);
      sCtx.fillText(`${val}`, padLeft - 10, y);
    });

    // Throughput line in single accent
    sCtx.beginPath();
    speedHistory.forEach((v, i) => {
      const x = padLeft + (i / (speedHistory.length - 1)) * plotW;
      const y = padTop + plotH - (v / maxV) * plotH;
      if (i === 0) sCtx.moveTo(x, y);
      else sCtx.lineTo(x, y);
    });
    sCtx.strokeStyle = "#2dd4bf";
    sCtx.lineWidth = 1.75;
    sCtx.lineJoin = "round";
    sCtx.stroke();

    // Subtle fill beneath curve
    sCtx.lineTo(padLeft + plotW, padTop + plotH);
    sCtx.lineTo(padLeft, padTop + plotH);
    sCtx.closePath();
    const grad = sCtx.createLinearGradient(0, padTop, 0, padTop + plotH);
    grad.addColorStop(0, "rgba(45, 212, 191, 0.14)");
    grad.addColorStop(1, "rgba(45, 212, 191, 0)");
    sCtx.fillStyle = grad;
    sCtx.fill();
  }

  function renderDemo() {
    if (!bar) return;
    const seen = new Set();

    for (const s of segs) {
      seen.add(String(s.id));
      let el = bar.querySelector(`[data-id="${s.id}"]`);
      if (!el) {
        el = document.createElement("div");
        el.className = "seg";
        el.dataset.id = String(s.id);
        const track = document.createElement("div");
        track.className = "seg-track";
        const inner = document.createElement("div");
        inner.className = "seg-done";
        track.append(inner);
        el.append(track);
        bar.append(el);
      }
      const span = Math.max(0.0001, s.end - s.start);
      el.style.left = `${s.start * 100}%`;
      el.style.width = `${span * 100}%`;
      const fill = el.firstChild.firstChild;
      fill.style.width = `${Math.min(100, Math.max(0, ((s.pos - s.start) / span) * 100))}%`;
      el.classList.toggle("active", !paused && s.pos < s.end);
      el.classList.toggle("fresh", s.fresh);
      if (s.fresh) s.fresh = false;
    }

    for (const el of [...bar.children]) {
      if (!seen.has(el.dataset.id)) el.remove();
    }

    const done = Math.min(1, segs.reduce((sum, s) => sum + Math.max(0, s.pos - s.start), 0));
    const active = paused ? [] : segs.filter((s) => s.pos < s.end);
    const rawSpeed = paused ? 0 : active.reduce((sum, s) => sum + s.rate, 0) * SIZE_MB;
    shownSpeed += (rawSpeed - shownSpeed) * (paused ? 0.25 : 0.12);
    speedHistory.push(Math.max(0, shownSpeed));
    if (speedHistory.length > HISTORY_LEN) speedHistory.shift();

    doneEl.textContent = done >= 0.999 ? "1,434 MB" : `${Math.round(done * SIZE_MB).toLocaleString()} MB`;
    pctEl.textContent = `${Math.min(100, Math.round(done * 100))}%`;
    speedEl.textContent = (shownSpeed < 0.05 ? 0 : shownSpeed).toFixed(1);
    connsEl.textContent = String(active.length);
    pulseEl.classList.toggle("paused", paused || active.length === 0);
    drawSparkline();
  }

  function stepDemo(time) {
    const dt = Math.min((time - (demoLast || time)) / 1000, 0.05);
    demoLast = time;

    if (!paused) {
      if (holdUntil) {
        if (time > holdUntil) resetDemo();
      } else {
        for (const s of segs) {
          if (s.pos >= s.end) continue;
          s.rate += (perConnRate() - s.rate) * 0.03;
          s.pos = Math.min(s.end, s.pos + s.rate * dt);
          if (s.pos >= s.end && targetConns > 1) {
            const largest = segs
              .filter((o) => o.pos < o.end)
              .sort((a, b) => (b.end - b.pos) - (a.end - a.pos))[0];
            if (largest && largest.end - largest.pos > 0.015) {
              const mid = largest.pos + (largest.end - largest.pos) / 2;
              segs.push({
                id: nextId++,
                start: mid,
                end: largest.end,
                pos: mid,
                rate: perConnRate(),
                fresh: true,
              });
              largest.end = mid;
            }
          }
        }
        if (segs.every((s) => s.pos >= s.end)) {
          holdUntil = time + 2400;
        }
      }
    }

    renderDemo();
    demoRaf = requestAnimationFrame(stepDemo);
  }

  if (slider) {
    slider.addEventListener("input", () => {
      targetConns = Math.max(1, Math.min(32, parseInt(slider.value, 10) || 8));
      connLabel.textContent = String(targetConns);
      resetDemo();
      if (still) {
        segs.forEach((s) => {
          s.pos = s.start + (s.end - s.start) * 0.64;
        });
        shownSpeed = 72.4;
        speedHistory.fill(72.4);
        renderDemo();
      }
    });
  }

  if (pauseBtn) {
    pauseBtn.addEventListener("click", () => {
      paused = !paused;
      pauseBtn.textContent = paused ? "Resume" : "Pause";
      pauseBtn.classList.toggle("active", paused);
      renderDemo();
    });
  }

  if (failoverBtn) {
    failoverBtn.addEventListener("click", () => {
      clearTimeout(failoverTimer);
      mirrorEl.textContent = `Mirror ${mirrorIdx} stalled, switching`;
      mirrorEl.classList.add("warn");
      segs.forEach((s) => {
        s.rate *= 0.25;
      });
      failoverTimer = setTimeout(() => {
        mirrorIdx = mirrorIdx === 1 ? 2 : 1;
        mirrorEl.textContent = `Mirror ${mirrorIdx} active (failover)`;
        mirrorEl.classList.remove("warn");
        segs.forEach((s) => {
          s.rate = perConnRate() * 1.1;
          s.fresh = true;
        });
      }, 850);
    });
  }

  if (resetBtn) {
    resetBtn.addEventListener("click", () => {
      paused = false;
      pauseBtn.textContent = "Pause";
      pauseBtn.classList.remove("active");
      mirrorEl.textContent = `Mirror ${mirrorIdx} healthy`;
      mirrorEl.classList.remove("warn");
      resetDemo();
    });
  }

  // Seed a clean initial frame so the preview reads immediately on load
  resetDemo();
  segs.forEach((s, idx) => {
    const ratio = [0.78, 0.62, 0.91, 0.54, 0.72, 0.86, 0.48, 0.66][idx % 8];
    s.pos = s.start + (s.end - s.start) * ratio;
  });
  shownSpeed = 68.4;
  for (let i = 0; i < HISTORY_LEN; i++) {
    speedHistory[i] = 56 + Math.sin(i * 0.18) * 7 + (i / HISTORY_LEN) * 12;
  }
  renderDemo();

  if (!still) {
    whenVisible(
      stage,
      () => {
        if (!demoRaf) {
          demoLast = 0;
          demoRaf = requestAnimationFrame(stepDemo);
        }
      },
      () => {
        cancelAnimationFrame(demoRaf);
        demoRaf = 0;
      },
    );
  }

  // ── 4. 1-vs-8 Segment Stealing Comparison ────────────────
  const slow = $("#race-slow");
  const slowT = $("#race-slow-t");
  const fastTrack = $("#race-fast");
  const fastT = $("#race-fast-t");
  const raceStatus = $("#race-status");
  const raceReplay = $("#race-replay");

  const parts = fastTrack
    ? Array.from({ length: 8 }, () => {
        const part = document.createElement("div");
        part.className = "part";
        part.append(document.createElement("i"));
        fastTrack.append(part);
        return part.firstChild;
      })
    : [];

  const SLOW_S = 11;
  let raceRaf = 0;
  let raceStart = 0;
  let partRates = [];

  function startRace() {
    raceStart = 0;
    partRates = parts.map(() => (1 / (SLOW_S / 4.2)) * (0.82 + Math.random() * 0.36));
    if (raceStatus) raceStatus.textContent = tr("Running comparison");
  }

  function stepRace(time) {
    if (!raceStart) {
      raceStart = time;
      if (!partRates.length) {
        partRates = parts.map(() => (1 / (SLOW_S / 4.2)) * (0.82 + Math.random() * 0.36));
      }
    }
    const elapsed = (time - raceStart) / 1000;
    const singlePct = Math.min(1, elapsed / SLOW_S);
    slow.style.width = `${singlePct * 100}%`;
    slowT.textContent = `${Math.floor(singlePct * 100)}%`;

    let multiPct = 0;
    parts.forEach((fill, i) => {
      const value = Math.min(1, elapsed * partRates[i]);
      fill.style.width = `${value * 100}%`;
      multiPct += value / 8;
    });
    fastT.textContent = `${Math.floor(multiPct * 100)}%`;
    fastT.classList.toggle("won", multiPct >= 1);

    if (multiPct >= 1 && singlePct < 1) {
      raceStatus.textContent = tr("8 streams finished · 1 stream at {percent}%").replace("{percent}", Math.floor(singlePct * 100));
    } else if (singlePct >= 1) {
      raceStatus.textContent = tr("Complete");
      if (elapsed > SLOW_S + 2.4) startRace();
    }
    raceRaf = requestAnimationFrame(stepRace);
  }

  if (raceReplay) {
    raceReplay.addEventListener("click", () => {
      startRace();
      if (!raceRaf && !still) raceRaf = requestAnimationFrame(stepRace);
    });
  }

  if (slow && parts.length) {
    if (still) {
      slow.style.width = "24%";
      parts.forEach((p) => {
        p.style.width = "100%";
      });
      slowT.textContent = "24%";
      fastT.textContent = "100%";
      fastT.classList.add("won");
      raceStatus.textContent = tr("8 streams finished · 1 stream at 24%");
    } else {
      whenVisible(
        $("#race"),
        () => {
          if (!raceRaf) {
            startRace();
            raceRaf = requestAnimationFrame(stepRace);
          }
        },
        () => {
          cancelAnimationFrame(raceRaf);
          raceRaf = 0;
        },
      );
    }
  }

  // ── 5. Scoped 6-Theme Preview inside Appearance Card ─────
  const themePreview = $("#theme-preview");
  const themePreviewTitle = $("#tp-title");
  const themeChips = $$("[data-preview-set]");
  const THEME_LABELS = {
    space: "Ink · dark",
    midnight: "Midnight · dark",
    ocean: "Ocean · dark",
    plum: "Plum · dark",
    ember: "Ember · dark",
    forest: "Forest · dark",
  };

  themeChips.forEach((chip) => {
    chip.addEventListener("click", () => {
      const name = chip.dataset.previewSet;
      if (themePreview) themePreview.dataset.previewTheme = name;
      if (themePreviewTitle) themePreviewTitle.textContent = THEME_LABELS[name] || name;
      themeChips.forEach((btn) => {
        const active = btn === chip;
        btn.classList.toggle("active", active);
        btn.setAttribute("aria-pressed", String(active));
      });
    });
  });

  // ── 6. Linux Distro Switcher & Copy Buttons ──────────────
  const distroTabs = $$("[data-distro]");
  const distroPanels = $$("[data-distro-panel]");
  const step2Blocks = $$("[data-step2]");
  distroTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const key = tab.dataset.distro;
      distroTabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle("active", active);
        t.setAttribute("aria-selected", String(active));
      });
      distroPanels.forEach((p) => {
        p.classList.toggle("active", p.dataset.distroPanel === key);
      });
      const step2Key = key === "arch" ? "arch" : "default";
      step2Blocks.forEach((b) => {
        b.hidden = b.dataset.step2 !== step2Key;
      });
    });
  });

  async function copyText(text) {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return;
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.append(ta);
    ta.select();
    document.execCommand("copy");
    ta.remove();
  }

  $$("[data-copy]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const code = btn.closest(".code-block")?.querySelector("pre code")?.textContent || "";
      try {
        await copyText(code.trim());
        btn.textContent = tr("Copied");
        btn.classList.add("copied");
        setTimeout(() => {
          btn.textContent = tr("Copy");
          btn.classList.remove("copied");
        }, 1600);
      } catch {
        btn.textContent = tr("Select and copy");
      }
    });
  });

  // ── 7. CLI Examples ──────────────────────────────────────
  const CLI_SCENARIOS = {
    get: {
      cmd: "downloadfast get https://releases.ubuntu.com/24.04/ubuntu-24.04.1-desktop-amd64.iso",
      out: [
        "Probing server... range requests supported (5.7 GiB)",
        "Opening 8 connections -> ~/Downloads/ubuntu-24.04.1-desktop-amd64.iso",
        "[==============================------]  82%  41.8 MiB/s  ETA 0:24  (Ctrl+C pauses)",
        "<ok>Saved cleanly. Progress persisted every second via SQLite.</ok>",
      ],
    },
    mirrors: {
      cmd: "downloadfast add https://mirror-a.example/debian.iso -m https://mirror-b.example/debian.iso -c 16 --sha256 e3b0c44298fc...",
      out: [
        "Queued #7 debian.iso (16 connections, 2 mirrors, SHA-256 verification enabled)",
        "<warn>mirror-a.example timed out -> switched to mirror-b.example</warn>",
        "Size check passed across mirrors (632.0 MiB)",
        "<ok>SHA-256 matched e3b0c44298fc... -> ~/Downloads/debian.iso</ok>",
      ],
    },
    schedule: {
      cmd: "downloadfast config --limit 2M --parallel 2 --connections 8 --schedule 23:00-07:00",
      out: [
        "Updated settings in downloadfast.db:",
        "  speed_limit : 2 MiB/s",
        "  parallel    : 2 concurrent downloads",
        "  connections : 8 per file (max 8 per host)",
        "  schedule    : 23:00-07:00 daily window",
        "<ok>Active instance reloaded over local IPC (127.0.0.1).</ok>",
      ],
    },
    daemon: {
      cmd: "downloadfast setup-browser && downloadfast daemon && downloadfast list --json",
      out: [
        "Registered native messaging host for Firefox, Edge, Chrome, and Brave.",
        "Daemon running headless (IPC token written to ipc.json, user-readable only).",
        '[{"id":7,"name":"debian.iso","status":"done","speed_bps":0,"category":"Programs"}]',
      ],
    },
  };

  const cliScreen = $("#cli-screen");
  const cliTabs = $$("[data-cli]");
  const cliCopy = $("#cli-copy");
  let activeCliKey = "get";

  function escapeHtml(str) {
    return str.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }

  function formatLine(line) {
    if (line.startsWith("<ok>")) return `<span class="cli-ok">${escapeHtml(line.slice(4, -5))}</span>`;
    if (line.startsWith("<warn>")) return `<span class="cli-warn">${escapeHtml(line.slice(6, -7))}</span>`;
    return `<span class="cli-dim">${escapeHtml(line)}</span>`;
  }

  function renderCli(key) {
    if (!cliScreen) return;
    activeCliKey = key;
    const scenario = CLI_SCENARIOS[key] || CLI_SCENARIOS.get;
    const lines = scenario.out.map(formatLine).join("\n");
    cliScreen.innerHTML = `<span class="cli-prompt">$</span> ${escapeHtml(scenario.cmd)}\n\n${lines}`;
  }

  cliTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      cliTabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle("active", active);
        t.setAttribute("aria-selected", String(active));
      });
      renderCli(tab.dataset.cli);
    });
  });

  if (cliCopy) {
    cliCopy.addEventListener("click", async () => {
      const cmd = (CLI_SCENARIOS[activeCliKey] || CLI_SCENARIOS.get).cmd;
      try {
        await copyText(cmd);
        cliCopy.textContent = tr("Copied");
        cliCopy.classList.add("copied");
        setTimeout(() => {
          cliCopy.textContent = tr("Copy command");
          cliCopy.classList.remove("copied");
        }, 1600);
      } catch {}
    });
  }

  renderCli("get");
})();

// Hero fire buttons: each lights, then goes where its data-href points and goes out again so
// it can be pressed a second time. A "#section" scrolls the page, data-new-tab opens a new tab,
// anything else (the installer) loads in place. Without the flame script they act as plain links.
(() => {
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

  function follow(el) {
    const href = el.dataset.href;
    if (href.startsWith("#")) {
      const target = document.querySelector(href);
      if (target) target.scrollIntoView({ behavior: still ? "auto" : "smooth", block: "start" });
      history.replaceState(null, "", href);
    } else if ("newTab" in el.dataset) {
      // Allowed while the click still counts as recent; if the browser blocks it, open here instead.
      const tab = window.open(href, "_blank");
      if (tab) tab.opener = null;
      else location.href = href;
    } else {
      location.href = href;
    }
  }

  if (!window.FireButton) {
    for (const el of document.querySelectorAll(".fb[data-href]")) el.addEventListener("click", () => follow(el));
    return;
  }
  for (const b of window.FireButton.upgradeAll()) {
    if (!b.el.dataset.href) continue;
    let pending = 0;
    b.el.addEventListener("firebutton:change", (e) => {
      if (!e.detail.on) return;
      clearTimeout(pending);
      pending = setTimeout(() => {
        follow(b.el);
        setTimeout(() => b.set(false), 2600);
      }, still ? 0 : 650);
    });
  }
})();
