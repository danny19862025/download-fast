// Download Fast Flagship Website — Interactive 3D product stage, live 1-32 connection
// segment-stealing engine simulator, 1-vs-8 race, 6-theme switcher, cursor-spotlight
// bento grid, multi-distro Linux/Windows install switcher, and CLI playground.
(() => {
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $ = (s, root = document) => root.querySelector(s);
  const $$ = (s, root = document) => [...root.querySelectorAll(s)];

  // ── 1. Theme Switcher (syncs navbar dots + bento theme cards) ──
  const themeButtons = $$("[data-set-theme]");
  function applyTheme(name) {
    document.documentElement.dataset.theme = name;
    themeButtons.forEach((b) => {
      const active = b.dataset.setTheme === name;
      b.classList.toggle("active", active);
      b.setAttribute("aria-pressed", String(active));
    });
    try { localStorage.setItem("df-theme", name); } catch {}
  }
  themeButtons.forEach((b) => b.addEventListener("click", () => applyTheme(b.dataset.setTheme)));
  try {
    const saved = localStorage.getItem("df-theme");
    if (saved && themeButtons.some((b) => b.dataset.setTheme === saved)) applyTheme(saved);
  } catch {}

  // ── 2. Mobile Nav & Scroll Progress ──
  const nav = $("#nav");
  const navLinks = $("#nav-links");
  const navToggle = $("#nav-toggle");
  const progressBar = $("#scroll-progress");

  if (navToggle && navLinks) {
    navToggle.addEventListener("click", () => {
      const open = navLinks.classList.toggle("open");
      navToggle.setAttribute("aria-expanded", String(open));
    });
    $$("a", navLinks).forEach((a) =>
      a.addEventListener("click", () => {
        navLinks.classList.remove("open");
        navToggle.setAttribute("aria-expanded", "false");
      }),
    );
  }

  const onScroll = () => {
    nav.classList.toggle("scrolled", scrollY > 14);
    const max = Math.max(1, document.documentElement.scrollHeight - innerHeight);
    progressBar.style.width = `${Math.min(100, (scrollY / max) * 100)}%`;
  };
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  // ── 3. Ambient Starfield + High-Speed Packet Streaks Canvas ──
  const canvas = $("#stars");
  const ctx = canvas.getContext("2d");
  let stars = [];
  let streaks = [];
  let bgRaf = 0;

  function sizeCanvas() {
    const dpr = Math.min(devicePixelRatio || 1, 2);
    canvas.width = innerWidth * dpr;
    canvas.height = innerHeight * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const n = Math.min(200, Math.round((innerWidth * innerHeight) / 7600));
    stars = Array.from({ length: n }, () => ({
      x: Math.random() * innerWidth,
      y: Math.random() * innerHeight,
      r: Math.random() * 1.15 + 0.25,
      a: Math.random() * 0.5 + 0.14,
      t: Math.random() * Math.PI * 2,
      s: Math.random() * 0.8 + 0.2,
    }));
    streaks = Array.from({ length: 6 }, () => spawnStreak(true));
  }

  function spawnStreak(randomX = false) {
    return {
      x: randomX ? Math.random() * innerWidth : -180 - Math.random() * 260,
      y: Math.random() * innerHeight * 0.82,
      len: 80 + Math.random() * 130,
      speed: 210 + Math.random() * 240,
      a: 0.07 + Math.random() * 0.12,
    };
  }

  let lastBg = 0;
  function drawBg(time) {
    const dt = Math.min((time - (lastBg || time)) / 1000, 0.05);
    lastBg = time;
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    const shift = scrollY * 0.05;

    for (const st of stars) {
      const tw = still ? 1 : 0.62 + 0.38 * Math.sin(st.t + time * 0.001 * st.s);
      const y = (((st.y - shift * st.s) % innerHeight) + innerHeight) % innerHeight;
      ctx.globalAlpha = st.a * tw;
      ctx.fillStyle = "#eef4fc";
      ctx.beginPath();
      ctx.arc(st.x, y, st.r, 0, Math.PI * 2);
      ctx.fill();
    }

    if (!still) {
      for (const s of streaks) {
        s.x += s.speed * dt;
        s.y += s.speed * 0.15 * dt;
        if (s.x - s.len > innerWidth || s.y > innerHeight + 40) Object.assign(s, spawnStreak(false));
        const grad = ctx.createLinearGradient(s.x - s.len, s.y - s.len * 0.15, s.x, s.y);
        grad.addColorStop(0, "rgba(45, 212, 191, 0)");
        grad.addColorStop(1, `rgba(94, 234, 212, ${s.a})`);
        ctx.globalAlpha = 1;
        ctx.strokeStyle = grad;
        ctx.lineWidth = 1.3;
        ctx.beginPath();
        ctx.moveTo(s.x - s.len, s.y - s.len * 0.15);
        ctx.lineTo(s.x, s.y);
        ctx.stroke();
      }
      bgRaf = requestAnimationFrame(drawBg);
    }
  }

  sizeCanvas();
  addEventListener("resize", sizeCanvas);
  if (still) {
    drawBg(0);
    addEventListener("scroll", () => drawBg(0), { passive: true });
  } else {
    bgRaf = requestAnimationFrame(drawBg);
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) { cancelAnimationFrame(bgRaf); bgRaf = 0; }
      else if (!bgRaf) { lastBg = 0; bgRaf = requestAnimationFrame(drawBg); }
    });
  }

  // ── 4. Scroll Reveals & Cursor Spotlight ──
  const revealer = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        e.target.classList.add("in");
        revealer.unobserve(e.target);
      }
    },
    { threshold: 0.02, rootMargin: "0px 0px 40px 0px" },
  );
  $$(".reveal").forEach((el) => {
    const siblings = [...el.parentElement.children].filter((c) => c.classList.contains("reveal"));
    el.style.setProperty("--d", `${Math.min(siblings.indexOf(el), 5) * 0.07}s`);
    revealer.observe(el);
  });

  $$(".spotlight").forEach((card) => {
    card.addEventListener("pointermove", (e) => {
      const r = card.getBoundingClientRect();
      card.style.setProperty("--mx", `${e.clientX - r.left}px`);
      card.style.setProperty("--my", `${e.clientY - r.top}px`);
    });
  });

  function whenVisible(el, start, stop) {
    new IntersectionObserver(([e]) => (e.isIntersecting ? start() : stop()), { threshold: 0.12 }).observe(el);
  }

  // ── 5. Hero 3D Product Stage Tabs + Gentle Perspective Tilt ──
  const stageTabs = $$("[data-stage]");
  const stagePanels = $$("[data-stage-panel]");
  stageTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const key = tab.dataset.stage;
      stageTabs.forEach((t) => {
        const on = t === tab;
        t.classList.toggle("active", on);
        t.setAttribute("aria-selected", String(on));
      });
      stagePanels.forEach((p) => p.classList.toggle("active", p.dataset.stagePanel === key));
    });
  });

  const stage = $("#tilt");
  if (stage && !still) {
    let pointer = { x: 0, y: 0 };
    const updateTilt = () => {
      const r = stage.getBoundingClientRect();
      const centre = (r.top + r.height / 2 - innerHeight / 2) / innerHeight;
      const rx = Math.max(-1.5, Math.min(7, centre * 11)) + pointer.y * -2.6;
      stage.style.setProperty("--rx", `${rx}deg`);
      stage.style.setProperty("--ry", `${pointer.x * 3.4}deg`);
    };
    addEventListener("scroll", updateTilt, { passive: true });
    stage.addEventListener("mousemove", (e) => {
      const r = stage.getBoundingClientRect();
      pointer = { x: (e.clientX - r.left) / r.width - 0.5, y: (e.clientY - r.top) / r.height - 0.5 };
      updateTilt();
    });
    stage.addEventListener("mouseleave", () => { pointer = { x: 0, y: 0 }; updateTilt(); });
    updateTilt();
  }

  // ── 6. Living Engine Simulator (1-32 Connections + Segment Stealing + Failover) ──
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
  const speedHistory = new Array(72).fill(0);

  function perConnRate() {
    const totalSpeedMb = 15 + Math.min(targetConns, 16) * 6.8 + Math.max(0, targetConns - 16) * 2.3;
    const baseFraction = totalSpeedMb / SIZE_MB / Math.max(1, targetConns);
    return baseFraction * (0.65 + Math.random() * 0.7);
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
    bar.replaceChildren();
    holdUntil = 0;
    shownSpeed = 0;
    speedHistory.fill(0);
    renderDemo();
  }

  function drawSparkline() {
    if (!sCtx) return;
    const w = sparkCanvas.width;
    const h = sparkCanvas.height;
    sCtx.clearRect(0, 0, w, h);
    const maxV = Math.max(35, ...speedHistory) * 1.15;
    sCtx.beginPath();
    speedHistory.forEach((v, i) => {
      const x = (i / (speedHistory.length - 1)) * w;
      const y = h - 4 - (v / maxV) * (h - 10);
      if (i === 0) sCtx.moveTo(x, y);
      else sCtx.lineTo(x, y);
    });
    sCtx.strokeStyle = "#2dd4bf";
    sCtx.lineWidth = 2.2;
    sCtx.stroke();
    sCtx.lineTo(w, h);
    sCtx.lineTo(0, h);
    sCtx.closePath();
    const g = sCtx.createLinearGradient(0, 0, 0, h);
    g.addColorStop(0, "rgba(45, 212, 191, 0.3)");
    g.addColorStop(1, "rgba(45, 212, 191, 0)");
    sCtx.fillStyle = g;
    sCtx.fill();
  }

  function renderDemo() {
    const seen = new Set();
    for (const s of segs) {
      seen.add(String(s.id));
      let el = bar.querySelector(`[data-id="${s.id}"]`);
      if (!el) {
        el = document.createElement("div");
        el.className = "seg";
        el.dataset.id = s.id;
        const inner = document.createElement("div");
        inner.className = "done";
        el.append(inner);
        bar.append(el);
      }
      const span = Math.max(0.0001, s.end - s.start);
      el.style.left = `${s.start * 100}%`;
      el.style.width = `${span * 100}%`;
      el.firstChild.style.width = `${Math.min(100, Math.max(0, ((s.pos - s.start) / span) * 100))}%`;
      el.classList.toggle("active", !paused && s.pos < s.end);
      if (s.fresh) {
        el.classList.remove("fresh");
        void el.offsetWidth;
        el.classList.add("fresh");
        s.fresh = false;
      }
    }
    for (const el of [...bar.children]) {
      if (!seen.has(el.dataset.id)) el.remove();
    }

    const done = Math.min(1, segs.reduce((a, s) => a + Math.max(0, s.pos - s.start), 0));
    const active = paused ? [] : segs.filter((s) => s.pos < s.end);
    const rawSpeed = paused ? 0 : active.reduce((a, s) => a + s.rate, 0) * SIZE_MB;
    shownSpeed += (rawSpeed - shownSpeed) * (paused ? 0.25 : 0.1);
    speedHistory.push(Math.max(0, shownSpeed));
    if (speedHistory.length > 72) speedHistory.shift();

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
            const big = segs
              .filter((o) => o.pos < o.end)
              .sort((a, b) => (b.end - b.pos) - (a.end - a.pos))[0];
            if (big && big.end - big.pos > 0.015) {
              const mid = big.pos + (big.end - big.pos) / 2;
              segs.push({ id: nextId++, start: mid, end: big.end, pos: mid, rate: perConnRate(), fresh: true });
              big.end = mid;
            }
          }
        }
        if (segs.every((s) => s.pos >= s.end)) holdUntil = time + 2400;
      }
    }
    renderDemo();
    demoRaf = requestAnimationFrame(stepDemo);
  }

  slider.addEventListener("input", () => {
    targetConns = Math.max(1, Math.min(32, parseInt(slider.value, 10) || 8));
    connLabel.textContent = String(targetConns);
    resetDemo();
    if (still) {
      segs.forEach((s) => (s.pos = s.start + (s.end - s.start) * 0.64));
      renderDemo();
    }
  });

  pauseBtn.addEventListener("click", () => {
    paused = !paused;
    pauseBtn.textContent = paused ? "Resume" : "Pause";
    pauseBtn.classList.toggle("active", paused);
    renderDemo();
  });

  failoverBtn.addEventListener("click", () => {
    clearTimeout(failoverTimer);
    mirrorEl.textContent = `Mirror #${mirrorIdx} stalled — skipping...`;
    mirrorEl.classList.add("warn");
    segs.forEach((s) => { s.rate *= 0.25; });
    failoverTimer = setTimeout(() => {
      mirrorIdx = mirrorIdx === 1 ? 2 : 1;
      mirrorEl.textContent = `Mirror #${mirrorIdx} (auto-failover ok)`;
      mirrorEl.classList.remove("warn");
      segs.forEach((s) => { s.rate = perConnRate() * 1.15; s.fresh = true; });
    }, 850);
  });

  resetBtn.addEventListener("click", () => {
    paused = false;
    pauseBtn.textContent = "Pause";
    pauseBtn.classList.remove("active");
    resetDemo();
  });

  resetDemo();
  if (still) {
    segs.forEach((s) => (s.pos = s.start + (s.end - s.start) * 0.64));
    shownSpeed = 79.2;
    speedHistory.fill(79.2);
    renderDemo();
  } else {
    whenVisible(
      stage,
      () => { if (!demoRaf) { demoLast = 0; demoRaf = requestAnimationFrame(stepDemo); } },
      () => { cancelAnimationFrame(demoRaf); demoRaf = 0; },
    );
  }

  // ── 7. 1-vs-8 Speed Race inside Bento ──
  const slow = $("#race-slow");
  const slowT = $("#race-slow-t");
  const fastTrack = $("#race-fast");
  const fastT = $("#race-fast-t");
  const raceStatus = $("#race-status");
  const raceReplay = $("#race-replay");
  const parts = Array.from({ length: 8 }, () => {
    const p = document.createElement("div");
    p.className = "part";
    p.append(document.createElement("i"));
    fastTrack.append(p);
    return p.firstChild;
  });

  const SLOW_S = 11.5;
  let raceRaf = 0;
  let raceStart = 0;
  let partRates = [];

  function startRace() {
    raceStart = 0;
    partRates = parts.map(() => (1 / (SLOW_S / 5.5)) * (0.82 + Math.random() * 0.36));
    raceStatus.textContent = "Racing...";
  }

  function stepRace(time) {
    if (!raceStart) {
      raceStart = time;
      if (!partRates.length) partRates = parts.map(() => (1 / (SLOW_S / 5.5)) * (0.82 + Math.random() * 0.36));
    }
    const t = (time - raceStart) / 1000;
    const s = Math.min(1, t / SLOW_S);
    slow.style.width = `${s * 100}%`;
    slowT.textContent = `${Math.floor(s * 100)}%`;

    let f = 0;
    parts.forEach((p, i) => {
      const v = Math.min(1, t * partRates[i]);
      p.style.width = `${v * 100}%`;
      f += v / 8;
    });
    fastT.textContent = `${Math.floor(f * 100)}%`;
    fastT.classList.toggle("won", f >= 1);

    if (f >= 1 && s < 1) {
      raceStatus.textContent = `Download Fast finished at ${Math.floor(s * 100)}% browser progress`;
    } else if (s >= 1) {
      raceStatus.textContent = "Complete — restarting...";
      if (t > SLOW_S + 2.2) startRace();
    }
    raceRaf = requestAnimationFrame(stepRace);
  }

  raceReplay.addEventListener("click", () => {
    startRace();
    if (!raceRaf && !still) raceRaf = requestAnimationFrame(stepRace);
  });

  if (still) {
    slow.style.width = "19%";
    parts.forEach((p) => (p.style.width = "100%"));
    slowT.textContent = "19%";
    fastT.textContent = "100%";
    fastT.classList.add("won");
    raceStatus.textContent = "Download Fast finished at 19%";
  } else {
    whenVisible(
      $("#race"),
      () => { if (!raceRaf) { startRace(); raceRaf = requestAnimationFrame(stepRace); } },
      () => { cancelAnimationFrame(raceRaf); raceRaf = 0; },
    );
  }

  // Open Chrome setup details when clicking the Chrome card
  const chromeCard = $("#chrome-card");
  const chromeHowto = $("#chrome-howto");
  if (chromeCard && chromeHowto) {
    chromeCard.addEventListener("click", () => { chromeHowto.open = true; });
  }

  // ── 8. Linux Distro Switcher & One-Click Copy Buttons ──
  const distroTabs = $$("[data-distro]");
  const distroPanels = $$("[data-distro-panel]");
  distroTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      const key = tab.dataset.distro;
      distroTabs.forEach((t) => {
        const on = t === tab;
        t.classList.toggle("active", on);
        t.setAttribute("aria-selected", String(on));
      });
      distroPanels.forEach((p) => p.classList.toggle("active", p.dataset.distroPanel === key));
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
        btn.textContent = "Copied!";
        btn.classList.add("copied");
        setTimeout(() => { btn.textContent = "Copy"; btn.classList.remove("copied"); }, 1600);
      } catch {
        btn.textContent = "Select & Copy";
      }
    });
  });

  // ── 9. Interactive CLI Playground ──
  const CLI_SCENARIOS = {
    get: {
      cmd: "downloadfast get https://releases.ubuntu.com/24.04/ubuntu-24.04.1-desktop-amd64.iso",
      out: [
        "Probing server... range requests supported (5.7 GiB)",
        "Opening 8 connections -> ~/Downloads/Programs/ubuntu-24.04.1-desktop-amd64.iso",
        "[██████████████████████████████░░░░░░]  82%  41.8 MiB/s  ETA 0:24  (Ctrl+C pauses)",
        "<ok>✓ Saved cleanly. Progress persisted every second via SQLite.</ok>",
      ],
    },
    mirrors: {
      cmd: "downloadfast add https://mirror-a.example/debian.iso -m https://mirror-b.example/debian.iso -c 16 --sha256 e3b0c44298fc...",
      out: [
        "Queued #7 debian.iso (16 connections, 2 mirrors, SHA-256 verification enabled)",
        "<warn>! mirror-a.example timed out -> seamlessly switched to mirror-b.example</warn>",
        "Size check passed across mirrors (632.0 MiB)",
        "<ok>✓ SHA-256 matched e3b0c44298fc... -> ~/Downloads/Programs/debian.iso</ok>",
      ],
    },
    schedule: {
      cmd: "downloadfast config --limit 2M --parallel 2 --connections 8 --schedule 23:00-07:00",
      out: [
        "Updated settings in downloadfast.db:",
        "  speed_limit : 2 MiB/s",
        "  parallel    : 2 concurrent downloads",
        "  connections : 8 per file (max 8 per host)",
        "  schedule    : 23:00–07:00 daily window",
        "<ok>✓ Active instance reloaded over local IPC (127.0.0.1).</ok>",
      ],
    },
    daemon: {
      cmd: "downloadfast setup-browser && downloadfast daemon && downloadfast list --json",
      out: [
        "Registered native messaging host for Firefox, Edge, Chrome & Brave.",
        "Daemon running headless (IPC token written to ipc.json, user-readable only).",
        '[{"id":7,"name":"debian.iso","status":"done","speed_bps":0,"category":"Programs"}]',
      ],
    },
  };

  const cliScreen = $("#cli-screen");
  const cliTabs = $$("[data-cli]");
  const cliCopy = $("#cli-copy");
  let cliTimer = 0;
  let activeCliKey = "get";

  function formatLine(line) {
    if (line.startsWith("<ok>")) return `<span class="cli-ok">${line.slice(4, -5)}</span>`;
    if (line.startsWith("<warn>")) return `<span class="cli-warn">${line.slice(6, -7)}</span>`;
    return `<span class="cli-dim">${line.replace(/</g, "&lt;")}</span>`;
  }

  function renderCli(key) {
    clearInterval(cliTimer);
    activeCliKey = key;
    const s = CLI_SCENARIOS[key] || CLI_SCENARIOS.get;
    if (still) {
      cliScreen.innerHTML = `<span class="cli-prompt">$</span> ${s.cmd}\n\n${s.out.map(formatLine).join("\n")}`;
      return;
    }
    let idx = 0;
    let outIdx = 0;
    cliScreen.innerHTML = `<span class="cli-prompt">$</span> <span class="cli-caret"></span>`;
    cliTimer = setInterval(() => {
      if (idx < s.cmd.length) {
        idx = Math.min(s.cmd.length, idx + 3);
        cliScreen.innerHTML = `<span class="cli-prompt">$</span> ${s.cmd.slice(0, idx)}<span class="cli-caret"></span>`;
      } else if (outIdx < s.out.length) {
        outIdx++;
        const lines = s.out.slice(0, outIdx).map(formatLine).join("\n");
        cliScreen.innerHTML = `<span class="cli-prompt">$</span> ${s.cmd}\n\n${lines}<span class="cli-caret"></span>`;
      } else {
        clearInterval(cliTimer);
        const lines = s.out.map(formatLine).join("\n");
        cliScreen.innerHTML = `<span class="cli-prompt">$</span> ${s.cmd}\n\n${lines}\n\n<span class="cli-prompt">$</span> <span class="cli-caret"></span>`;
      }
    }, 32);
  }

  cliTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      cliTabs.forEach((t) => {
        const on = t === tab;
        t.classList.toggle("active", on);
        t.setAttribute("aria-selected", String(on));
      });
      renderCli(tab.dataset.cli);
    });
  });

  if (cliCopy) {
    cliCopy.addEventListener("click", async () => {
      const cmd = (CLI_SCENARIOS[activeCliKey] || CLI_SCENARIOS.get).cmd;
      try {
        await copyText(cmd);
        cliCopy.textContent = "Copied!";
        cliCopy.classList.add("copied");
        setTimeout(() => { cliCopy.textContent = "Copy cmd"; cliCopy.classList.remove("copied"); }, 1600);
      } catch {}
    });
  }

  if (still) {
    renderCli("get");
  } else {
    let cliBooted = false;
    whenVisible(
      $("#cli"),
      () => { if (!cliBooted) { cliBooted = true; renderCli("get"); } },
      () => {},
    );
  }
})();
