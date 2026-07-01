//! Core sonification engine — converts parsed WASM bytecode into musical
//! `NoteEvent` sequences.
//!
//! ## Mapping Strategy
//!
//! Each opcode in a function body becomes one note.  The pitch is derived
//! from the opcode's **instrument category** (→ octave range) plus the
//! least-significant bits of the opcode byte itself (→ scale degree within
//! that octave).  Immediates that follow the opcode (e.g. `i32.const 42`)
//! can further nudge the pitch for extra variation.
//!
//! ## Timing
//!
//! Notes are laid out on a grid derived from `bpm`:
//! - 1 beat = 60 / bpm seconds
//! - Default subdivision = sixteenth notes (4 events per beat)

use serde::{Deserialize, Serialize};

use crate::opcode::{self, Instrument};

/// A single musical note event emitted by the sonifier.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteEvent {
    /// MIDI note number (0–127).
    pub midi: u8,
    /// Start time in seconds from the beginning of playback.
    pub time: f64,
    /// Duration in seconds.
    pub duration: f64,
    /// Velocity / loudness (0.0 – 1.0).
    pub velocity: f64,
    /// Which instrument should play this note.
    pub instrument: Instrument,
    /// Opcode mnemonic (for overlay display).
    pub opcode_mnemonic: String,
    /// Opcode byte value (0–255).
    pub opcode: u8,
    /// Human-readable description.
    pub description: String,
    /// Function name (best-guess from exports) or index.
    pub function_name: String,
}

// ---------------------------------------------------------------------------
// Sonifier
// ---------------------------------------------------------------------------

/// Stateful sonification engine.
pub struct Sonifier {
    /// Beats per minute — controls the tempo grid.
    pub bpm: f64,
    /// Accumulated time cursor (seconds).
    time: f64,
    /// Seconds per sixteenth note at the current BPM.
    tick: f64,
    /// Scale used for pitch mapping: pentatonic major.
    scale: [u8; 5],
}

impl Sonifier {
    /// Create a new sonifier with the given BPM.
    pub fn new(bpm: f64) -> Self {
        let bpm = bpm.clamp(20.0, 400.0);
        let tick = 60.0 / bpm / 4.0; // sixteenth note
        Self {
            bpm,
            time: 0.0,
            tick,
            // C pentatonic major: C D E G A (relative semitones from root)
            scale: [0, 2, 4, 7, 9],
        }
    }

    /// Run sonification over every function body in the parsed module.
    pub fn sonify_module(&mut self, module: &crate::parser::ParsedWasm) -> Vec<NoteEvent> {
        let mut events: Vec<NoteEvent> = Vec::new();

        // Build a name lookup: function index → export name(s).
        let func_names = build_func_names(&module.exports);

        for (i, body) in module.code_bodies.iter().enumerate() {
            // Determine the best-guess function name.
            let fname = if i < func_names.len() && !func_names[i].is_empty() {
                func_names[i].clone()
            } else {
                format!("func_{i}")
            };

            let mut cursor: usize = 0;
            while cursor < body.bytecode.len() {
                let opcode_byte = body.bytecode[cursor];
                cursor += 1;

                let info = opcode::lookup(opcode_byte);

                // Compute pitch from the instrument & opcode byte.
                let midi = self.compute_midi(info.instrument, opcode_byte);

                // Determine velocity from opcode "density".
                let velocity = self.compute_velocity(opcode_byte);

                // How many immediates to skip (simplified heuristic).
                let skip = fast_immediate_skip(opcode_byte, &body.bytecode, &mut cursor);

                let event = NoteEvent {
                    midi,
                    time: self.time,
                    duration: self.tick * 0.9, // slight gap between notes
                    velocity,
                    instrument: info.instrument,
                    opcode_mnemonic: info.mnemonic.to_string(),
                    opcode: opcode_byte,
                    description: info.description.to_string(),
                    function_name: fname.clone(),
                };
                events.push(event);

                // Advance time cursor.
                self.time += self.tick;

                // Skip immediates after updating time (so each opcode = 1 tick
                // regardless of how many immediate bytes follow it).
                cursor += skip;
            }
        }

        events
    }

    /// Map an opcode to a MIDI pitch.
    ///
    /// The instrument determines the base octave; the opcode's low bits
    /// select a scale degree; the opcode's high bits provide micro-variation.
    fn compute_midi(&self, instrument: Instrument, opcode: u8) -> u8 {
        let base = instrument.base_midi();
        let spread = instrument.octave_spread();

        if spread == 0 {
            // Unpitched percussion — encode opcode as a MIDI drum note (35–81).
            return 35 + (opcode % 47);
        }

        // Scale degree from low 3 bits of opcode.
        let degree_idx = (opcode & 0x07) as usize % self.scale.len();
        let degree = self.scale[degree_idx];

        // Octave offset from the next 2 bits.
        let octave_offset = ((opcode >> 3) & 0x03) as i16;

        // Compute raw midi: base + octave_offset * 12 + degree
        let mut midi: i16 = base as i16 + octave_offset * 12 + degree as i16;

        // Clamp to spread range around base.
        let lo = (base as i16).saturating_sub(spread as i16);
        let hi = (base as i16).saturating_add(spread as i16);
        midi = midi.clamp(lo, hi);

        // Clamp to valid MIDI range.
        midi = midi.clamp(0, 127);

        midi as u8
    }

    /// Map an opcode to velocity (0.3–1.0).
    fn compute_velocity(&self, opcode: u8) -> f64 {
        // Higher opcode bytes tend to be more "intense" operations,
        // so use a gentle ramp.
        0.3 + (opcode as f64 / 255.0) * 0.7
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Build a mapping from function index → comma-separated export names.
fn build_func_names(exports: &[crate::parser::ExportEntry]) -> Vec<String> {
    let max_idx = exports
        .iter()
        .filter(|e| e.kind == crate::parser::ExportKind::Func)
        .map(|e| e.index as usize)
        .max()
        .unwrap_or(0);

    let mut names: Vec<Vec<String>> = vec![Vec::new(); max_idx + 1];
    for e in exports {
        if e.kind == crate::parser::ExportKind::Func {
            let idx = e.index as usize;
            if idx < names.len() {
                names[idx].push(e.name.clone());
            }
        }
    }
    names.into_iter().map(|v| v.join(", ")).collect()
}

/// Heuristic to skip past immediates that follow an opcode byte.
///
/// WASM bytecode is a sequence of opcodes each optionally followed by
/// LEB128-encoded immediates.  This function peeks at the opcode and
/// advances `cursor` past the expected immediates for known opcode shapes.
/// The *caller* still advances `cursor` past the opcode byte itself.
///
/// Returns the number of extra bytes consumed.
fn fast_immediate_skip(opcode: u8, data: &[u8], cursor: &mut usize) -> usize {
    let start = *cursor;

    match opcode {
        // block / loop / if — blocktype (1 byte or LEB128).
        0x02 | 0x03 | 0x04 => {
            skip_blocktype(data, cursor);
        }
        // br / br_if — label index.
        0x0C | 0x0D => {
            skip_leb128_u32(data, cursor);
        }
        0x0E => {
            // br_table: target_count (LEB128) + target* + default_target
            let n = read_leb128_u32_at(data, cursor);
            for _ in 0..n {
                skip_leb128_u32(data, cursor);
            }
            skip_leb128_u32(data, cursor);
        }
        // call / call_indirect — function index / type index + table index.
        0x10 => {
            skip_leb128_u32(data, cursor);
        }
        0x11 => {
            skip_leb128_u32(data, cursor); // type index
            skip_leb128_u32(data, cursor); // table index (0x00 in MVP)
        }
        // local.get / local.set / local.tee / global.get / global.set — index.
        0x20 | 0x21 | 0x22 | 0x23 | 0x24 => {
            skip_leb128_u32(data, cursor);
        }
        // Memory load/store — align + offset (both LEB128 u32).
        0x28..=0x3E => {
            skip_leb128_u32(data, cursor); // align
            skip_leb128_u32(data, cursor); // offset
        }
        // memory.size / memory.grow — reserved byte (0x00).
        0x3F | 0x40 => {
            if *cursor < data.len() {
                *cursor += 1;
            }
        }
        // i32.const — LEB128 i32.
        0x41 => {
            skip_leb128_i32(data, cursor);
        }
        // i64.const — LEB128 i64.
        0x42 => {
            skip_leb128_i64(data, cursor);
        }
        // f32.const — 4 bytes LE.
        0x43 => {
            *cursor = (*cursor + 4).min(data.len());
        }
        // f64.const — 8 bytes LE.
        0x44 => {
            *cursor = (*cursor + 8).min(data.len());
        }
        // Multi-byte prefix opcodes (0xFC, 0xFD, 0xFE) — consume the sub-opcode.
        0xFC | 0xFD | 0xFE => {
            if *cursor < data.len() {
                *cursor += 1;
            }
        }
        _ => {
            // Most opcodes have no immediates.
        }
    }

    *cursor - start
}

/// Skip a blocktype: either a valtype byte (0x40 for empty, or 0x7F/0x7E/0x7D/0x7C)
/// or a type index as LEB128 i32 (for multi-value blocks).
fn skip_blocktype(data: &[u8], cursor: &mut usize) {
    if *cursor >= data.len() {
        return;
    }
    match data[*cursor] {
        0x40 => {
            *cursor += 1; // empty block
        }
        0x7F | 0x7E | 0x7D | 0x7C => {
            *cursor += 1; // single valtype
        }
        _ => {
            skip_leb128_i32(data, cursor); // type index
        }
    }
}

/// Skip past an unsigned LEB128 without allocating.
fn skip_leb128_u32(data: &[u8], cursor: &mut usize) {
    while *cursor < data.len() && (data[*cursor] & 0x80) != 0 {
        *cursor += 1;
    }
    if *cursor < data.len() {
        *cursor += 1;
    }
}

/// Read an unsigned LEB128 and return its value (advances cursor).
fn read_leb128_u32_at(data: &[u8], cursor: &mut usize) -> u32 {
    let mut result: u32 = 0;
    let mut shift: u32 = 0;
    loop {
        if *cursor >= data.len() {
            break;
        }
        let byte = data[*cursor];
        *cursor += 1;
        result |= ((byte & 0x7F) as u32) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    result
}

/// Skip past a signed LEB128 without allocating.
fn skip_leb128_i32(data: &[u8], cursor: &mut usize) {
    skip_leb128_u32(data, cursor); // same byte-length logic
}

/// Skip past a LEB128 i64 (same encoded length logic as u32 but up to 10 bytes).
fn skip_leb128_i64(data: &[u8], cursor: &mut usize) {
    for _ in 0..10 {
        if *cursor >= data.len() {
            break;
        }
        let byte = data[*cursor];
        *cursor += 1;
        if byte & 0x80 == 0 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sonifier_empty() {
        let mut s = Sonifier::new(120.0);
        let module = crate::parser::ParsedWasm {
            types: vec![],
            functions: vec![],
            exports: vec![],
            code_bodies: vec![],
        };
        let events = s.sonify_module(&module);
        assert!(events.is_empty());
    }

    #[test]
    fn test_timing() {
        let s = Sonifier::new(120.0);
        assert!((s.tick - 0.125).abs() < 0.001); // 60/120/4 = 0.125s
    }

    #[test]
    fn test_compute_midi_range() {
        let s = Sonifier::new(120.0);
        let midi = s.compute_midi(Instrument::Lead, 0x10); // call
        assert!((48..=72).contains(&midi), "lead call midi {midi} out of range");

        let midi = s.compute_midi(Instrument::Bass, 0x28); // i32.load
        assert!((29..=43).contains(&midi), "bass load midi {midi} out of range");
    }

    #[test]
    fn test_fast_immediate_skip() {
        // i32.const 42 → 0x41 0x2A
        let data = [0x41, 0x2A, 0x0B];
        let mut cursor = 1; // after opcode
        let consumed = fast_immediate_skip(0x41, &data, &mut cursor);
        assert_eq!(consumed, 1);
        assert_eq!(cursor, 2);
    }
}
