// ═══════════════════════════════════════════════════════════════════════════
// Wasmic — Visualizer
// Dual-canvas renderer:
//   - trace-canvas: "execution trace" line following opcodes in order,
//                   with neon glow, particle sparks on note triggers.
//   - bg-canvas: subtle ambient particle field.
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Colour palette matching the five instruments.
 */
const COLORS = {
  lead:       '#00FFFF',
  bass:       '#FF00FF',
  pad:        '#FFFF00',
  arpeggio:   '#00FF00',
  percussion: '#BF40FF',
};

/**
 * Maps instrument names to their neon colour.
 */
function instColor(inst) {
  return COLORS[inst] || '#FFFFFF';
}

// ── Background particle system ───────────────────────────────────────────

class BgParticles {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
    this.particles = [];
    this.resize();
    this._animate = this._animate.bind(this);
  }

  resize() {
    this.canvas.width = window.innerWidth;
    this.canvas.height = window.innerHeight;
    // Seed slow-moving ambient particles
    const count = Math.floor((this.canvas.width * this.canvas.height) / 12000);
    this.particles = [];
    for (let i = 0; i < count; i++) {
      this.particles.push({
        x: Math.random() * this.canvas.width,
        y: Math.random() * this.canvas.height,
        r: Math.random() * 1.5 + 0.5,
        vx: (Math.random() - 0.5) * 0.2,
        vy: (Math.random() - 0.5) * 0.2,
        alpha: Math.random() * 0.5 + 0.2,
      });
    }
  }

  start() {
    this.running = true;
    requestAnimationFrame(this._animate);
  }

  /** Emit a burst of coloured particles at (x, y). */
  burst(x, y, color, count = 8) {
    for (let i = 0; i < count; i++) {
      const angle = (Math.PI * 2 * i) / count + Math.random() * 0.5;
      const speed = 2 + Math.random() * 4;
      this.particles.push({
        x, y,
        r: 1.5 + Math.random() * 2,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        alpha: 1.0,
        color,
        life: 1.0,
        decay: 0.02 + Math.random() * 0.04,
      });
    }
  }

  _animate() {
    if (!this.running) return;
    const ctx = this.ctx;
    const w = this.canvas.width;
    const h = this.canvas.height;

    ctx.clearRect(0, 0, w, h);

    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i];
      p.x += p.vx;
      p.y += p.vy;

      // Decay burst particles
      if (p.life !== undefined) {
        p.life -= p.decay;
        if (p.life <= 0) {
          this.particles.splice(i, 1);
          continue;
        }
      }

      // Wrap ambient particles
      if (p.x < 0) p.x = w;
      if (p.x > w) p.x = 0;
      if (p.y < 0) p.y = h;
      if (p.y > h) p.y = 0;

      const alpha = p.life !== undefined ? p.life * p.alpha : p.alpha;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
      ctx.fillStyle = p.color || '#5566aa';
      ctx.globalAlpha = alpha;
      ctx.fill();
    }
    ctx.globalAlpha = 1.0;

    requestAnimationFrame(this._animate);
  }

  stop() {
    this.running = false;
  }
}

// ── Execution trace canvas ────────────────────────────────────────────────

/**
 * Draws a "trace line" that progresses through the opcode sequence,
 * with a glowing cursor and occasional opcode label pop-ups.
 */
export class Visualizer {
  /**
   * @param {HTMLCanvasElement} traceCanvas — execution trace display
   * @param {HTMLCanvasElement} bgCanvas — background particles
   */
  constructor(traceCanvas, bgCanvas) {
    this.canvas = traceCanvas;
    this.ctx = traceCanvas.getContext('2d');
    this.bgParticles = new BgParticles(bgCanvas);

    /** @type {NoteEvent[]} */
    this.events = [];
    /** @type {number} current event index */
    this.currentIdx = -1;

    /** @type {boolean} */
    this.running = false;
    /** @type {boolean} */
    this.paused = false;

    // Sparks that we animate after a note fires
    this.sparks = [];
    this.opcodeLabels = [];

    this._drawLoop = this._drawLoop.bind(this);
  }

  resize() {
    const dpr = window.devicePixelRatio || 1;
    const rect = this.canvas.getBoundingClientRect();
    this.canvas.width = rect.width * dpr;
    this.canvas.height = rect.height * dpr;
    this.ctx.scale(dpr, dpr);
    this.displayWidth = rect.width;
    this.displayHeight = rect.height;
    this.bgParticles.resize();
  }

  loadEvents(events) {
    this.events = events;
    this.currentIdx = -1;
    this.sparks = [];
    this.opcodeLabels = [];
  }

  start() {
    this.running = true;
    this.paused = false;
    this.bgParticles.start();
    requestAnimationFrame(this._drawLoop);
  }

  pause() {
    this.running = false;
    this.paused = true;
  }

  resume() {
    this.running = true;
    this.paused = false;
    this.bgParticles.start();
    requestAnimationFrame(this._drawLoop);
  }

  stop() {
    this.running = false;
    this.paused = false;
    this.currentIdx = -1;
    this.sparks = [];
    this.opcodeLabels = [];
    this.bgParticles.stop();
    this._drawFrame(); // blank canvas
  }

  /**
   * Called by AudioEngine when a note fires.
   * @param {NoteEvent} event
   * @param {number} idx
   */
  onNote(event, idx) {
    this.currentIdx = idx;

    // Calculate trace head position
    if (this.events.length > 0) {
      const progress = idx / this.events.length;
      const x = 20 + progress * (this.displayWidth - 40);
      const y = this.displayHeight / 2;

      // Background particle burst
      const color = instColor(event.instrument);
      this.bgParticles.burst(x + 30, window.innerHeight / 2, color, 8);

      // Spark on trace canvas
      this.sparks.push({
        x, y,
        color,
        life: 1.0,
        count: 12,
        spread: 20,
      });

      // Opcode label pop-up
      this.opcodeLabels.push({
        x, y: y - 15,
        text: event.opcode_mnemonic,
        color,
        life: 1.0,
      });
    }
  }

  // ── Render loop ──────────────────────────────────────────────────────

  _drawLoop() {
    if (!this.running) return;
    this._drawFrame();
    requestAnimationFrame(this._drawLoop);
  }

  _drawFrame() {
    const ctx = this.ctx;
    const w = this.displayWidth || this.canvas.width;
    const h = this.displayHeight || this.canvas.height;

    ctx.clearRect(0, 0, w, h);

    // ── Background grid lines ──
    ctx.strokeStyle = 'rgba(34, 34, 85, 0.5)';
    ctx.lineWidth = 1;
    for (let x = 0; x < w; x += 40) {
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, h);
      ctx.stroke();
    }
    ctx.strokeStyle = 'rgba(34, 34, 85, 0.3)';
    for (let y = 0; y < h; y += 30) {
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    }

    if (this.events.length === 0) return;

    const padding = 20;
    const drawWidth = w - padding * 2;
    const midY = h / 2;

    // ── Trace line ──
    // Draw a polyline connecting all note pitches (normalised to canvas height)
    ctx.beginPath();
    let firstPoint = true;
    for (let i = 0; i < this.events.length; i++) {
      const ev = this.events[i];
      const x = padding + (i / this.events.length) * drawWidth;
      // Normalise MIDI to y: higher midi → higher on screen (lower y)
      const yNorm = 1.0 - (ev.midi / 127);
      const y = padding + yNorm * (h - padding * 2);

      if (firstPoint) {
        ctx.moveTo(x, y);
        firstPoint = false;
      } else {
        ctx.lineTo(x, y);
      }
    }
    ctx.strokeStyle = 'rgba(0, 255, 255, 0.25)';
    ctx.lineWidth = 1;
    ctx.stroke();

    // ── Instrument-coloured segments (draw a second pass for colour) ──
    if (this.events.length > 1) {
      for (let i = 1; i < this.events.length; i += Math.max(1, Math.floor(this.events.length / 2000))) {
        const ev = this.events[i];
        const prev = this.events[i - 1];
        const x1 = padding + ((i - 1) / this.events.length) * drawWidth;
        const x2 = padding + (i / this.events.length) * drawWidth;
        const y1 = padding + (1.0 - prev.midi / 127) * (h - padding * 2);
        const y2 = padding + (1.0 - ev.midi / 127) * (h - padding * 2);

        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.strokeStyle = instColor(ev.instrument);
        ctx.globalAlpha = 0.3;
        ctx.lineWidth = 1;
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1.0;

    // ── Trace head (playback cursor) ──
    if (this.currentIdx >= 0 && this.currentIdx < this.events.length) {
      const ev = this.events[this.currentIdx];
      const cx = padding + (this.currentIdx / this.events.length) * drawWidth;
      const cy = padding + (1.0 - ev.midi / 127) * (h - padding * 2);
      const color = instColor(ev.instrument);

      // Glow
      const glow = ctx.createRadialGradient(cx, cy, 2, cx, cy, 12);
      glow.addColorStop(0, color);
      glow.addColorStop(1, 'transparent');
      ctx.fillStyle = glow;
      ctx.beginPath();
      ctx.arc(cx, cy, 12, 0, Math.PI * 2);
      ctx.fill();

      // Cursor dot
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.arc(cx, cy, 4, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = '#fff';
      ctx.lineWidth = 1;
      ctx.stroke();
    }

    // ── Sparks ──
    for (let i = this.sparks.length - 1; i >= 0; i--) {
      const s = this.sparks[i];
      s.life -= 0.03;
      if (s.life <= 0) {
        this.sparks.splice(i, 1);
        continue;
      }

      for (let j = 0; j < s.count; j++) {
        const angle = (Math.PI * 2 * j) / s.count;
        const dist = s.spread * (1 - s.life);
        const sx = s.x + Math.cos(angle) * dist;
        const sy = s.y + Math.sin(angle) * dist;
        ctx.fillStyle = s.color;
        ctx.globalAlpha = s.life;
        ctx.beginPath();
        ctx.arc(sx, sy, 1.5, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    ctx.globalAlpha = 1.0;

    // ── Opcode labels ──
    for (let i = this.opcodeLabels.length - 1; i >= 0; i--) {
      const lbl = this.opcodeLabels[i];
      lbl.life -= 0.015;
      lbl.y -= 0.3; // float upward
      if (lbl.life <= 0) {
        this.opcodeLabels.splice(i, 1);
        continue;
      }
      ctx.fillStyle = lbl.color;
      ctx.globalAlpha = lbl.life;
      ctx.font = '10px "Courier New", monospace';
      ctx.fillText(lbl.text, lbl.x, lbl.y);
    }
    ctx.globalAlpha = 1.0;
  }
}
