# 🎵 Wasmic — WebAssembly Bytecode Sonification Engine

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org)
[![WASM](https://img.shields.io/badge/webassembly-enabled-purple.svg)](https://webassembly.org)

**Turn `.wasm` binaries into music.** Wasmic parses WebAssembly bytecode and
maps every instruction to a musical note — each opcode category becomes a
different instrument, creating a multi-layered synthwave sonification of your
program's structure.

```
  ┌──────────────┐      ┌──────────────┐      ┌──────────────┐
  │  .wasm file  │ ───► │  Rust Parser │ ───► │  Sonifier    │
  └──────────────┘      └──────────────┘      └──────────────┘
                                                      │
                          ┌───────────────────────────┘
                          ▼
  ┌───────────────────────────────────────────────────────────┐
  │                    Web Audio API                          │
  │  ┌──────────┐ ┌──────┐ ┌──────┐ ┌──────────┐ ┌───────┐  │
  │  │Lead Synth│ │ Bass │ │ Pad  │ │ Arpeggio │ │ Drums │  │
  │  │  (Cyan)  │ │(Mgnt)│ │(Yel) │ │  (Green) │ │(Purp) │  │
  │  └──────────┘ └──────┘ └──────┘ └──────────┘ └───────┘  │
  └───────────────────────────────────────────────────────────┘
```

## ✨ Features

- **🔍 WASM Parser** — Hand-rolled, zero-dependency WASM binary parser
  (magic + version → sections → function bodies → bytecode) using LEB128
  decoding — no heavyweight `wasmparser` crate needed.
- **🎹 Five-Instrument Orchestra** — Each opcode category maps to a
  distinct synthesiser voice with its own timbre, octave, and effects:
  - **Lead Synth** *(cyan)* — sawtooth + low-pass filter — control flow
  - **Bass** *(magenta)* — triangle wave, sub-octave — memory operations
  - **Pad / Chords** *(yellow)* — sine + delay wash — numeric arithmetic
  - **Arpeggio** *(green)* — square, short staccato — variable access
  - **Percussion** *(purple)* — filtered noise bursts — misc / unknown
- **🎨 Synthwave UI** — Dark cyberpunk theme with neon colours, particle
  effects, and an animated execution-trace visualiser.
- **⚡ Real-time Scheduling** — Look-ahead audio scheduler for precise
  timing at any BPM (60–200).
- **📦 Rust → WASM** — Core logic in Rust compiled to WebAssembly via
  `wasm-pack`, with a pure-JS fallback so the demo works even without
  the Rust build.
- **🖱️ Drag & Drop** — Drop any `.wasm` file and hear its structure
  immediately.

## 🚀 Quick Start

### Prerequisites

- [Rust](https://rustup.rs) (1.70+)
- [wasm-pack](https://rustwasm.github.io/wasm-pack/installer/) (`cargo install wasm-pack`)
- [Node.js](https://nodejs.org) (for the dev server; optional)

### Build & Run

```bash
# Clone
git clone https://github.com/user/wasmic.git
cd wasmic

# Build the Rust → WASM package
wasm-pack build --target web

# Start a local dev server
cd www
npx serve .

# Open http://localhost:3000 in your browser
```

> **Tip:** The app includes a JavaScript-only fallback parser.  If you
> haven't built the Rust WASM package yet, you can still open `www/index.html`
> via any static file server and the fallback will handle parsing.

### Try It Now (GitHub Pages)

If you have GitHub Pages enabled on your fork, the included CI workflow
(`.github/workflows/deploy.yml`) builds and deploys automatically on push
to `main`.

## 🎼 Instrument Mapping

| WASM Opcode Category | Examples | Instrument | Octave | Colour |
|----------------------|----------|------------|--------|--------|
| **Control Flow** | `block`, `loop`, `if`, `br`, `call`, `return` | Lead Synth | C4–C5 | `#00FFFF` |
| **Memory Access** | `i32.load`, `i64.store`, `memory.grow` | Bass | C2–C3 | `#FF00FF` |
| **Numeric / Arithmetic** | `i32.add`, `f64.sqrt`, `i64.xor` | Pad / Chords | C3–C5 | `#FFFF00` |
| **Variable / Parametric** | `local.get`, `global.set`, `drop` | Arpeggio | C5–C6 | `#00FF00` |
| **Other** | `nop`, `unreachable`, prefix bytes | Percussion | — | `#BF40FF` |

The pentatonic major scale (C–D–E–G–A) keeps everything melodically
consonant no matter what opcodes appear.

## 🏗️ Architecture

```
wasmic/
├── Cargo.toml              # Rust project (wasm-pack compatible)
├── src/
│   ├── lib.rs              # wasm-bindgen public API
│   ├── parser.rs           # WASM binary parser (LEB128, sections)
│   ├── opcode.rs           # Opcode → instrument category lookup
│   ├── sonifier.rs         # Bytecode → NoteEvent conversion
│   └── utils.rs            # LEB128 codec & helpers
├── www/
│   ├── index.html          # Main page with drag-drop upload
│   ├── style.css           # Synthwave / cyberpunk theme
│   ├── main.js             # App entry, Rust ↔ JS bridge
│   ├── audio-engine.js     # Web Audio API synthesiser
│   ├── visualizer.js       # Canvas trace + particles
│   └── package.json        # Frontend deps
├── .github/workflows/
│   └── deploy.yml          # CI: build + deploy to GitHub Pages
└── README.md               # You are here 🎵
```

## 🧠 Why Sonification?

**Sonification** is the use of non-speech audio to convey information.
It's used in seismology, medical monitoring, and astronomy to let humans
perceive patterns that are hard to see visually.

**WebAssembly bytecode** is a perfect candidate:

- It's **highly structured** — opcodes fall into natural categories that
  map cleanly to instrument families.
- It's **dense but regular** — a small `.wasm` file yields a rich
  multi-minute composition.
- Different programs produce **dramatically different music** — a math
  library sounds like ambient pads, a game engine like percussive techno,
  a string parser like arpeggiated melodies.

## 🔧 Technical Details

- **Parser**: Hand-written LEB128 decoder, walks the WASM binary format
  section-by-section.  Extracts Type, Function, Export, and Code sections.
  No external WASM parsing crates.
- **Sonifier**: Maps opcodes to MIDI notes via instrument-base-octave +
  pentatonic-scale-degree selection.  Timing is BPM-driven (16th-note grid
  at 120 BPM = 125 ms per note).
- **Audio Engine**: Five independent mono-synth voices using
  `OscillatorNode` + `BiquadFilter` + `GainNode` with per-note envelope
  shaping.  Look-ahead scheduler using `requestAnimationFrame` for
  jitter-free playback.
- **Visualiser**: Dual-canvas — background particle field with note-triggered
  colour bursts, foreground execution-trace line with a glowing playback
  cursor.

## 📄 License

MIT — see [LICENSE](LICENSE) for details.

---

<p align="center">
  <em>Drop a .wasm file and let your code sing. 🎵</em>
</p>
