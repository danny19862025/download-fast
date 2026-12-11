// Download Fast website: starfield, scroll reveals, the live segmented-download demo,
// the one-connection vs eight-connection race, and the tilting screenshot.
(() => {
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const $ = (s) => document.querySelector(s);

  // ── Starfield (twinkling, gently drifting) ──
  const canvas = $("#stars");
  const ctx = canvas.getContext("2d");
  let stars = [];
  function sizeStars() {
    const dpr = Math.min(devicePixelRatio || 1, 2);
    canvas.width = innerWidth * dpr;
    canvas.height = innerHeight * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const n = Math.round((innerWidth * innerHeight) / 7000);
    stars = Array.from({ length: n }, () => ({
      x: Math.random() * innerWidth,
      y: Math.random() * innerHeight,
      r: Math.random() * 1.2 + 0.2,
      a: Math.random() * 0.6 + 0.15,
      t: Math.random() * Math.PI * 2,
      s: Math.random() * 0.8 + 0.2,
    }));
  }
  function drawStars(time) {
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    const shift = scrollY * 0.05;
    for (const st of stars) {
      const tw = still ? 1 : 0.65 + 0.35 * Math.sin(st.t + time * 0.001 * st.s);
      const y = (((st.y - shift * st.s) % innerHeight) + innerHeight) % innerHeight;
      ctx.globalAlpha = st.a * tw;
      ctx.fillStyle = "#e6edf5";
      ctx.beginPath();
      ctx.arc(st.x, y, st.r, 0, Math.PI * 2);
      ctx.fill();
    }
    if (!still) requestAnimationFrame(drawStars);
  }
  sizeStars();
  addEventListener("resize", sizeStars);
  requestAnimationFrame(drawStars);
  if (still) addEventListener("scroll", () => drawStars(0), { passive: true });

  // ── Navigation border once scrolled ──
  const nav = $(".nav");
  const onScroll = () => nav.classList.toggle("scrolled", scrollY > 10);
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  // ── Reveal on scroll, staggered within each group ──
  const revealer = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        e.target.classList.add("in");
        revealer.unobserve(e.target);
      }
    },
    { threshold: 0.12, rootMargin: "0px 0px -40px 0px" },
  );
  document.querySelectorAll(".reveal").forEach((el) => {
    const siblings = [...el.parentElement.children].filter((c) => c.classList.contains("reveal"));
    el.style.setProperty("--d", `${Math.min(siblings.indexOf(el), 6) * 0.09}s`);
    revealer.observe(el);
  });

  // When something is on screen, run it; pause it otherwise.
  function whenVisible(el, start, stop) {
    new IntersectionObserver(([e]) => (e.isIntersecting ? start() : stop()), { threshold: 0.2 }).observe(el);
  }

  // ── Live demo: one file over 8 connections, re-split as parts finish ──
  const SIZE_MB = 1434; // 1.4 GB
  const RUN_SECONDS = 15;
  const bar = $("#segbar");
  const doneEl = $("#demo-done");
  const speedEl = $("#demo-speed");
  const connsEl = $("#demo-conns");
  let segs = [];
  let nextId = 0;
  let demoRaf = 0;
  let demoLast = 0;
  let holdUntil = 0;
  let shownSpeed = 0;

  function connectionRate() {
    // Each connection gets its own speed, as with a real server.
    return (1 / RUN_SECONDS / 8) * (0.6 + Math.random() * 0.8);
  }
  function resetDemo() {
    segs = Array.from({ length: 8 }, (_, i) => ({ id: nextId++, start: i / 8, end: (i + 1) / 8, pos: i / 8, rate: connectionRate(), fresh: false }));
    bar.replaceChildren();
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
        el.append(document.createElement("div"));
        el.firstChild.className = "done";
        bar.append(el);
      }
      el.style.left = `${s.start * 100}%`;
      el.style.width = `${(s.end - s.start) * 100}%`;
      el.firstChild.style.width = `${((s.pos - s.start) / (s.end - s.start)) * 100}%`;
      el.classList.toggle("active", s.pos < s.end);
      if (s.fresh) {
        el.classList.remove("fresh");
        void el.offsetWidth;
        el.classList.add("fresh");
        s.fresh = false;
      }
    }
    for (const el of [...bar.children]) if (!seen.has(el.dataset.id)) el.remove();
    const done = segs.reduce((a, s) => a + (s.pos - s.start), 0);
    const active = segs.filter((s) => s.pos < s.end);
    const speed = active.reduce((a, s) => a + s.rate, 0) * SIZE_MB;
    shownSpeed += (speed - shownSpeed) * 0.08;
    doneEl.textContent = done >= 0.999 ? "1.4 GB" : `${Math.round(done * SIZE_MB).toLocaleString()} MB`;
    speedEl.textContent = shownSpeed.toFixed(1);
    connsEl.textContent = active.length;
  }
  function stepDemo(time) {
    const dt = Math.min((time - (demoLast || time)) / 1000, 0.05);
    demoLast = time;
    if (holdUntil) {
      if (time > holdUntil) {
        holdUntil = 0;
        resetDemo();
      }
    } else {
      for (const s of segs) {
        if (s.pos >= s.end) continue;
        s.rate += (connectionRate() - s.rate) * 0.02; // speeds wander a little
        s.pos = Math.min(s.end, s.pos + s.rate * dt);
        if (s.pos >= s.end) {
          // This connection is free: take over half of the biggest part still left.
          const big = segs.filter((o) => o.pos < o.end).sort((a, b) => b.end - b.pos - (a.end - a.pos))[0];
          if (big && big.end - big.pos > 0.012) {
            const mid = big.pos + (big.end - big.pos) / 2;
            segs.push({ id: nextId++, start: mid, end: big.end, pos: mid, rate: connectionRate(), fresh: true });
            big.end = mid;
          }
        }
      }
      if (segs.every((s) => s.pos >= s.end)) holdUntil = time + 2200;
    }
    renderDemo();
    demoRaf = requestAnimationFrame(stepDemo);
  }
  resetDemo();
  if (still) {
    segs.forEach((s) => (s.pos = s.start + (s.end - s.start) * 0.6));
    renderDemo();
  } else {
    whenVisible(
      $(".demo"),
      () => { if (!demoRaf) { demoLast = 0; demoRaf = requestAnimationFrame(stepDemo); } },
      () => { cancelAnimationFrame(demoRaf); demoRaf = 0; },
    );
  }

  // ── Race: one connection against eight ──
  const slow = $("#race-slow");
  const slowT = $("#race-slow-t");
  const fastTrack = $("#race-fast");
  const fastT = $("#race-fast-t");
  const parts = Array.from({ length: 8 }, () => {
    const p = document.createElement("div");
    p.className = "part";
    p.append(document.createElement("i"));
    fastTrack.append(p);
    return p.firstChild;
  });
  const SLOW_S = 12;
  let raceRaf = 0;
  let raceStart = 0;
  let partRates = [];
  function stepRace(time) {
    if (!raceStart) {
      raceStart = time;
      // Together the eight parts finish about 5 to 6 times sooner.
      partRates = parts.map(() => 1 / (SLOW_S / 5.5) * (0.8 + Math.random() * 0.4));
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
    if (s >= 1 && t > SLOW_S + 2) raceStart = 0; // run it again
    raceRaf = requestAnimationFrame(stepRace);
  }
  if (still) {
    slow.style.width = "18%";
    parts.forEach((p) => (p.style.width = "100%"));
    slowT.textContent = "18%";
    fastT.textContent = "100%";
  } else {
    whenVisible(
      $("#race"),
      () => { if (!raceRaf) { raceStart = 0; raceRaf = requestAnimationFrame(stepRace); } },
      () => { cancelAnimationFrame(raceRaf); raceRaf = 0; },
    );
  }

  // ── Screenshot: flattens as it scrolls in, tilts toward the pointer ──
  const win = $("#tilt");
  if (!still) {
    let pointer = { x: 0, y: 0 };
    const update = () => {
      const r = win.getBoundingClientRect();
      const centre = (r.top + r.height / 2 - innerHeight / 2) / innerHeight; // -0.5 … 0.5 around the middle
      const rx = Math.max(-2, Math.min(12, centre * 18)) + pointer.y * -4;
      win.style.setProperty("--rx", `${rx}deg`);
      win.style.setProperty("--ry", `${pointer.x * 5}deg`);
    };
    addEventListener("scroll", update, { passive: true });
    win.addEventListener("mousemove", (e) => {
      const r = win.getBoundingClientRect();
      pointer = { x: (e.clientX - r.left) / r.width - 0.5, y: (e.clientY - r.top) / r.height - 0.5 };
      update();
    });
    win.addEventListener("mouseleave", () => { pointer = { x: 0, y: 0 }; update(); });
    update();
  }
})();
