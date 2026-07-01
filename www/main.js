// ═══════════════════════════════════════════════════════════════════════════
// Wasmic — Main entry point
// Loads the WASM module, coordinates file uploads, audio engine, and
// visualiser.
// ═══════════════════════════════════════════════════════════════════════════

import { AudioEngine } from './audio-engine.js';
import { Visualizer } from './visualizer.js';

// ── DOM refs ──────────────────────────────────────────────────────────────
const dropZone    = document.getElementById('drop-zone');
const fileInput   = document.getElementById('file-input');
const fileInfo    = document.getElementById('file-info');
const controls    = document.getElementById('controls');
const legend      = document.getElementById('legend');
const infoPanel   = document.getElementById('info-panel');
const stats       = document.getElementById('stats');
const traceCanvas = document.getElementById('trace-canvas');

const btnPlay     = document.getElementById('btn-play');
const btnPause    = document.getElementById('btn-pause');
const btnStop     = document.getElementById('btn-stop');
const bpmSlider   = document.getElementById('bpm-slider');
const bpmValue    = document.getElementById('bpm-value');
const volSlider   = document.getElementById('volume-slider');
const volValue    = document.getElementById('vol-value');

const npFunction  = document.getElementById('np-function');
const npOpcode    = document.getElementById('np-opcode');
const progressBar = document.getElementById('progress-bar-fill');
const timeDisplay = document.getElementById('time-display');
const statFuncs   = document.getElementById('stat-funcs');
const statOpcodes = document.getElementById('stat-opcodes');
const statEvents  = document.getElementById('stat-events');

// ── State ─────────────────────────────────────────────────────────────────
let wasmicMod = null;       // the Rust WASM module
let noteEvents = [];        // parsed NoteEvent[]
let parsedWasm = null;      // raw parsed WASM object
let audioEngine = null;
let visualizer = null;

let isPlaying = false;
let isPaused = false;

// ── Init ──────────────────────────────────────────────────────────────────
async function init() {
  try {
    // Load the Rust WASM module (built by wasm-pack)
    const wasm = await import('../pkg/wasmic.js');
    await wasm.default();
    wasmicMod = wasm;
    console.log('wasmic: Rust WASM module loaded');
  } catch (err) {
    console.warn('wasmic: could not load Rust WASM module (dev mode?)', err);
    // In dev / before wasm-pack build, provide a graceful fallback.
  }

  audioEngine = new AudioEngine();
  visualizer = new Visualizer(traceCanvas, document.getElementById('bg-canvas'));

  setupEventListeners();
}

// ── Event listeners ───────────────────────────────────────────────────────
function setupEventListeners() {
  // File input
  fileInput.addEventListener('change', (e) => {
    if (e.target.files.length > 0) {
      handleFile(e.target.files[0]);
    }
  });

  // Drag and drop
  dropZone.addEventListener('dragover', (e) => {
    e.preventDefault();
    dropZone.classList.add('drag-over');
  });
  dropZone.addEventListener('dragleave', () => {
    dropZone.classList.remove('drag-over');
  });
  dropZone.addEventListener('drop', (e) => {
    e.preventDefault();
    dropZone.classList.remove('drag-over');
    const file = e.dataTransfer.files[0];
    if (file) handleFile(file);
  });

  // Click to open file dialog
  dropZone.addEventListener('click', () => fileInput.click());

  // Buttons
  btnPlay.addEventListener('click', play);
  btnPause.addEventListener('click', pause);
  btnStop.addEventListener('click', stop);

  // Sliders
  bpmSlider.addEventListener('input', () => {
    bpmValue.textContent = bpmSlider.value;
    if (audioEngine) audioEngine.setBpm(Number(bpmSlider.value));
  });
  volSlider.addEventListener('input', () => {
    volValue.textContent = volSlider.value;
    if (audioEngine) audioEngine.setVolume(Number(volSlider.value) / 100);
  });
}

// ── File handling ─────────────────────────────────────────────────────────
async function handleFile(file) {
  fileInfo.classList.remove('hidden');
  fileInfo.textContent = `📦 ${file.name} (${formatBytes(file.size)})`;

  try {
    const buffer = await file.arrayBuffer();
    const data = new Uint8Array(buffer);

    if (wasmicMod) {
      // Parse with Rust WASM
      parsedWasm = wasmicMod.parse_wasm(data);
    } else {
      // Fallback: pass raw bytes to a mock parser
      console.warn('wasmic: using mock parser fallback');
      parsedWasm = mockParse(data);
    }

    // Run sonification
    const bpm = Number(bpmSlider.value);
    if (wasmicMod) {
      noteEvents = wasmicMod.sonify(parsedWasm, bpm);
    } else {
      noteEvents = mockSonify(parsedWasm, bpm);
    }

    // Update UI
    showUI(parsedWasm, noteEvents);

  } catch (err) {
    fileInfo.textContent = `❌ Error: ${err.message || err}`;
    fileInfo.style.color = '#FF00FF';
    console.error(err);
  }
}

// ── Playback ──────────────────────────────────────────────────────────────
async function play() {
  if (noteEvents.length === 0) return;

  // If paused, resume; otherwise re-sonify (BPM may have changed)
  if (isPaused) {
    audioEngine.resume();
    visualizer.resume();
    isPlaying = true;
    isPaused = false;
    updateButtonStates();
    return;
  }

  // Fresh start — regenerate events in case BPM changed
  const bpm = Number(bpmSlider.value);
  if (wasmicMod && parsedWasm) {
    noteEvents = wasmicMod.sonify(parsedWasm, bpm);
  }

  audioEngine.stop();
  visualizer.stop();

  const volume = Number(volSlider.value) / 100;
  await audioEngine.init();

  audioEngine.setVolume(volume);
  audioEngine.setBpm(bpm);
  audioEngine.loadEvents(noteEvents);
  visualizer.loadEvents(noteEvents);

  // Wire callbacks
  audioEngine.onNote((event, idx) => {
    visualizer.onNote(event, idx);
    updateNowPlaying(event);
    updateProgress(idx);
  });

  audioEngine.onEnd(() => {
    isPlaying = false;
    isPaused = false;
    updateButtonStates();
    progressBar.style.width = '100%';
  });

  audioEngine.play();
  visualizer.start();
  isPlaying = true;
  isPaused = false;
  updateButtonStates();
}

function pause() {
  if (!isPlaying) return;
  audioEngine.pause();
  visualizer.pause();
  isPlaying = false;
  isPaused = true;
  updateButtonStates();
}

function stop() {
  audioEngine.stop();
  visualizer.stop();
  isPlaying = false;
  isPaused = false;
  updateButtonStates();
  progressBar.style.width = '0%';
  timeDisplay.textContent = '00:00 / 00:00';
  npFunction.textContent = '—';
  npOpcode.textContent = '—';
}

// ── UI updates ────────────────────────────────────────────────────────────
function showUI(module, events) {
  controls.classList.remove('hidden');
  legend.classList.remove('hidden');
  infoPanel.classList.remove('hidden');
  stats.classList.remove('hidden');
  traceCanvas.classList.remove('hidden');

  const funcCount = module.code_bodies ? module.code_bodies.length : 0;
  let totalOpcodes = 0;
  if (module.code_bodies) {
    for (const body of module.code_bodies) {
      totalOpcodes += body.bytecode ? body.bytecode.length : 0;
    }
  }

  statFuncs.textContent = `Functions: ${funcCount}`;
  statOpcodes.textContent = `Opcodes: ${totalOpcodes}`;
  statEvents.textContent = `Events: ${events.length}`;

  visualizer.resize();
}

function updateNowPlaying(event) {
  npFunction.textContent = event.function_name || '—';
  npOpcode.textContent = `${event.opcode_mnemonic} (0x${event.opcode.toString(16).padStart(2, '0')})`;
}

function updateProgress(idx) {
  if (noteEvents.length === 0) return;
  const pct = ((idx + 1) / noteEvents.length) * 100;
  progressBar.style.width = `${pct}%`;

  const totalTime = audioEngine.totalDuration();
  const current = audioEngine.currentTime();
  timeDisplay.textContent = `${fmtTime(current)} / ${fmtTime(totalTime)}`;
}

function updateButtonStates() {
  btnPlay.disabled = isPlaying && !isPaused;
  btnPause.disabled = !isPlaying;
  btnStop.disabled = !isPlaying && !isPaused;
}

// ── Helpers ───────────────────────────────────────────────────────────────
function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1048576) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1048576).toFixed(1)} MB`;
}

function fmtTime(sec) {
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

// ── Mock parser (standalone without Rust WASM) ─────────────────────────────
function mockParse(data) {
  // Minimal WASM section scanner for standalone demo.
  if (data.length < 8 || new TextDecoder().decode(data.slice(0, 4)) !== '\0asm') {
    throw new Error('Not a valid WASM binary (bad magic)');
  }

  const codeBodies = [];
  let cursor = 8; // skip magic + version

  while (cursor < data.length) {
    const sectionId = data[cursor++];
    let size = 0, shift = 0;
    while (cursor < data.length) {
      const byte = data[cursor++];
      size |= (byte & 0x7F) << shift;
      if (!(byte & 0x80)) break;
      shift += 7;
    }

    const sectionEnd = cursor + size;

    if (sectionId === 10) {
      // Code section
      let count = 0, s = 0;
      while (cursor < data.length) {
        const b = data[cursor++];
        count |= (b & 0x7F) << s;
        if (!(b & 0x80)) break;
        s += 7;
      }

      for (let i = 0; i < count && cursor < sectionEnd; i++) {
        let bodySize = 0, bs = 0;
        while (cursor < data.length) {
          const b = data[cursor++];
          bodySize |= (b & 0x7F) << bs;
          if (!(b & 0x80)) break;
          bs += 7;
        }
        const bodyStart = cursor;

        // Skip locals
        let localCount = 0, ls = 0;
        while (cursor < data.length) {
          const b = data[cursor++];
          localCount |= (b & 0x7F) << ls;
          if (!(b & 0x80)) break;
          ls += 7;
        }
        for (let j = 0; j < localCount; j++) {
          // count LEB128 + type
          while (cursor < data.length && (data[cursor++] & 0x80));
          cursor++; // type byte
        }

        const bodyEnd = bodyStart + bodySize;
        const bytecode = Array.from(data.slice(cursor, bodyEnd));
        cursor = bodyEnd;

        codeBodies.push({ locals: [], bytecode, body_size: bodySize });
      }
    }

    cursor = sectionEnd;
  }

  // Scan exports for function names
  cursor = 8;
  const exports = [];
  while (cursor < data.length) {
    const sectionId = data[cursor++];
    let size = 0, shift = 0;
    while (cursor < data.length) {
      const byte = data[cursor++];
      size |= (byte & 0x7F) << shift;
      if (!(byte & 0x80)) break;
      shift += 7;
    }

    const sectionEnd = cursor + size;

    if (sectionId === 7) {
      let count = 0, s = 0;
      while (cursor < data.length) {
        const b = data[cursor++];
        count |= (b & 0x7F) << s;
        if (!(b & 0x80)) break;
        s += 7;
      }
      for (let i = 0; i < count && cursor < sectionEnd; i++) {
        let nameLen = 0, nl = 0;
        while (cursor < data.length) {
          const b = data[cursor++];
          nameLen |= (b & 0x7F) << nl;
          if (!(b & 0x80)) break;
          nl += 7;
        }
        const name = new TextDecoder().decode(data.slice(cursor, cursor + nameLen));
        cursor += nameLen;
        const kind = data[cursor++];
        let idx = 0, i_shift = 0;
        while (cursor < data.length) {
          const b = data[cursor++];
          idx |= (b & 0x7F) << i_shift;
          if (!(b & 0x80)) break;
          i_shift += 7;
        }
        exports.push({ name, kind: ['func','table','memory','global'][kind] || 'func', index: idx });
      }
    }

    cursor = sectionEnd;
  }

  return {
    types: [],
    functions: codeBodies.map((_, i) => i),
    exports,
    code_bodies: codeBodies,
  };
}

function mockSonify(module, bpm) {
  const tick = 60 / bpm / 4;
  let time = 0;

  const scale = [0, 2, 4, 7, 9]; // pentatonic major

  // Instrument lookup matching Rust opcode.rs categories
  const INSTRUMENT_MAP = {
    // Control flow → lead
    ctrl: new Set([0x00,0x01,0x02,0x03,0x04,0x05,0x0B,0x0C,0x0D,0x0E,0x0F,0x10,0x11]),
    // Memory → bass
    mem: new Set(Array.from({length: 0x41-0x28}, (_, i) => i + 0x28)),
    // Parametric/variable → arpeggio
    var: new Set([0x1A,0x1B,0x1C,0x20,0x21,0x22,0x23,0x24]),
  };

  function getInstrument(op) {
    if (INSTRUMENT_MAP.ctrl.has(op)) return 'lead';
    if (INSTRUMENT_MAP.mem.has(op)) return 'bass';
    if (INSTRUMENT_MAP.var.has(op)) return 'arpeggio';
    if ((op >= 0x41 && op <= 0xBB) || (op >= 0x45 && op <= 0xC0)) return 'pad';
    return 'percussion';
  }

  function getBaseMidi(inst) {
    switch(inst) {
      case 'lead': return 60;
      case 'bass': return 36;
      case 'pad': return 48;
      case 'arpeggio': return 72;
      default: return 0;
    }
  }

  const funcNames = [];
  for (const e of (module.exports || [])) {
    if (e.kind === 'func') {
      if (!funcNames[e.index]) funcNames[e.index] = [];
      funcNames[e.index].push(e.name);
    }
  }

  const MNEMONICS = [
    'unreachable','nop','block','loop','if','else',null,null,null,null,'end',
    'br','br_if','br_table','return','call','call_indirect',null,null,null,
    null,null,null,null,null,'drop','select','select t',null,null,null,
    null,'local.get','local.set','local.tee','global.get','global.set',null,null,
    null,'i32.load','i64.load','f32.load','f64.load','i32.load8_s','i32.load8_u',
    'i32.load16_s','i32.load16_u','i64.load8_s','i64.load8_u','i64.load16_s',
    'i64.load16_u','i64.load32_s','i64.load32_u','i32.store','i64.store',
    'f32.store','f64.store','i32.store8','i32.store16','i64.store8',
    'i64.store16','i64.store32','memory.size','memory.grow','i32.const',
    'i64.const','f32.const','f64.const','i32.eqz','i32.eq','i32.ne',
    'i32.lt_s','i32.lt_u','i32.gt_s','i32.gt_u','i32.le_s','i32.le_u',
    'i32.ge_s','i32.ge_u','i64.eqz','i64.eq','i64.ne','i64.lt_s','i64.lt_u',
    'i64.gt_s','i64.gt_u','i64.le_s','i64.le_u','i64.ge_s','i64.ge_u',
    'f32.eq','f32.ne','f32.lt','f32.gt','f32.le','f32.ge','f64.eq','f64.ne',
    'f64.lt','f64.gt','f64.le','f64.ge','i32.clz','i32.ctz','i32.popcnt',
    'i32.add','i32.sub','i32.mul','i32.div_s','i32.div_u','i32.rem_s',
    'i32.rem_u','i32.and','i32.or','i32.xor','i32.shl','i32.shr_s','i32.shr_u',
    'i32.rotl','i32.rotr','i64.clz','i64.ctz','i64.popcnt','i64.add','i64.sub',
    'i64.mul','i64.div_s','i64.div_u','i64.rem_s','i64.rem_u','i64.and',
    'i64.or','i64.xor','i64.shl','i64.shr_s','i64.shr_u','i64.rotl','i64.rotr',
    'f32.abs','f32.neg','f32.ceil','f32.floor','f32.trunc','f32.nearest',
    'f32.sqrt','f32.add','f32.sub','f32.mul','f32.div','f32.min','f32.max',
    'f32.copysign','f64.abs','f64.neg','f64.ceil','f64.floor','f64.trunc',
    'f64.nearest','f64.sqrt','f64.add','f64.sub','f64.mul','f64.div',
    'f64.min','f64.max','f64.copysign',
  ];

  const events = [];

  for (let fi = 0; fi < (module.code_bodies || []).length; fi++) {
    const body = module.code_bodies[fi];
    const names = (funcNames[fi] || []).join(', ');
    const fname = names || `func_${fi}`;

    for (let bi = 0; bi < body.bytecode.length; bi++) {
      const op = body.bytecode[bi];
      const inst = getInstrument(op);
      const base = getBaseMidi(inst);

      let midi;
      if (inst === 'percussion') {
        midi = 35 + (op % 47);
      } else {
        const deg = scale[(op & 0x07) % scale.length];
        const oct = ((op >> 3) & 0x03);
        midi = Math.max(0, Math.min(127, base + oct * 12 + deg));
      }

      const velocity = 0.3 + (op / 255) * 0.7;
      const mnemonic = MNEMONICS[op] || `unknown`;

      events.push({
        midi,
        time,
        duration: tick * 0.9,
        velocity,
        instrument: inst,
        opcode_mnemonic: mnemonic,
        opcode: op,
        description: mnemonic,
        function_name: fname,
      });

      time += tick;
    }
  }

  return events;
}

// ── Bootstrap ─────────────────────────────────────────────────────────────
init();
