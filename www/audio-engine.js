// ═══════════════════════════════════════════════════════════════════════════
// Wasmic — Audio Engine
// Web Audio API–based synthesiser with five instrument channels:
// Lead Synth, Bass, Pad/Chords, Arpeggio, and Percussion/Drums.
//
// Uses a look-ahead scheduler pattern for precise timing.
// ═══════════════════════════════════════════════════════════════════════════

/**
 * Audio engine that schedules NoteEvents in real time using
 * five independent mono-timbral synthesiser voices.
 */
export class AudioEngine {
  constructor() {
    /** @type {AudioContext|null} */
    this.ctx = null;
    /** @type {GainNode|null} */
    this.masterGain = null;
    /** @type {number} beats per minute */
    this.bpm = 120;
    /** @type {number} master volume 0-1 */
    this.volume = 0.7;

    /** @type {NoteEvent[]} */
    this.events = [];
    /** @type {number} next event index to schedule */
    this.nextIdx = 0;
    /** @type {number} playback start time (ctx.currentTime) */
    this.startTime = 0;
    /** @type {boolean} */
    this.running = false;
    /** @type {boolean} */
    this.paused = false;
    /** @type {number} where we paused (seconds into playback) */
    this.pauseOffset = 0;
    /** @type {number|null} scheduler timer id */
    this.timerId = null;

    /** @type {function(NoteEvent, number):void} note callback */
    this._onNote = null;
    /** @type {function():void} */
    this._onEnd = null;

    // Bound method for requestAnimationFrame scheduler loop
    this._scheduleLoop = this._scheduleLoop.bind(this);
  }

  /**
   * Initialise / resume the AudioContext.
   * Must be called from a user gesture (click) to satisfy autoplay policy.
   */
  async init() {
    if (!this.ctx || this.ctx.state === 'closed') {
      this.ctx = new (window.AudioContext || window.webkitAudioContext)();
      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = this.volume;
      this.masterGain.connect(this.ctx.destination);
    }
    if (this.ctx.state === 'suspended') {
      await this.ctx.resume();
    }
  }

  /** Load a new set of events (resets playback state). */
  loadEvents(events) {
    this.events = events;
    this.nextIdx = 0;
    this.pauseOffset = 0;
  }

  /** Start playback from the beginning. */
  play() {
    if (!this.ctx || this.events.length === 0) return;
    this.running = true;
    this.paused = false;
    this.startTime = this.ctx.currentTime - this.pauseOffset;
    this._scheduleLoop();
  }

  /** Pause playback (retain position). */
  pause() {
    this.running = false;
    this.paused = true;
    this.pauseOffset = this.currentTime();
    if (this.timerId) {
      cancelAnimationFrame(this.timerId);
      this.timerId = null;
    }
  }

  /** Resume after pause. */
  resume() {
    if (!this.paused) return;
    this.running = true;
    this.paused = false;
    this.startTime = this.ctx.currentTime - this.pauseOffset;
    this._scheduleLoop();
  }

  /** Stop playback and reset position. */
  stop() {
    this.running = false;
    this.paused = false;
    this.pauseOffset = 0;
    this.nextIdx = 0;
    if (this.timerId) {
      cancelAnimationFrame(this.timerId);
      this.timerId = null;
    }
    if (this.ctx) this.ctx.suspend();
  }

  /** Current playback position in seconds. */
  currentTime() {
    if (!this.running && !this.paused) return this.pauseOffset;
    if (this.paused) return this.pauseOffset;
    return this.ctx.currentTime - this.startTime;
  }

  /** Total duration of loaded events in seconds. */
  totalDuration() {
    if (this.events.length === 0) return 0;
    const last = this.events[this.events.length - 1];
    return last.time + last.duration;
  }

  setBpm(bpm) { this.bpm = bpm; }
  setVolume(v) {
    this.volume = v;
    if (this.masterGain) this.masterGain.gain.value = v;
  }

  /** Register a note callback `(event, index) => void`. */
  onNote(fn) { this._onNote = fn; }
  onEnd(fn) { this._onEnd = fn; }

  // ── Internal scheduling ──────────────────────────────────────────────

  /**
   * Look-ahead scheduler: runs via requestAnimationFrame, schedules
   * notes for the next ~100ms window.
   */
  _scheduleLoop() {
    if (!this.running) return;

    const lookAhead = 0.1; // seconds
    const now = this.ctx.currentTime;
    const scheduleUntil = now + lookAhead;

    while (this.nextIdx < this.events.length) {
      const event = this.events[this.nextIdx];
      const eventTime = this.startTime + event.time;

      if (eventTime >= scheduleUntil) break; // not yet

      this._playNote(event, eventTime, this.nextIdx);
      this.nextIdx++;
    }

    // Check if we've finished
    if (this.nextIdx >= this.events.length) {
      this.running = false;
      if (this._onEnd) this._onEnd();
      return;
    }

    this.timerId = requestAnimationFrame(this._scheduleLoop);
  }

  /**
   * Schedule a single note on the appropriate instrument channel.
   */
  _playNote(event, when, idx) {
    if (!this.ctx || !this.masterGain) return;

    const freq = midiToFreq(event.midi);
    const duration = event.duration;
    const velocity = event.velocity;
    const inst = event.instrument;

    switch (inst) {
      case 'lead':
        this._synthLead(freq, when, duration, velocity, event, idx);
        break;
      case 'bass':
        this._synthBass(freq, when, duration, velocity, event, idx);
        break;
      case 'pad':
        this._synthPad(freq, when, duration, velocity, event, idx);
        break;
      case 'arpeggio':
        this._synthArpeggio(freq, when, duration, velocity, event, idx);
        break;
      case 'percussion':
        this._synthPercussion(when, duration, velocity, event, idx);
        break;
      default:
        this._synthLead(freq, when, duration, velocity, event, idx);
    }
  }

  // ── Instrument synthesisers ───────────────────────────────────────────

  /** Lead Synth: sawtooth wave + low-pass filter (bright, cutting). */
  _synthLead(freq, when, dur, vel, event, idx) {
    const ctx = this.ctx;
    const osc = ctx.createOscillator();
    const filter = ctx.createBiquadFilter();
    const gain = ctx.createGain();

    osc.type = 'sawtooth';
    osc.frequency.value = freq;

    filter.type = 'lowpass';
    filter.frequency.value = Math.min(freq * 3, ctx.sampleRate / 2);
    filter.Q.value = 1.0;

    gain.gain.setValueAtTime(0, when);
    gain.gain.linearRampToValueAtTime(vel * 0.15, when + 0.005);
    gain.gain.linearRampToValueAtTime(vel * 0.08, when + dur * 0.7);
    gain.gain.linearRampToValueAtTime(0, when + dur);

    osc.connect(filter);
    filter.connect(gain);
    gain.connect(this.masterGain);

    osc.start(when);
    osc.stop(when + dur + 0.01);

    this._fireNote(event, idx);
  }

  /** Bass: triangle wave, sub-octave (deep, warm). */
  _synthBass(freq, when, dur, vel, event, idx) {
    const ctx = this.ctx;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();

    osc.type = 'triangle';
    osc.frequency.value = freq;

    gain.gain.setValueAtTime(0, when);
    gain.gain.linearRampToValueAtTime(vel * 0.25, when + 0.003);
    gain.gain.linearRampToValueAtTime(vel * 0.15, when + dur * 0.5);
    gain.gain.linearRampToValueAtTime(0, when + dur);

    osc.connect(gain);
    gain.connect(this.masterGain);

    osc.start(when);
    osc.stop(when + dur + 0.005);

    this._fireNote(event, idx);
  }

  /** Pad / Chords: sine wave + delay for "reverb" wash. */
  _synthPad(freq, when, dur, vel, event, idx) {
    const ctx = this.ctx;
    const osc = ctx.createOscillator();
    const delay = ctx.createDelay(0.3);
    const feedback = ctx.createGain();
    const dryGain = ctx.createGain();
    const wetGain = ctx.createGain();

    osc.type = 'sine';
    osc.frequency.value = freq;

    // Simple delay-based reverb
    delay.delayTime.value = 0.2;
    feedback.gain.value = 0.3;

    dryGain.gain.setValueAtTime(0, when);
    dryGain.gain.linearRampToValueAtTime(vel * 0.12, when + 0.01);
    dryGain.gain.linearRampToValueAtTime(0, when + dur);

    wetGain.gain.setValueAtTime(0, when);
    wetGain.gain.linearRampToValueAtTime(vel * 0.08, when + 0.01);
    wetGain.gain.linearRampToValueAtTime(0, when + dur + 0.3);

    osc.connect(dryGain);
    osc.connect(delay);
    delay.connect(feedback);
    feedback.connect(delay);
    delay.connect(wetGain);

    dryGain.connect(this.masterGain);
    wetGain.connect(this.masterGain);

    osc.start(when);
    osc.stop(when + dur + 0.3);

    this._fireNote(event, idx);
  }

  /** Arpeggio: square wave, short staccato notes. */
  _synthArpeggio(freq, when, dur, vel, event, idx) {
    const ctx = this.ctx;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();

    osc.type = 'square';
    osc.frequency.value = freq;

    // Short, percussive envelope
    const shortDur = dur * 0.4;
    gain.gain.setValueAtTime(0, when);
    gain.gain.linearRampToValueAtTime(vel * 0.12, when + 0.002);
    gain.gain.linearRampToValueAtTime(0, when + shortDur);

    osc.connect(gain);
    gain.connect(this.masterGain);

    osc.start(when);
    osc.stop(when + shortDur + 0.005);

    this._fireNote(event, idx);
  }

  /** Percussion: white noise burst with fast decay (snare / hat). */
  _synthPercussion(when, dur, vel, event, idx) {
    const ctx = this.ctx;
    const bufferSize = Math.floor(ctx.sampleRate * dur);
    const noiseBuffer = ctx.createBuffer(1, bufferSize, ctx.sampleRate);
    const data = noiseBuffer.getChannelData(0);
    for (let i = 0; i < bufferSize; i++) {
      data[i] = (Math.random() * 2 - 1) * 0.5;
    }

    const noise = ctx.createBufferSource();
    noise.buffer = noiseBuffer;

    const filter = ctx.createBiquadFilter();
    filter.type = 'bandpass';
    filter.frequency.value = 2000 + vel * 3000;
    filter.Q.value = 0.5;

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0, when);
    gain.gain.linearRampToValueAtTime(vel * 0.2, when + 0.001);
    gain.gain.linearRampToValueAtTime(0, when + dur * 0.3);

    noise.connect(filter);
    filter.connect(gain);
    gain.connect(this.masterGain);

    noise.start(when);
    noise.stop(when + dur * 0.3);

    this._fireNote(event, idx);
  }

  _fireNote(event, idx) {
    if (this._onNote) {
      try { this._onNote(event, idx); } catch (_) { /* ignore */ }
    }
  }
}

// ── Utility ───────────────────────────────────────────────────────────────

/**
 * Convert a MIDI note number to frequency in Hz (A4 = 440 Hz).
 */
function midiToFreq(midi) {
  if (midi === 0) return 200; // drum default
  return 440 * Math.pow(2, (midi - 69) / 12);
}
