/*
  Fire button: a toggle with a canvas flame in its socket.
  Adapted from "Canvas Fire Button" by INSTALANDING.AI (https://instalanding.ai/prompt/canvas-fire-button),
  MIT licence. Trimmed to the button, the flame renderer and the ember engine; the playground,
  sound and decorative glow were removed.

  Markup: <button class="fb" type="button" data-off="..." data-on="..."></button>
  An optional child marked data-fb-icon (for example an <svg>) is shown between the flame and the label.
  Events: "firebutton:change" (detail.on), "firebutton:supercharge".
  Tap toggles; holding past 250 ms charges a ring, and a full 900 ms charge supercharges.
  The flame colours come from --flame-1..4 on :root and must be 6-digit hex.
*/
(() => {
  "use strict";

  const $ = (s, r = document) => r.querySelector(s);
  const clamp01 = (x) => Math.max(0, Math.min(1, x));
  const lerp = (a, b, u) => a + (b - a) * u;
  const now = () => performance.now() / 1000;
  const REDUCED = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const DPR = () => Math.min(2, window.devicePixelRatio || 1);
  const HOLD_DELAY = 0.25;
  const CHARGE = 0.9;

  function hash(a, b = 0) {
    const s = Math.sin(a * 127.1 + b * 311.7 + 17.3) * 43758.5453;
    return s - Math.floor(s);
  }
  function restart(el, cls) {
    el.classList.remove(cls);
    void el.offsetWidth;
    el.classList.add(cls);
  }

  const COLS = {};
  const rootStyle = getComputedStyle(document.documentElement);
  for (const k of ["flame-1", "flame-2", "flame-3", "flame-4"]) {
    COLS[k] = rootStyle.getPropertyValue("--" + k).trim() || "#ff9a2e";
  }

  function flamePath(ctx, cx, by, w, h, lean) {
    ctx.beginPath();
    ctx.moveTo(cx, by + w * 0.95);
    ctx.bezierCurveTo(cx - w * 1.35, by + w * 0.85, cx - w * 1.05 + lean * 0.25, by - h * 0.38, cx + lean, by - h);
    ctx.bezierCurveTo(cx + w * 1.05 + lean * 0.25, by - h * 0.38, cx + w * 1.35, by + w * 0.85, cx, by + w * 0.95);
    ctx.closePath();
  }
  function vgrad(ctx, y0, y1, stops) {
    const g = ctx.createLinearGradient(0, y0, 0, y1);
    for (const [o, c] of stops) g.addColorStop(o, c);
    return g;
  }
  // Appends alpha to a 6-digit hex to build the falloff.
  function radialSprite(c) {
    const sp = document.createElement("canvas");
    sp.width = sp.height = 64;
    const g = sp.getContext("2d");
    const gr = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    gr.addColorStop(0, c);
    gr.addColorStop(0.35, c + "b0");
    gr.addColorStop(1, c + "00");
    g.fillStyle = gr;
    g.fillRect(0, 0, 64, 64);
    return sp;
  }
  const FIRE_SPRITES = ["#fffbe8", "#fff1b8", COLS["flame-1"], COLS["flame-2"], COLS["flame-3"], COLS["flame-4"], "#7a1a06"].map(radialSprite);

  function drawFlame(b, t, a, hv, boost) {
    // Reduced motion freezes the idle flicker; the flame still grows and shrinks with state.
    if (REDUCED) t = 0;
    const cvs = b.canvas, ctx = b.ctx;
    const s = b.socketW * DPR() * 1.25;
    if (!s) return;
    const W = Math.round(s * 2.6), H = Math.round(s * 4.4);
    if (cvs.width !== W || cvs.height !== H) { cvs.width = W; cvs.height = H; }
    ctx.clearRect(0, 0, W, H);
    const sd = b.seed, cx = W / 2, by = H - s * 0.45;
    const flick = Math.sin(t * 9.1 + sd) * 0.5 + Math.sin(t * 14.3 + sd * 2.1) * 0.3 + Math.sin(t * 23.7 + sd * 0.7) * 0.2;
    const fullH = s * (1.3 + 1.0 * boost) * 1.05;
    const fullW = s * (0.3 + 0.1 * boost) * 1.05;
    const pilotH = s * (0.3 + 0.16 * hv), pilotW = s * (0.1 + 0.03 * hv);
    const Hh = lerp(pilotH, fullH, a) * (1 + 0.05 * Math.sin(t * 21.7 + sd * 2.3) + 0.04 * flick * (0.5 + a));
    const Ww = lerp(pilotW, fullW, a) * (1 + 0.04 * Math.sin(t * 7.7 + sd));
    const lean = s * (0.05 * Math.sin(t * 6.3 + sd) + 0.02 * flick) * (0.4 + a) + b.lean * s;
    const rot = (Math.sin(t * 17 + sd) * 0.6 + Math.sin(t * 29.3 + sd * 1.7) * 0.4) * 0.03 * (0.4 + a);

    ctx.save();
    ctx.translate(cx, by);
    ctx.rotate(rot);
    ctx.translate(-cx, -by);

    if (a > 0.01) {
      const gy = by - Hh * 0.4;
      const gr = Math.min(Hh * 0.9, W / 2, gy, H - gy);
      const g = ctx.createRadialGradient(cx, gy, 0, cx, gy, gr);
      g.addColorStop(0, `rgba(255,130,40,${(0.45 * a * (0.8 + 0.3 * boost)).toFixed(3)})`);
      g.addColorStop(0.5, `rgba(255,70,15,${(0.15 * a).toFixed(3)})`);
      g.addColorStop(1, "rgba(255,60,10,0)");
      ctx.fillStyle = g;
      ctx.fillRect(0, 0, W, H);
    }

    // The blue pilot light: all that shows while the button is off.
    ctx.globalCompositeOperation = "lighter";
    ctx.shadowColor = "rgba(90,120,220,0.9)";
    ctx.shadowBlur = s * 0.3;
    ctx.globalAlpha = 0.6 + 0.35 * (1 - a);
    flamePath(ctx, cx, by, lerp(pilotW, Ww * 0.6, a), lerp(pilotH, Hh * 0.2, a), lean * 0.3);
    ctx.fillStyle = vgrad(ctx, by + pilotW, by - pilotH, [[0, "#3b5bff"], [0.5, "#5b7be0"], [1, "rgba(170,190,255,0.2)"]]);
    ctx.fill();
    ctx.globalCompositeOperation = "source-over";

    if (a > 0.01) {
      for (let q = 0; q < 4; q++) {
        const side = [-0.55, 0.5, -0.2, 0.28][q];
        const lick = 0.5 + 0.5 * Math.sin(t * (5.1 + q * 2.3) + sd * 1.7 + q * 2.1);
        ctx.globalAlpha = a * (0.45 + 0.3 * lick);
        ctx.shadowColor = COLS["flame-3"];
        ctx.shadowBlur = s * 0.2;
        flamePath(ctx, cx + Ww * side, by + s * 0.02, Ww * (0.42 + 0.12 * lick), Hh * (0.45 + 0.45 * lick), lean * 1.6 + Ww * side * 0.9);
        ctx.fillStyle = vgrad(ctx, by, by - Hh, [[0, COLS["flame-4"]], [0.45, COLS["flame-3"]], [1, "rgba(255,150,60,0)"]]);
        ctx.fill();
      }
      const layers = [[COLS["flame-4"], 1.12, 0.96], [COLS["flame-3"], 0.98, 0.9], [COLS["flame-2"], 0.8, 0.76], [COLS["flame-1"], 0.6, 0.6]];
      layers.forEach(([c, wk, hk], i) => {
        const wob = 0.07 * Math.sin(t * (8.3 + i * 3.7) + sd + i * 1.3) + 0.04 * Math.sin(t * (19.1 + i * 5.3) + sd * 2 + i);
        ctx.globalAlpha = a * (i === 0 ? 0.6 : 0.72);
        ctx.shadowColor = c;
        ctx.shadowBlur = s * (0.22 + 0.14 * boost);
        flamePath(ctx, cx, by + s * 0.015 * i, Ww * wk, Hh * hk * (1 + wob), lean * (1.15 - i * 0.2));
        ctx.fillStyle = c;
        ctx.fill();
      });
      ctx.shadowBlur = 0;

      // Particles rising through the flame, hashed so the stream is stable between frames.
      if (!REDUCED) {
        ctx.globalCompositeOperation = "lighter";
        const RATE = 150, LIFE = 0.85;
        const j0 = Math.ceil((t - LIFE) * RATE), j1 = Math.floor(t * RATE);
        for (let j = j0; j <= j1; j++) {
          const k = sd * 7919 + j;
          const life = 0.4 + 0.45 * hash(k, 1);
          const u = (t - j / RATE) / life;
          if (u < 0 || u >= 1) continue;
          const wisp = hash(k, 7) < 0.14;
          const rise = Math.pow(u, 0.85) * (wisp ? 1.35 : 1);
          const side = (hash(k, 2) - 0.5) * 2;
          const px = cx + lean * rise * 1.4 + side * Ww * 0.85 * (1 - Math.min(1, rise) * 0.85)
            + Math.sin(t * 7.3 + hash(k, 3) * 6.28 + u * 5) * s * 0.07 * u;
          const py = by - Hh * 1.02 * rise * (0.85 + 0.3 * hash(k, 4));
          const r = Ww * (wisp ? 0.5 : 1.15) * (1 - 0.72 * u) * (0.7 + 0.5 * hash(k, 5));
          const ci = Math.min(FIRE_SPRITES.length - 1, 2 + Math.floor(u * 4.5 + hash(k, 6) * 0.9));
          ctx.globalAlpha = a * Math.pow(1 - u, 1.1) * clamp01(u * 3) * 0.42;
          ctx.drawImage(FIRE_SPRITES[ci], px - r, py - r, r * 2, r * 2);
        }
        ctx.globalCompositeOperation = "source-over";
      }

      ctx.globalAlpha = a * 0.85;
      ctx.shadowColor = "#fff4c9";
      ctx.shadowBlur = s * 0.16;
      flamePath(ctx, cx, by + s * 0.07, Ww * 0.28, Hh * 0.26, lean * 0.4);
      ctx.fillStyle = vgrad(ctx, by + Ww * 0.4, by - Hh * 0.34, [[0, "#ffffff"], [0.6, "#fff4c9"], [1, COLS["flame-1"]]]);
      ctx.fill();
      ctx.shadowBlur = 0;
    }
    ctx.restore();
    ctx.globalAlpha = 1;
  }

  // Embers: one fixed full-viewport canvas, particles kept in page coordinates.
  const emCanvas = document.createElement("canvas");
  emCanvas.className = "fb-embers";
  emCanvas.setAttribute("aria-hidden", "true");
  document.body.append(emCanvas);
  const emCtx = emCanvas.getContext("2d");
  const EM_COLORS = ["#ffe08a", "#ffd36b", "#ffb238", "#ff8a1f", "#ff5a1f", "#ff3d0a"];
  const GLOW = Object.fromEntries(EM_COLORS.map((c) => [c, radialSprite(c)]));
  const particles = [];
  const MAX_PARTICLES = REDUCED ? 120 : 700;

  // Checked every drawn frame: the device pixel ratio can change without a resize event.
  function sizeEmbers() {
    const d = DPR();
    const w = Math.round(innerWidth * d), h = Math.round(innerHeight * d);
    if (emCanvas.width !== w || emCanvas.height !== h) { emCanvas.width = w; emCanvas.height = h; }
  }
  sizeEmbers();
  addEventListener("resize", sizeEmbers);

  const pick = () => EM_COLORS[Math.floor(Math.random() * EM_COLORS.length)];
  function socketPoint(b, yf) {
    const r = b.socket.getBoundingClientRect();
    return { x: r.left + r.width / 2 + scrollX, y: r.top + r.height * yf + scrollY };
  }
  function addParticle(p) {
    if (particles.length >= MAX_PARTICLES) particles.shift();
    particles.push({ age: 0, wob: Math.random() * 6.28, ...p });
  }
  function emberBurst(b, power) {
    const o = socketPoint(b, 0.35);
    const count = Math.round(26 * power * (REDUCED ? 0.3 : 1));
    for (let i = 0; i < count; i++) {
      const ang = -Math.PI / 2 + (Math.random() - 0.5) * 2.4;
      const sp = (1.2 + Math.random() * 3.6) * power;
      addParticle({
        x: o.x + (Math.random() - 0.5) * 10, y: o.y, vx: Math.cos(ang) * sp, vy: Math.sin(ang) * sp,
        lift: -0.02, sway: 0.05, max: 45 + Math.random() * 55 * power, r: 0.8 + Math.random() * 2.2, c: pick(),
      });
    }
  }
  function smokePuff(b) {
    const o = socketPoint(b, 0.4);
    for (let i = 0; i < 9; i++) {
      addParticle({
        smoke: true, x: o.x + (Math.random() - 0.5) * 14, y: o.y, vx: (Math.random() - 0.5) * 0.5, vy: -0.5 - Math.random() * 0.8,
        lift: -0.004, sway: 0.03, max: 70 + Math.random() * 40, r: 4 + Math.random() * 5,
      });
    }
  }
  function trickle(b) {
    const o = socketPoint(b, 0.25);
    addParticle({
      x: o.x + (Math.random() - 0.5) * 12, y: o.y, vx: (Math.random() - 0.5) * 0.6, vy: -0.6 - Math.random() * 1.1,
      lift: -0.012, sway: 0.04, max: 55 + Math.random() * 45, r: 0.7 + Math.random() * 1.5, c: pick(),
    });
  }
  let emberDirty = false;
  function stepEmbers(dt) {
    // Nothing alive and nothing left on the canvas: skip the full-viewport clear.
    if (!particles.length && !emberDirty) return;
    emberDirty = particles.length > 0;
    sizeEmbers();
    const d = DPR(), f = dt * 60;
    emCtx.setTransform(1, 0, 0, 1, 0, 0);
    emCtx.clearRect(0, 0, emCanvas.width, emCanvas.height);
    emCtx.setTransform(d, 0, 0, d, -scrollX * d, -scrollY * d);
    for (let i = particles.length - 1; i >= 0; i--) {
      const p = particles[i];
      const n = p.age * 60;
      p.age += dt;
      p.vx *= Math.pow(0.985, f);
      p.x += p.vx * f + p.sway * 6.3 * Math.sin(p.wob + 0.14 * n) * f;
      p.vy += p.lift * f;
      p.y += p.vy * f;
      const u = (p.age * 60) / p.max;
      if (u >= 1) { particles.splice(i, 1); continue; }
      const fade = (1 - u) * Math.min(1, u * 8);
      if (p.smoke) {
        emCtx.globalCompositeOperation = "source-over";
        emCtx.globalAlpha = fade * 0.18;
        emCtx.fillStyle = "#7d8692";
        emCtx.beginPath();
        emCtx.arc(p.x, p.y, p.r * (1 + u * 2.5), 0, 6.283);
        emCtx.fill();
      } else {
        emCtx.globalCompositeOperation = "lighter";
        const halo = p.r * 7;
        emCtx.globalAlpha = fade * 0.55;
        emCtx.drawImage(GLOW[p.c], p.x - halo / 2, p.y - halo / 2, halo, halo);
        emCtx.globalAlpha = fade;
        emCtx.fillStyle = p.c;
        emCtx.beginPath();
        emCtx.arc(p.x, p.y, Math.max(0.1, p.r * (0.9 - u * 0.4)), 0, 6.283);
        emCtx.fill();
      }
    }
    emCtx.globalAlpha = 1;
    emCtx.globalCompositeOperation = "source-over";
  }

  let seedN = 0;
  class FireButton {
    constructor(el) {
      this.el = el;
      this.seed = ++seedN;
      // An element marked data-fb-icon in the markup is kept and shown before the label.
      const icon = el.querySelector("[data-fb-icon]");
      el.innerHTML = `
        <span class="fb-wave" aria-hidden="true"></span>
        <span class="fb-body">
          <span class="fb-socket" aria-hidden="true">
            <canvas class="fb-flame"></canvas>
            <svg class="fb-charge" viewBox="0 0 100 100"><circle cx="50" cy="50" r="47" pathLength="1"></circle></svg>
          </span>
          <span class="fb-label"><span class="fb-label-off"></span><span class="fb-label-on"></span></span>
        </span>`;
      this.body = $(".fb-body", el);
      this.wave = $(".fb-wave", el);
      this.socket = $(".fb-socket", el);
      // Measured on resize only, so the frame loop never forces a layout.
      this.socketW = 0;
      new ResizeObserver(([e]) => { this.socketW = e.contentRect.width; }).observe(this.socket);
      this.canvas = $(".fb-flame", el);
      this.ctx = this.canvas.getContext("2d");
      if (icon) $(".fb-label", el).before(icon);
      this.lblOff = $(".fb-label-off", el);
      this.lblOn = $(".fb-label-on", el);
      this.lblOff.textContent = el.dataset.off || "Start";
      this.lblOn.textContent = el.dataset.on || "Started";

      this.on = el.getAttribute("aria-pressed") === "true";
      el.setAttribute("aria-pressed", String(this.on));
      el.setAttribute("aria-label", this.on ? this.lblOn.textContent : this.lblOff.textContent);
      this.lit = this.on ? 1 : 0;
      this.hoverTarget = 0;
      this.hover = 0;
      this.boost = 0;
      this.charge = 0;
      this.lean = 0;
      this.visible = false;
      this.pressing = false;
      this.charging = false;
      this.superDone = false;
      this.nextTrickle = 0;
      this.bind();
    }
    emit(type, detail) {
      this.el.dispatchEvent(new CustomEvent(type, { bubbles: true, detail }));
    }
    set(on) {
      on = !!on;
      if (on === this.on) return;
      this.on = on;
      this.el.setAttribute("aria-pressed", String(on));
      this.el.setAttribute("aria-label", on ? this.lblOn.textContent : this.lblOff.textContent);
      if (on) this.ignite();
      else smokePuff(this);
      this.emit("firebutton:change", { on });
    }
    toggle() { this.set(!this.on); }
    ignite() {
      this.el.style.setProperty("--wave-scale", "1.3");
      restart(this.wave, "go");
      emberBurst(this, 1);
    }
    supercharge() {
      const wasOff = !this.on;
      this.boost = 1;
      if (wasOff) {
        this.on = true;
        this.el.setAttribute("aria-pressed", "true");
        this.el.setAttribute("aria-label", this.lblOn.textContent);
      }
      this.el.style.setProperty("--wave-scale", "1.41");
      restart(this.wave, "go");
      emberBurst(this, 1.9);
      if (!REDUCED) restart(this.el, "is-shaking");
      this.emit("firebutton:supercharge", {});
      if (wasOff) this.emit("firebutton:change", { on: true });
    }

    down() {
      if (this.pressing) return;
      this.pressing = true;
      this.superDone = false;
      this.downAt = now();
      this.el.classList.add("is-pressing");
      this.holdTimer = setTimeout(() => {
        this.charging = true;
        this.chargeStart = now();
        this.el.classList.add("is-charging");
      }, HOLD_DELAY * 1000);
    }
    up(cancel = false) {
      if (!this.pressing) return;
      clearTimeout(this.holdTimer);
      const quick = !this.charging && !this.superDone && now() - this.downAt < HOLD_DELAY;
      this.pressing = false;
      this.charging = false;
      this.el.classList.remove("is-pressing", "is-charging");
      if (quick && !cancel) this.toggle();
    }
    bind() {
      const el = this.el;
      el.addEventListener("pointerdown", (e) => {
        if (e.button !== 0) return;
        el.setPointerCapture(e.pointerId);
        this.down();
      });
      el.addEventListener("pointerup", () => this.up());
      el.addEventListener("pointercancel", () => this.up(true));
      el.addEventListener("lostpointercapture", () => this.up(true));
      el.addEventListener("keydown", (e) => {
        if (e.key !== " " && e.key !== "Enter") return;
        e.preventDefault();
        if (!e.repeat) { this.keyed = true; this.down(); }
      });
      el.addEventListener("keyup", (e) => {
        if (e.key !== " " && e.key !== "Enter") return;
        e.preventDefault();
        this.up();
      });
      el.addEventListener("blur", () => { this.up(true); this.hoverTarget = 0; });
      el.addEventListener("focus", () => { if (el.matches(":focus-visible")) this.hoverTarget = 1; });
      // Assistive technology sends a bare click with no pointer or key events.
      el.addEventListener("click", (e) => { if (e.detail === 0 && !this.keyed) this.toggle(); this.keyed = false; });
      el.addEventListener("pointerenter", () => (this.hoverTarget = 1));
      el.addEventListener("pointerleave", () => { this.hoverTarget = 0; this.body.style.translate = ""; });
      el.addEventListener("pointermove", (e) => {
        if (REDUCED) return;
        const r = el.getBoundingClientRect();
        const mx = ((e.clientX - (r.left + r.width / 2)) / r.width) * 10;
        const my = ((e.clientY - (r.top + r.height / 2)) / r.height) * 6;
        this.body.style.translate = `${mx.toFixed(1)}px ${my.toFixed(1)}px`;
        this.lean = mx / 140;
      });
    }

    update(t, dt) {
      if (this.charging) {
        this.charge = clamp01((now() - this.chargeStart) / CHARGE);
        if (this.charge >= 1) {
          this.charging = false;
          this.superDone = true;
          this.el.classList.remove("is-charging");
          this.charge = 0;
          this.supercharge();
        } else if (t >= this.nextTrickle && Math.random() < this.charge * 0.7) {
          trickle(this);
          this.nextTrickle = t + 1 / 60;
        }
      } else this.charge = Math.max(0, this.charge - dt * 4);
      this.el.style.setProperty("--charge", this.charge.toFixed(3));

      const k = 1 - Math.exp(-dt / 0.18);
      this.lit += ((this.on ? 1 : 0) - this.lit) * k;
      this.hover += (this.hoverTarget - this.hover) * (1 - Math.exp(-dt / 0.1));
      this.boost *= Math.exp(-dt * 2.2);
      if (!this.hoverTarget) this.lean *= Math.exp(-dt * 4);

      if (this.on && this.visible && !this.pressing && t >= this.nextTrickle) {
        this.nextTrickle = t + 0.14;
        if (Math.random() < 0.3 * (REDUCED ? 0.3 : 1)) trickle(this);
      }
      if (this.visible) drawFlame(this, t, this.lit, this.hover, this.boost + this.charge * 0.5);
    }
  }

  const buttons = [];
  const visObserver = new IntersectionObserver((entries) => {
    for (const e of entries) if (e.target.__fb) e.target.__fb.visible = e.isIntersecting;
  }, { rootMargin: "240px 0px" });

  window.FireButton = {
    upgradeAll(root = document) {
      const made = [...root.querySelectorAll(".fb")].filter((el) => !el.__fb).map((el) => (el.__fb = new FireButton(el)));
      made.forEach((b) => { buttons.push(b); visObserver.observe(b.el); });
      return made;
    },
  };

  let last = now();
  function frame() {
    const t = now();
    const dt = Math.min(0.05, t - last);
    last = t;
    for (const b of buttons) b.update(t, dt);
    stepEmbers(dt);
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
})();
