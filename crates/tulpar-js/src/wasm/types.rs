//! WebAssembly MVP types, value representations, and instruction definitions.
//! Strictly conforms to ADR-0013 and WebAssembly 1.0 (MVP) specifications in 100% Safe Rust.

use std::fmt;

/// Value types in WebAssembly MVP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmValueType {
    I32,
    I64,
    F32,
    F64,
}

impl fmt::Display for WasmValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I32 => write!(f, "i32"),
            Self::I64 => write!(f, "i64"),
            Self::F32 => write!(f, "f32"),
            Self::F64 => write!(f, "f64"),
        }
    }
}

/// Runtime values in WebAssembly execution stack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WasmValue {
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
}

impl WasmValue {
    pub fn value_type(&self) -> WasmValueType {
        match self {
            Self::I32(_) => WasmValueType::I32,
            Self::I64(_) => WasmValueType::I64,
            Self::F32(_) => WasmValueType::F32,
            Self::F64(_) => WasmValueType::F64,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Self::I32(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::I64(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Self::F32(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::F64(v) => Some(*v),
            _ => None,
        }
    }
}

impl fmt::Display for WasmValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I32(v) => write!(f, "{}", v),
            Self::I64(v) => write!(f, "{}", v),
            Self::F32(v) => write!(f, "{}", v),
            Self::F64(v) => write!(f, "{}", v),
        }
    }
}

/// Function type signature (params -> results).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmFuncType {
    pub params: Vec<WasmValueType>,
    pub results: Vec<WasmValueType>,
}

/// Limits for memory and table definitions (min pages/elements, optional max).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmLimits {
    pub min: u32,
    pub max: Option<u32>,
}

/// Memory type definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmMemoryType {
    pub limits: WasmLimits,
}

/// Table type definition (MVP only supports funcref/anyfunc = 0x70).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WasmTableType {
    pub element_type: u8,
    pub limits: WasmLimits,
}

/// Export description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasmExportDesc {
    Function(u32),
    Table(u32),
    Memory(u32),
    Global(u32),
}

/// An exported entity from a WebAssembly module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmExport {
    pub name: String,
    pub desc: WasmExportDesc,
}

/// Import description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasmImportDesc {
    Function(u32),
    Table(WasmTableType),
    Memory(WasmMemoryType),
    Global(WasmValueType, bool),
}

/// An imported entity into a WebAssembly module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmImport {
    pub module: String,
    pub field: String,
    pub desc: WasmImportDesc,
}

/// WebAssembly MVP bytecode instructions supported by Tulpar Engine.
#[derive(Debug, Clone, PartialEq)]
pub enum WasmInstruction {
    Nop,
    Drop,
    Return,
    Call(u32),
    LocalGet(u32),
    LocalSet(u32),
    LocalTee(u32),
    I32Const(i32),
    I64Const(i64),
    F32Const(f32),
    F64Const(f64),
    I32Add,
    I32Sub,
    I32Mul,
    I32DivS,
    I32DivU,
    I32Eq,
    I32Ne,
    I32LtS,
    I32GtS,
    I64Add,
    I64Sub,
    I64Mul,
    MemorySize,
    MemoryGrow,
    I32Load { offset: u32, align: u32 },
    I32Store { offset: u32, align: u32 },
}

/// Function body representation in compiled Wasm module.
#[derive(Debug, Clone, PartialEq)]
pub struct WasmFunctionBody {
    pub type_index: u32,
    pub locals: Vec<WasmValueType>,
    pub instructions: Vec<WasmInstruction>,
}

/// WebAssembly error types.
#[derive(Debug, Clone, PartialEq)]
pub enum WasmError {
    InvalidMagic,
    InvalidVersion(u32),
    MalformedSection(u8),
    InvalidUtf8,
    UnexpectedEof,
    TypeMismatch {
        expected: String,
        actual: String,
    },
    UnknownExport(String),
    OutOfBoundsMemoryAccess {
        offset: usize,
        size: usize,
        capacity: usize,
    },
    MemoryLimitExceeded {
        requested_pages: u32,
        max_pages: u32,
    },
    CallStackExhausted,
    DivisionByZero,
    SecurityViolation(String),
}

impl fmt::Display for WasmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "WebAssembly error: magic header not detected"),
            Self::InvalidVersion(v) => {
                write!(f, "WebAssembly error: unsupported binary version {}", v)
            }
            Self::MalformedSection(s) => write!(f, "WebAssembly error: malformed section id {}", s),
            Self::InvalidUtf8 => write!(f, "WebAssembly error: invalid UTF-8 string in module"),
            Self::UnexpectedEof => write!(f, "WebAssembly error: unexpected end of binary stream"),
            Self::TypeMismatch { expected, actual } => {
                write!(
                    f,
                    "WebAssembly type mismatch: expected {}, got {}",
                    expected, actual
                )
            }
            Self::UnknownExport(name) => write!(f, "WebAssembly error: unknown export '{}'", name),
            Self::OutOfBoundsMemoryAccess {
                offset,
                size,
                capacity,
            } => {
                write!(
                    f,
                    "WebAssembly memory out of bounds: offset {} size {} exceeds capacity {}",
                    offset, size, capacity
                )
            }
            Self::MemoryLimitExceeded {
                requested_pages,
                max_pages,
            } => {
                write!(f, "WebAssembly memory limit exceeded: requested {} pages exceeds maximum {} pages", requested_pages, max_pages)
            }
            Self::CallStackExhausted => write!(f, "WebAssembly error: call stack limit exhausted"),
            Self::DivisionByZero => write!(f, "WebAssembly runtime error: integer divide by zero"),
            Self::SecurityViolation(msg) => write!(f, "WebAssembly security error: {}", msg),
        }
    }
}

impl std::error::Error for WasmError {}
