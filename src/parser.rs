//! Hand-rolled WebAssembly binary parser.
//!
//! Walks the canonical WASM binary format:
//!
//! ```text
//! ┌──────────────────┐
//! │ magic "\0asm"    │  4 bytes
//! │ version 1        │  4 bytes (little-endian u32)
//! ├──────────────────┤
//! │ section 0        │
//! │   id: u8         │
//! │   size: u32 (LEB)│
//! │   payload ...    │
//! │ section 1        │
//! │   ...            │
//! └──────────────────┘
//! ```
//!
//! Sections we care about:
//! | id | name     | extracted data                    |
//! |----|----------|-----------------------------------|
//! |  1 | Type     | function signatures (params/ret)  |
//! |  3 | Function | type-index per function           |
//! |  7 | Export   | exported names + kind + index     |
//! | 10 | Code     | local decls + raw bytecode        |

use serde::{Deserialize, Serialize};

use crate::utils::{self, ParseError};

// ---------------------------------------------------------------------------
// Public data structures (serialised to JS)
// ---------------------------------------------------------------------------

/// Top-level parsed module — what `parse_wasm` returns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedWasm {
    /// All function signatures (the Type section).
    pub types: Vec<FuncType>,
    /// Per-function type index (the Function section).
    pub functions: Vec<u32>,
    /// Export entries (the Export section).
    pub exports: Vec<ExportEntry>,
    /// Code bodies (the Code section).
    pub code_bodies: Vec<CodeBody>,
}

/// A function signature: parameter types followed by return types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuncType {
    pub params: Vec<ValType>,
    pub results: Vec<ValType>,
}

/// Value types used in WASM signatures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValType {
    #[serde(rename = "i32")]
    I32,
    #[serde(rename = "i64")]
    I64,
    #[serde(rename = "f32")]
    F32,
    #[serde(rename = "f64")]
    F64,
}

impl ValType {
    fn from_byte(b: u8) -> Result<Self, ParseError> {
        match b {
            0x7F => Ok(ValType::I32),
            0x7E => Ok(ValType::I64),
            0x7D => Ok(ValType::F32),
            0x7C => Ok(ValType::F64),
            _ => Err(format!("unknown valtype byte: 0x{b:02X}").into()),
        }
    }
}

/// An entry in the Export section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportEntry {
    pub name: String,
    pub kind: ExportKind,
    pub index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportKind {
    #[serde(rename = "func")]
    Func,
    #[serde(rename = "table")]
    Table,
    #[serde(rename = "memory")]
    Memory,
    #[serde(rename = "global")]
    Global,
}

/// A function body from the Code section.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeBody {
    /// Number of locals of each type (the compact local-decl encoding).
    pub locals: Vec<LocalDecl>,
    /// Raw WASM bytecode instructions.
    pub bytecode: Vec<u8>,
    /// Number of bytes the body occupies (for progress / stats).
    pub body_size: u32,
}

/// A local-variable declaration (count + type).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDecl {
    pub count: u32,
    pub val_type: ValType,
}

// ---------------------------------------------------------------------------
// Top-level parse entry point
// ---------------------------------------------------------------------------

/// Parse a complete WASM binary.
pub fn parse(data: &[u8]) -> Result<ParsedWasm, ParseError> {
    let mut cursor: usize = 0;

    // 1. Magic + version --------------------------------------------------
    let magic = utils::read_bytes(data, &mut cursor, 4)?;
    if magic != b"\0asm" {
        return Err(format!(
            "bad magic — expected \\0asm, got: {}",
            utils::hex_dump(magic, 4)
        )
        .into());
    }

    let version = utils::read_bytes(data, &mut cursor, 4)?;
    let version_u32 = u32::from_le_bytes(version.try_into().unwrap());
    if version_u32 != 1 {
        return Err(format!("unsupported WASM version: {version_u32} (expected 1)").into());
    }

    // 2. Sections ---------------------------------------------------------
    let mut types: Vec<FuncType> = Vec::new();
    let mut functions: Vec<u32> = Vec::new();
    let mut exports: Vec<ExportEntry> = Vec::new();
    let mut code_bodies: Vec<CodeBody> = Vec::new();

    while cursor < data.len() {
        let section_id = utils::read_u8(data, &mut cursor)?;
        let section_size = utils::read_leb128_u32(data, &mut cursor)? as usize;
        let section_start = cursor;

        match section_id {
            1 => parse_type_section(data, &mut cursor, section_start + section_size, &mut types)?,
            3 => parse_function_section(data, &mut cursor, section_start + section_size, &mut functions)?,
            7 => parse_export_section(data, &mut cursor, section_start + section_size, &mut exports)?,
            10 => parse_code_section(data, &mut cursor, section_start + section_size, &mut code_bodies)?,
            _ => {
                // Skip unknown/custom sections.
                cursor = section_start + section_size;
            }
        }

        // Sanity — don't let a broken section size push us past EOF.
        if cursor > data.len() {
            return Err("section overflowed the binary".into());
        }
    }

    Ok(ParsedWasm {
        types,
        functions,
        exports,
        code_bodies,
    })
}

// ---------------------------------------------------------------------------
// Section parsers
// ---------------------------------------------------------------------------

/// Parse the Type section (§1).
///
/// `vec(functype)` — each functype is `0x60 param_count(params) ret_count(rets)`.
fn parse_type_section(
    data: &[u8],
    cursor: &mut usize,
    section_end: usize,
    out: &mut Vec<FuncType>,
) -> Result<(), ParseError> {
    let count = utils::read_leb128_u32(data, cursor)? as usize;
    for _ in 0..count {
        if *cursor >= section_end {
            return Err("type section truncated".into());
        }
        let form = utils::read_u8(data, cursor)?;
        if form != 0x60 {
            return Err(format!("expected functype marker 0x60, got 0x{form:02X}").into());
        }

        // Params
        let param_count = utils::read_leb128_u32(data, cursor)? as usize;
        let mut params = Vec::with_capacity(param_count);
        for _ in 0..param_count {
            params.push(ValType::from_byte(utils::read_u8(data, cursor)?)?);
        }

        // Results
        let result_count = utils::read_leb128_u32(data, cursor)? as usize;
        let mut results = Vec::with_capacity(result_count);
        for _ in 0..result_count {
            results.push(ValType::from_byte(utils::read_u8(data, cursor)?)?);
        }

        out.push(FuncType { params, results });
    }
    *cursor = section_end; // skip any padding
    Ok(())
}

/// Parse the Function section (§3) — a vector of type indices.
fn parse_function_section(
    data: &[u8],
    cursor: &mut usize,
    section_end: usize,
    out: &mut Vec<u32>,
) -> Result<(), ParseError> {
    let count = utils::read_leb128_u32(data, cursor)? as usize;
    for _ in 0..count {
        out.push(utils::read_leb128_u32(data, cursor)?);
    }
    *cursor = section_end;
    Ok(())
}

/// Parse the Export section (§7).
fn parse_export_section(
    data: &[u8],
    cursor: &mut usize,
    section_end: usize,
    out: &mut Vec<ExportEntry>,
) -> Result<(), ParseError> {
    let count = utils::read_leb128_u32(data, cursor)? as usize;
    for _ in 0..count {
        let name_len = utils::read_leb128_u32(data, cursor)? as usize;
        let name_bytes = utils::read_bytes(data, cursor, name_len)?;
        let name = String::from_utf8(name_bytes.to_vec())
            .map_err(|_| ParseError::from("export name is not valid UTF-8"))?;

        let kind_byte = utils::read_u8(data, cursor)?;
        let kind = match kind_byte {
            0x00 => ExportKind::Func,
            0x01 => ExportKind::Table,
            0x02 => ExportKind::Memory,
            0x03 => ExportKind::Global,
            b => return Err(format!("unknown export kind: 0x{b:02X}").into()),
        };
        let index = utils::read_leb128_u32(data, cursor)?;

        out.push(ExportEntry { name, kind, index });
    }
    *cursor = section_end;
    Ok(())
}

/// Parse the Code section (§10).
///
/// Each body is: `body_size (u32 LEB128), local_vec, expr (raw bytecode), 0x0B`.
fn parse_code_section(
    data: &[u8],
    cursor: &mut usize,
    section_end: usize,
    out: &mut Vec<CodeBody>,
) -> Result<(), ParseError> {
    let count = utils::read_leb128_u32(data, cursor)? as usize;
    for _ in 0..count {
        if *cursor >= section_end {
            return Err("code section truncated".into());
        }

        let body_size = utils::read_leb128_u32(data, cursor)?;
        let body_start = *cursor;
        let body_end = body_start + body_size as usize;

        if body_end > section_end {
            return Err(format!(
                "code body size {body_size} overflows section (end at {section_end}, body_end {body_end})"
            )
            .into());
        }

        // Local declarations — compressed as (count, type) pairs.
        let local_count = utils::read_leb128_u32(data, cursor)? as usize;
        let mut locals = Vec::with_capacity(local_count);
        let mut remaining = local_count;
        while remaining > 0 {
            let n = utils::read_leb128_u32(data, cursor)?;
            let t = ValType::from_byte(utils::read_u8(data, cursor)?)?;
            remaining = remaining.saturating_sub(n as usize);
            locals.push(LocalDecl {
                count: n,
                val_type: t,
            });
        }

        // Raw bytecode — capture everything up to (and including) the final
        // `0x0B` (end) marker.
        let bytecode_start = *cursor;
        // The body is `locals + expr + 0x0B`.  We already consumed locals, so
        // the bytecode slice = cursor .. body_end.
        let bytecode = data[bytecode_start..body_end].to_vec();

        *cursor = body_end;

        out.push(CodeBody {
            locals,
            bytecode,
            body_size,
        });
    }
    *cursor = section_end;
    Ok(())
}
