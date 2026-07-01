//! WASM opcode definitions and musical category mapping.
//!
//! Every opcode in the WASM MVP (and a handful of extension opcodes) is
//! assigned to one of five *instrument groups*.  The group determines which
//! synthesiser voice plays the note, its octave range, and timbre.
//!
//! | Group               | Instrument    | Colour   | Octave |
//! |---------------------|---------------|----------|--------|
//! | ControlFlow         | Lead Synth    | Cyan     | C4–C5  |
//! | MemoryAccess        | Bass          | Magenta  | C2–C3  |
//! | NumericArithmetic   | Pad / Chords  | Yellow   | C3–C5  |
//! | VariableParametric  | Arpeggio      | Green    | C5–C6  |
//! | Other               | Percussion    | Purple   | —      |

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Instrument category
// ---------------------------------------------------------------------------

/// The five instrument groups (serialised as lower-case strings for JS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instrument {
    #[serde(rename = "lead")]
    Lead,
    #[serde(rename = "bass")]
    Bass,
    #[serde(rename = "pad")]
    Pad,
    #[serde(rename = "arpeggio")]
    Arpeggio,
    #[serde(rename = "percussion")]
    Percussion,
}

impl Instrument {
    /// Human-readable label for legends / UI.
    pub fn label(&self) -> &'static str {
        match self {
            Instrument::Lead => "Lead Synth",
            Instrument::Bass => "Bass",
            Instrument::Pad => "Pad / Chords",
            Instrument::Arpeggio => "Arpeggio",
            Instrument::Percussion => "Percussion / Drums",
        }
    }

    /// CSS colour associated with this instrument (neon palette).
    pub fn colour(&self) -> &'static str {
        match self {
            Instrument::Lead => "#00FFFF",
            Instrument::Bass => "#FF00FF",
            Instrument::Pad => "#FFFF00",
            Instrument::Arpeggio => "#00FF00",
            Instrument::Percussion => "#BF40FF",
        }
    }

    /// Base MIDI note for the centre of this instrument's range.
    pub fn base_midi(&self) -> u8 {
        match self {
            Instrument::Lead => 60,       // C4
            Instrument::Bass => 36,       // C2
            Instrument::Pad => 48,        // C3
            Instrument::Arpeggio => 72,   // C5
            Instrument::Percussion => 0,  // drums are unpitched
        }
    }

    /// Octave spread — how many semitones above/below base_midi the mapper
    /// may wander.
    pub fn octave_spread(&self) -> u8 {
        match self {
            Instrument::Lead => 12,
            Instrument::Bass => 7,
            Instrument::Pad => 24,
            Instrument::Arpeggio => 12,
            Instrument::Percussion => 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Opcode metadata
// ---------------------------------------------------------------------------

/// Static metadata for a single WASM opcode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpcodeInfo {
    /// Mnemonic (e.g. `"i32.add"`).
    pub mnemonic: &'static str,
    /// Which instrument group it belongs to.
    pub instrument: Instrument,
    /// Human-readable description for the UI overlay.
    pub description: &'static str,
}

/// Look up an opcode (0–255) and return its metadata.
///
/// Unknown / reserved opcodes fall back to `unreachable`-style handling
/// (Instrument::Percussion, "unknown opcode").
pub fn lookup(opcode: u8) -> OpcodeInfo {
    OPCODE_TABLE[opcode as usize]
        .clone()
        .unwrap_or(OpcodeInfo {
            mnemonic: "unknown",
            instrument: Instrument::Percussion,
            description: "unknown / reserved opcode",
        })
}

/// Build the static opcode table at compile time via a `const` array.
static OPCODE_TABLE: [Option<OpcodeInfo>; 256] = {
    let mut table: [Option<OpcodeInfo>; 256] = [const { None }; 256];

    // ── Control flow ──────────────────────────────────────────────────
    macro_rules! ctrl {
        ($byte:expr, $mnemonic:literal, $desc:literal) => {
            table[$byte as usize] = Some(OpcodeInfo {
                mnemonic: $mnemonic,
                instrument: Instrument::Lead,
                description: $desc,
            });
        };
    }

    ctrl!(0x00, "unreachable", "trap immediately");
    ctrl!(0x01, "nop", "no operation");
    ctrl!(0x02, "block", "structured block");
    ctrl!(0x03, "loop", "structured loop");
    ctrl!(0x04, "if", "conditional branch");
    ctrl!(0x05, "else", "else arm of if");
    ctrl!(0x0B, "end", "end of block / function");
    ctrl!(0x0C, "br", "unconditional branch");
    ctrl!(0x0D, "br_if", "conditional branch");
    ctrl!(0x0E, "br_table", "indirect branch table");
    ctrl!(0x0F, "return", "return from function");
    ctrl!(0x10, "call", "direct function call");
    ctrl!(0x11, "call_indirect", "indirect function call");

    // ── Parametric ────────────────────────────────────────────────────
    macro_rules! var {
        ($byte:expr, $mnemonic:literal, $desc:literal) => {
            table[$byte as usize] = Some(OpcodeInfo {
                mnemonic: $mnemonic,
                instrument: Instrument::Arpeggio,
                description: $desc,
            });
        };
    }

    var!(0x1A, "drop", "discard top of stack");
    var!(0x1B, "select", "conditional select (opaque)");
    var!(0x1C, "select t", "typed select");

    // ── Variable access ───────────────────────────────────────────────
    var!(0x20, "local.get", "read local variable");
    var!(0x21, "local.set", "write local variable");
    var!(0x22, "local.tee", "write local, keep on stack");
    var!(0x23, "global.get", "read global variable");
    var!(0x24, "global.set", "write global variable");

    // ── Memory access ─────────────────────────────────────────────────
    macro_rules! mem {
        ($byte:expr, $mnemonic:literal, $desc:literal) => {
            table[$byte as usize] = Some(OpcodeInfo {
                mnemonic: $mnemonic,
                instrument: Instrument::Bass,
                description: $desc,
            });
        };
    }

    mem!(0x28, "i32.load", "load 32-bit signed integer");
    mem!(0x29, "i64.load", "load 64-bit signed integer");
    mem!(0x2A, "f32.load", "load 32-bit float");
    mem!(0x2B, "f64.load", "load 64-bit float");
    mem!(0x2C, "i32.load8_s", "load 8-bit signed → i32");
    mem!(0x2D, "i32.load8_u", "load 8-bit unsigned → i32");
    mem!(0x2E, "i32.load16_s", "load 16-bit signed → i32");
    mem!(0x2F, "i32.load16_u", "load 16-bit unsigned → i32");
    mem!(0x30, "i64.load8_s", "load 8-bit signed → i64");
    mem!(0x31, "i64.load8_u", "load 8-bit unsigned → i64");
    mem!(0x32, "i64.load16_s", "load 16-bit signed → i64");
    mem!(0x33, "i64.load16_u", "load 16-bit unsigned → i64");
    mem!(0x34, "i64.load32_s", "load 32-bit signed → i64");
    mem!(0x35, "i64.load32_u", "load 32-bit unsigned → i64");
    mem!(0x36, "i32.store", "store 32-bit integer");
    mem!(0x37, "i64.store", "store 64-bit integer");
    mem!(0x38, "f32.store", "store 32-bit float");
    mem!(0x39, "f64.store", "store 64-bit float");
    mem!(0x3A, "i32.store8", "store 8-bit wrap");
    mem!(0x3B, "i32.store16", "store 16-bit wrap");
    mem!(0x3C, "i64.store8", "store 8-bit wrap → i64");
    mem!(0x3D, "i64.store16", "store 16-bit wrap → i64");
    mem!(0x3E, "i64.store32", "store 32-bit wrap → i64");
    mem!(0x3F, "memory.size", "current memory size (pages)");
    mem!(0x40, "memory.grow", "grow memory by pages");

    // ── Numeric constants ─────────────────────────────────────────────
    macro_rules! num {
        ($byte:expr, $mnemonic:literal, $desc:literal) => {
            table[$byte as usize] = Some(OpcodeInfo {
                mnemonic: $mnemonic,
                instrument: Instrument::Pad,
                description: $desc,
            });
        };
    }

    num!(0x41, "i32.const", "push i32 immediate");
    num!(0x42, "i64.const", "push i64 immediate");
    num!(0x43, "f32.const", "push f32 immediate");
    num!(0x44, "f64.const", "push f64 immediate");

    // ── i32 comparison ────────────────────────────────────────────────
    num!(0x45, "i32.eqz", "i32 compare equal zero");
    num!(0x46, "i32.eq", "i32 compare equal");
    num!(0x47, "i32.ne", "i32 compare not equal");
    num!(0x48, "i32.lt_s", "i32 signed less than");
    num!(0x49, "i32.lt_u", "i32 unsigned less than");
    num!(0x4A, "i32.gt_s", "i32 signed greater than");
    num!(0x4B, "i32.gt_u", "i32 unsigned greater than");
    num!(0x4C, "i32.le_s", "i32 signed less or equal");
    num!(0x4D, "i32.le_u", "i32 unsigned less or equal");
    num!(0x4E, "i32.ge_s", "i32 signed greater or equal");
    num!(0x4F, "i32.ge_u", "i32 unsigned greater or equal");

    // ── i64 comparison ────────────────────────────────────────────────
    num!(0x50, "i64.eqz", "i64 compare equal zero");
    num!(0x51, "i64.eq", "i64 compare equal");
    num!(0x52, "i64.ne", "i64 compare not equal");
    num!(0x53, "i64.lt_s", "i64 signed less than");
    num!(0x54, "i64.lt_u", "i64 unsigned less than");
    num!(0x55, "i64.gt_s", "i64 signed greater than");
    num!(0x56, "i64.gt_u", "i64 unsigned greater than");
    num!(0x57, "i64.le_s", "i64 signed less or equal");
    num!(0x58, "i64.le_u", "i64 unsigned less or equal");
    num!(0x59, "i64.ge_s", "i64 signed greater or equal");
    num!(0x5A, "i64.ge_u", "i64 unsigned greater or equal");

    // ── f32 comparison ────────────────────────────────────────────────
    num!(0x5B, "f32.eq", "f32 compare equal");
    num!(0x5C, "f32.ne", "f32 compare not equal");
    num!(0x5D, "f32.lt", "f32 less than");
    num!(0x5E, "f32.gt", "f32 greater than");
    num!(0x5F, "f32.le", "f32 less or equal");
    num!(0x60, "f32.ge", "f32 greater or equal");

    // ── f64 comparison ────────────────────────────────────────────────
    num!(0x61, "f64.eq", "f64 compare equal");
    num!(0x62, "f64.ne", "f64 compare not equal");
    num!(0x63, "f64.lt", "f64 less than");
    num!(0x64, "f64.gt", "f64 greater than");
    num!(0x65, "f64.le", "f64 less or equal");
    num!(0x66, "f64.ge", "f64 greater or equal");

    // ── i32 arithmetic / bitwise ──────────────────────────────────────
    num!(0x67, "i32.clz", "i32 count leading zeros");
    num!(0x68, "i32.ctz", "i32 count trailing zeros");
    num!(0x69, "i32.popcnt", "i32 population count");
    num!(0x6A, "i32.add", "i32 addition");
    num!(0x6B, "i32.sub", "i32 subtraction");
    num!(0x6C, "i32.mul", "i32 multiplication");
    num!(0x6D, "i32.div_s", "i32 signed division");
    num!(0x6E, "i32.div_u", "i32 unsigned division");
    num!(0x6F, "i32.rem_s", "i32 signed remainder");
    num!(0x70, "i32.rem_u", "i32 unsigned remainder");
    num!(0x71, "i32.and", "i32 bitwise AND");
    num!(0x72, "i32.or", "i32 bitwise OR");
    num!(0x73, "i32.xor", "i32 bitwise XOR");
    num!(0x74, "i32.shl", "i32 shift left");
    num!(0x75, "i32.shr_s", "i32 signed shift right");
    num!(0x76, "i32.shr_u", "i32 unsigned shift right");
    num!(0x77, "i32.rotl", "i32 rotate left");
    num!(0x78, "i32.rotr", "i32 rotate right");

    // ── i64 arithmetic / bitwise ──────────────────────────────────────
    num!(0x79, "i64.clz", "i64 count leading zeros");
    num!(0x7A, "i64.ctz", "i64 count trailing zeros");
    num!(0x7B, "i64.popcnt", "i64 population count");
    num!(0x7C, "i64.add", "i64 addition");
    num!(0x7D, "i64.sub", "i64 subtraction");
    num!(0x7E, "i64.mul", "i64 multiplication");
    num!(0x7F, "i64.div_s", "i64 signed division");
    num!(0x80, "i64.div_u", "i64 unsigned division");
    num!(0x81, "i64.rem_s", "i64 signed remainder");
    num!(0x82, "i64.rem_u", "i64 unsigned remainder");
    num!(0x83, "i64.and", "i64 bitwise AND");
    num!(0x84, "i64.or", "i64 bitwise OR");
    num!(0x85, "i64.xor", "i64 bitwise XOR");
    num!(0x86, "i64.shl", "i64 shift left");
    num!(0x87, "i64.shr_s", "i64 signed shift right");
    num!(0x88, "i64.shr_u", "i64 unsigned shift right");
    num!(0x89, "i64.rotl", "i64 rotate left");
    num!(0x8A, "i64.rotr", "i64 rotate right");

    // ── f32 arithmetic ────────────────────────────────────────────────
    num!(0x8B, "f32.abs", "f32 absolute value");
    num!(0x8C, "f32.neg", "f32 negation");
    num!(0x8D, "f32.ceil", "f32 ceiling");
    num!(0x8E, "f32.floor", "f32 floor");
    num!(0x8F, "f32.trunc", "f32 truncation");
    num!(0x90, "f32.nearest", "f32 nearest integer");
    num!(0x91, "f32.sqrt", "f32 square root");
    num!(0x92, "f32.add", "f32 addition");
    num!(0x93, "f32.sub", "f32 subtraction");
    num!(0x94, "f32.mul", "f32 multiplication");
    num!(0x95, "f32.div", "f32 division");
    num!(0x96, "f32.min", "f32 minimum");
    num!(0x97, "f32.max", "f32 maximum");
    num!(0x98, "f32.copysign", "f32 copysign");

    // ── f64 arithmetic ────────────────────────────────────────────────
    num!(0x99, "f64.abs", "f64 absolute value");
    num!(0x9A, "f64.neg", "f64 negation");
    num!(0x9B, "f64.ceil", "f64 ceiling");
    num!(0x9C, "f64.floor", "f64 floor");
    num!(0x9D, "f64.trunc", "f64 truncation");
    num!(0x9E, "f64.nearest", "f64 nearest integer");
    num!(0x9F, "f64.sqrt", "f64 square root");
    num!(0xA0, "f64.add", "f64 addition");
    num!(0xA1, "f64.sub", "f64 subtraction");
    num!(0xA2, "f64.mul", "f64 multiplication");
    num!(0xA3, "f64.div", "f64 division");
    num!(0xA4, "f64.min", "f64 minimum");
    num!(0xA5, "f64.max", "f64 maximum");
    num!(0xA6, "f64.copysign", "f64 copysign");

    // ── Conversions ───────────────────────────────────────────────────
    num!(0xA7, "i32.wrap_i64", "wrap i64 → i32");
    num!(0xA8, "i32.trunc_f32_s", "trunc f32 → i32 signed");
    num!(0xA9, "i32.trunc_f32_u", "trunc f32 → i32 unsigned");
    num!(0xAA, "i32.trunc_f64_s", "trunc f64 → i32 signed");
    num!(0xAB, "i32.trunc_f64_u", "trunc f64 → i32 unsigned");
    num!(0xAC, "i64.extend_i32_s", "extend i32 → i64 signed");
    num!(0xAD, "i64.extend_i32_u", "extend i32 → i64 unsigned");
    num!(0xAE, "i64.trunc_f32_s", "trunc f32 → i64 signed");
    num!(0xAF, "i64.trunc_f32_u", "trunc f32 → i64 unsigned");
    num!(0xB0, "i64.trunc_f64_s", "trunc f64 → i64 signed");
    num!(0xB1, "i64.trunc_f64_u", "trunc f64 → i64 unsigned");
    num!(0xB2, "f32.convert_i32_s", "convert i32 → f32 signed");
    num!(0xB3, "f32.convert_i32_u", "convert i32 → f32 unsigned");
    num!(0xB4, "f32.convert_i64_s", "convert i64 → f32 signed");
    num!(0xB5, "f32.convert_i64_u", "convert i64 → f32 unsigned");
    num!(0xB6, "f32.demote_f64", "demote f64 → f32");
    num!(0xB7, "f64.convert_i32_s", "convert i32 → f64 signed");
    num!(0xB8, "f64.convert_i32_u", "convert i32 → f64 unsigned");
    num!(0xB9, "f64.convert_i64_s", "convert i64 → f64 signed");
    num!(0xBA, "f64.convert_i64_u", "convert i64 → f64 unsigned");
    num!(0xBB, "f64.promote_f32", "promote f32 → f64");

    // ── Other / misc ──────────────────────────────────────────────────
    macro_rules! other {
        ($byte:expr, $mnemonic:literal, $desc:literal) => {
            table[$byte as usize] = Some(OpcodeInfo {
                mnemonic: $mnemonic,
                instrument: Instrument::Percussion,
                description: $desc,
            });
        };
    }

    other!(0xFC, "fc_prefix", "multi-byte prefix (misc)");
    other!(0xFD, "simd_prefix", "multi-byte prefix (SIMD)");
    other!(0xFE, "atomics_prefix", "multi-byte prefix (threads)");

    table
};
