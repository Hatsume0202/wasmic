//! # Wasmic — WebAssembly Bytecode Sonification Engine
//!
//! This library parses WebAssembly binary modules (`.wasm`) and converts the
//! bytecode instructions into musical note events.  Each WASM opcode category
//! is mapped to a different instrument/timbre, creating a multi-layered
//! sonification of the program's structure.
//!
//! ## Architecture
//!
//! ```text
//!   .wasm bytes ──► parser ──► ParsedWasm ──► sonifier ──► NoteEvent[]
//! ```
//!
//! The parser extracts type / function / code / export sections using a
//! hand-rolled LEB128 decoder (no external wasmparser dependency).
//! The sonifier walks each function body and emits a `NoteEvent` per opcode,
//! with pitch, duration, velocity, and instrument determined by the opcode's
//! category.

pub mod opcode;
pub mod parser;
pub mod sonifier;
pub mod utils;

use wasm_bindgen::prelude::*;

// Re-export the public API used from JavaScript.
pub use parser::ParsedWasm;
pub use sonifier::{NoteEvent, Sonifier};

/// Parse a `.wasm` binary buffer and return a JSON-serialisable
/// representation of its sections.
///
/// # Errors
///
/// Returns a JS error string when the binary does not start with the WASM
/// magic number + version, or when a section is malformed.
#[wasm_bindgen]
pub fn parse_wasm(data: &[u8]) -> Result<JsValue, JsValue> {
    // Hook into web-sys console for diagnostic logging.
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&"wasmic: parsing WASM binary...".into());

    let parsed = parser::parse(data).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let result = serde_wasm_bindgen::to_value(&parsed)
        .map_err(|e| JsValue::from_str(&format!("serialisation error: {e}")))?;
    Ok(result)
}

/// Convert a parsed WASM module (the JS value returned by `parse_wasm`)
/// into an array of `NoteEvent` objects.
///
/// `bpm` controls playback speed (60 – 200 recommended).
#[wasm_bindgen]
pub fn sonify(parsed_wasm: JsValue, bpm: f64) -> Result<JsValue, JsValue> {
    let module: ParsedWasm = serde_wasm_bindgen::from_value(parsed_wasm)
        .map_err(|e| JsValue::from_str(&format!("deserialisation error: {e}")))?;

    let mut sonifier = Sonifier::new(bpm);
    let events = sonifier.sonify_module(&module);

    let result = serde_wasm_bindgen::to_value(&events)
        .map_err(|e| JsValue::from_str(&format!("serialisation error: {e}")))?;
    Ok(result)
}
