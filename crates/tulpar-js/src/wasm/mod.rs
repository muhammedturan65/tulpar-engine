//! WebAssembly MVP execution engine and JS integration for Tulpar Engine.
//! Fully compliant with WebAssembly 1.0 specifications and written in 100% Safe Rust per ADR-0013.

pub mod api;
pub mod instance;
pub mod parser;
pub mod types;

pub use api::WasmApi;
pub use instance::{WasmInstance, WasmMemory, DEFAULT_MAX_MEMORY_PAGES, WASM_PAGE_SIZE};
pub use parser::WasmModule;
pub use types::{
    WasmError, WasmExport, WasmExportDesc, WasmFuncType, WasmFunctionBody, WasmImport,
    WasmImportDesc, WasmInstruction, WasmLimits, WasmMemoryType, WasmTableType, WasmValue,
    WasmValueType,
};
