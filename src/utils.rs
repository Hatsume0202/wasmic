//! Utility helpers — LEB128 codec, hex dump, and small parsing primitives.
//!
//! WebAssembly uses unsigned LEB128 for most integer fields (section sizes,
//! type indices, local counts, etc.) and signed LEB128 for a handful of
//! places (e.g. branch targets in `br` / `br_if`).  This module provides
//! streaming read helpers that advance a cursor through a `&[u8]` buffer.

/// Error type for low-level parsing failures.
#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "wasmic parse error: {}", self.message)
    }
}

impl From<String> for ParseError {
    fn from(message: String) -> Self {
        Self { message }
    }
}

impl From<&str> for ParseError {
    fn from(s: &str) -> Self {
        Self { message: s.to_string() }
    }
}

// ---------------------------------------------------------------------------
// LEB128 decoding
// ---------------------------------------------------------------------------

/// Read an unsigned LEB128 integer starting at `cursor`, returning the value
/// and advancing `cursor` past the consumed bytes.
///
/// Each byte contributes 7 bits; the high bit indicates whether more bytes
/// follow.  WASM limits LEB128 integers to at most 5 bytes for `u32` and
/// 10 bytes for `u64`.
pub fn read_leb128_u32(data: &[u8], cursor: &mut usize) -> Result<u32, ParseError> {
    let mut result: u32 = 0;
    let mut shift: u32 = 0;

    loop {
        if *cursor >= data.len() {
            return Err("unexpected EOF while reading LEB128 u32".into());
        }
        let byte = data[*cursor];
        *cursor += 1;

        result |= ((byte & 0x7F) as u32).checked_shl(shift).ok_or_else(|| {
            ParseError::from("LEB128 u32 overflow (shift too large)")
        })?;

        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err("LEB128 u32 too many bytes (>5)".into());
        }
    }
    Ok(result)
}

/// Read a signed LEB128 integer (used for e.g. `br` offsets).
pub fn read_leb128_i32(data: &[u8], cursor: &mut usize) -> Result<i32, ParseError> {
    let mut result: i32 = 0;
    let mut shift: u32 = 0;
    let mut byte: u8;

    loop {
        if *cursor >= data.len() {
            return Err("unexpected EOF while reading LEB128 i32".into());
        }
        byte = data[*cursor];
        *cursor += 1;

        result |= ((byte & 0x7F) as i32).checked_shl(shift).ok_or_else(|| {
            ParseError::from("LEB128 i32 overflow (shift too large)")
        })?;

        shift += 7;
        if byte & 0x80 == 0 {
            break;
        }
        if shift >= 35 {
            return Err("LEB128 i32 too many bytes (>5)".into());
        }
    }

    // Sign-extend if the most-significant bit of the last byte's 7-bit chunk
    // is set and we haven't shifted to fill the full 32 bits.
    if shift < 32 && (byte & 0x40) != 0 {
        result |= !0 << shift;
    }

    Ok(result)
}

/// Read a fixed number of bytes from `data` at `cursor`, advancing the cursor.
pub fn read_bytes<'a>(data: &'a [u8], cursor: &mut usize, len: usize) -> Result<&'a [u8], ParseError> {
    if *cursor + len > data.len() {
        return Err(format!(
            "unexpected EOF: need {len} bytes at offset {cursor} but only {} remain",
            data.len() - *cursor
        )
        .into());
    }
    let slice = &data[*cursor..*cursor + len];
    *cursor += len;
    Ok(slice)
}

/// Read a single byte.
pub fn read_u8(data: &[u8], cursor: &mut usize) -> Result<u8, ParseError> {
    if *cursor >= data.len() {
        return Err("unexpected EOF".into());
    }
    let b = data[*cursor];
    *cursor += 1;
    Ok(b)
}

/// Read a 4-byte little-endian f32.
pub fn read_f32(data: &[u8], cursor: &mut usize) -> Result<f32, ParseError> {
    let bytes = read_bytes(data, cursor, 4)?;
    Ok(f32::from_le_bytes(bytes.try_into().unwrap()))
}

/// Read an 8-byte little-endian f64.
pub fn read_f64(data: &[u8], cursor: &mut usize) -> Result<f64, ParseError> {
    let bytes = read_bytes(data, cursor, 8)?;
    Ok(f64::from_le_bytes(bytes.try_into().unwrap()))
}

/// Create a hex dump string for debug purposes (limited to `max_len` bytes).
pub fn hex_dump(data: &[u8], max_len: usize) -> String {
    let len = data.len().min(max_len);
    let hex: Vec<String> = data[..len].iter().map(|b| format!("{b:02x}")).collect();
    let s = hex.join(" ");
    if data.len() > max_len {
        format!("{s}... ({total} bytes total)", total = data.len())
    } else {
        s
    }
}
