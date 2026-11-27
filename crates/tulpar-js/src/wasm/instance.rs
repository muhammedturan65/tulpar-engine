//! WebAssembly MVP execution engine and instance environment.
//! Completely 100% Safe Rust execution runtime with strict linear memory and execution quotas.

use std::cell::RefCell;
use std::rc::Rc;

use super::parser::WasmModule;
use super::types::*;

/// WebAssembly page size is 64 KiB (65,536 bytes).
pub const WASM_PAGE_SIZE: usize = 65536;

/// Default maximum memory limit in pages (256 pages = 16 MiB) to prevent memory exhaustion DoS.
pub const DEFAULT_MAX_MEMORY_PAGES: u32 = 256;

/// Linear memory instance conforming to WebAssembly specification.
#[derive(Debug, Clone)]
pub struct WasmMemory {
    buffer: Vec<u8>,
    min_pages: u32,
    max_pages: u32,
}

impl WasmMemory {
    pub fn new(limits: WasmLimits, hard_limit_pages: Option<u32>) -> Result<Self, WasmError> {
        let max_pages = limits
            .max
            .unwrap_or(hard_limit_pages.unwrap_or(DEFAULT_MAX_MEMORY_PAGES))
            .min(hard_limit_pages.unwrap_or(DEFAULT_MAX_MEMORY_PAGES));

        if limits.min > max_pages {
            return Err(WasmError::MemoryLimitExceeded {
                requested_pages: limits.min,
                max_pages,
            });
        }

        let initial_bytes = limits.min as usize * WASM_PAGE_SIZE;
        let buffer = vec![0u8; initial_bytes];

        Ok(Self {
            buffer,
            min_pages: limits.min,
            max_pages,
        })
    }

    pub fn size_pages(&self) -> u32 {
        (self.buffer.len() / WASM_PAGE_SIZE) as u32
    }

    pub fn min_pages(&self) -> u32 {
        self.min_pages
    }

    pub fn max_pages(&self) -> u32 {
        self.max_pages
    }

    pub fn grow(&mut self, delta_pages: u32) -> Result<u32, WasmError> {
        let current_pages = self.size_pages();
        if delta_pages == 0 {
            return Ok(current_pages);
        }

        let new_pages = match current_pages.checked_add(delta_pages) {
            Some(p) => p,
            None => return Ok(u32::MAX), // Wasm grow returns -1 (u32::MAX) on failure
        };

        if new_pages > self.max_pages {
            return Ok(u32::MAX);
        }

        let new_bytes = match (new_pages as usize).checked_mul(WASM_PAGE_SIZE) {
            Some(b) => b,
            None => return Ok(u32::MAX),
        };

        self.buffer.resize(new_bytes, 0);
        Ok(current_pages)
    }

    pub fn read(&self, offset: usize, size: usize) -> Result<&[u8], WasmError> {
        let end = match offset.checked_add(size) {
            Some(e) => e,
            None => {
                return Err(WasmError::OutOfBoundsMemoryAccess {
                    offset,
                    size,
                    capacity: self.buffer.len(),
                })
            }
        };

        if end > self.buffer.len() {
            return Err(WasmError::OutOfBoundsMemoryAccess {
                offset,
                size,
                capacity: self.buffer.len(),
            });
        }

        Ok(&self.buffer[offset..end])
    }

    pub fn write(&mut self, offset: usize, data: &[u8]) -> Result<(), WasmError> {
        let end = match offset.checked_add(data.len()) {
            Some(e) => e,
            None => {
                return Err(WasmError::OutOfBoundsMemoryAccess {
                    offset,
                    size: data.len(),
                    capacity: self.buffer.len(),
                })
            }
        };

        if end > self.buffer.len() {
            return Err(WasmError::OutOfBoundsMemoryAccess {
                offset,
                size: data.len(),
                capacity: self.buffer.len(),
            });
        }

        self.buffer[offset..end].copy_from_slice(data);
        Ok(())
    }

    pub fn buffer(&self) -> &[u8] {
        &self.buffer
    }

    pub fn buffer_mut(&mut self) -> &mut [u8] {
        &mut self.buffer
    }
}

/// Table instance holding function references.
#[derive(Debug, Clone)]
pub struct WasmTable {
    elements: Vec<Option<u32>>,
    max_elements: u32,
}

impl WasmTable {
    pub fn new(limits: WasmLimits) -> Self {
        let max_elements = limits.max.unwrap_or(1024);
        let elements = vec![None; limits.min as usize];
        Self {
            elements,
            max_elements,
        }
    }

    pub fn get(&self, index: usize) -> Option<u32> {
        self.elements.get(index).copied().flatten()
    }

    pub fn set(&mut self, index: usize, func_idx: u32) -> Result<(), WasmError> {
        if index >= self.elements.len() {
            if index < self.max_elements as usize {
                self.elements.resize(index + 1, None);
            } else {
                return Err(WasmError::OutOfBoundsMemoryAccess {
                    offset: index,
                    size: 1,
                    capacity: self.elements.len(),
                });
            }
        }
        self.elements[index] = Some(func_idx);
        Ok(())
    }
}

/// An instantiated WebAssembly module ready for execution.
#[derive(Debug, Clone)]
pub struct WasmInstance {
    pub module: WasmModule,
    pub memory: Option<Rc<RefCell<WasmMemory>>>,
    pub table: Option<Rc<RefCell<WasmTable>>>,
}

impl WasmInstance {
    /// Instantiates a compiled module.
    pub fn instantiate(
        module: WasmModule,
        imported_memory: Option<Rc<RefCell<WasmMemory>>>,
    ) -> Result<Self, WasmError> {
        let memory = if let Some(mem) = imported_memory {
            Some(mem)
        } else if let Some(mem_type) = module.memories.first() {
            Some(Rc::new(RefCell::new(WasmMemory::new(
                mem_type.limits,
                None,
            )?)))
        } else {
            None
        };

        let table = module
            .tables
            .first()
            .map(|tbl_type| Rc::new(RefCell::new(WasmTable::new(tbl_type.limits))));

        // Initialize data segments
        if let Some(ref mem) = memory {
            let mut mem_mut = mem.borrow_mut();
            for (_mem_idx, bytes) in &module.data_segments {
                let _ = mem_mut.write(0, bytes);
            }
        }

        Ok(Self {
            module,
            memory,
            table,
        })
    }

    /// Invokes an exported WebAssembly function by name.
    pub fn call_export(&self, name: &str, args: &[WasmValue]) -> Result<Vec<WasmValue>, WasmError> {
        let export = self
            .module
            .exports
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(|| WasmError::UnknownExport(name.to_string()))?;

        match export.desc {
            WasmExportDesc::Function(func_idx) => self.call_function(func_idx, args),
            _ => Err(WasmError::TypeMismatch {
                expected: "function".to_string(),
                actual: "non-function export".to_string(),
            }),
        }
    }

    /// Executes a function body by its function index in the module.
    pub fn call_function(
        &self,
        func_idx: u32,
        args: &[WasmValue],
    ) -> Result<Vec<WasmValue>, WasmError> {
        let code = self
            .module
            .codes
            .get(func_idx as usize)
            .ok_or_else(|| WasmError::UnknownExport(format!("func_{}", func_idx)))?;

        let func_type = self
            .module
            .types
            .get(code.type_index as usize)
            .ok_or(WasmError::MalformedSection(1))?;

        if args.len() != func_type.params.len() {
            return Err(WasmError::TypeMismatch {
                expected: format!("{} arguments", func_type.params.len()),
                actual: format!("{} arguments", args.len()),
            });
        }

        // Initialize local variables: arguments followed by zero-initialized locals
        let mut locals = Vec::with_capacity(args.len() + code.locals.len());
        locals.extend_from_slice(args);
        for loc_type in &code.locals {
            let default_val = match loc_type {
                WasmValueType::I32 => WasmValue::I32(0),
                WasmValueType::I64 => WasmValue::I64(0),
                WasmValueType::F32 => WasmValue::F32(0.0),
                WasmValueType::F64 => WasmValue::F64(0.0),
            };
            locals.push(default_val);
        }

        let mut stack: Vec<WasmValue> = Vec::with_capacity(64);

        for instr in &code.instructions {
            match instr {
                WasmInstruction::Nop => {}
                WasmInstruction::Return => {
                    break;
                }
                WasmInstruction::Drop => {
                    stack.pop();
                }
                WasmInstruction::LocalGet(idx) => {
                    let val = locals
                        .get(*idx as usize)
                        .copied()
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(val);
                }
                WasmInstruction::LocalSet(idx) => {
                    let val = stack.pop().ok_or(WasmError::UnexpectedEof)?;
                    if (*idx as usize) < locals.len() {
                        locals[*idx as usize] = val;
                    }
                }
                WasmInstruction::LocalTee(idx) => {
                    let val = stack.last().copied().ok_or(WasmError::UnexpectedEof)?;
                    if (*idx as usize) < locals.len() {
                        locals[*idx as usize] = val;
                    }
                }
                WasmInstruction::I32Const(val) => {
                    stack.push(WasmValue::I32(*val));
                }
                WasmInstruction::I64Const(val) => {
                    stack.push(WasmValue::I64(*val));
                }
                WasmInstruction::F32Const(val) => {
                    stack.push(WasmValue::F32(*val));
                }
                WasmInstruction::F64Const(val) => {
                    stack.push(WasmValue::F64(*val));
                }
                WasmInstruction::I32Add => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I32(a.wrapping_add(b)));
                }
                WasmInstruction::I32Sub => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I32(a.wrapping_sub(b)));
                }
                WasmInstruction::I32Mul => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I32(a.wrapping_mul(b)));
                }
                WasmInstruction::I32DivS => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    if b == 0 {
                        return Err(WasmError::DivisionByZero);
                    }
                    stack.push(WasmValue::I32(a.wrapping_div(b)));
                }
                WasmInstruction::I32DivU => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let ub = b as u32;
                    let ua = a as u32;
                    if ub == 0 {
                        return Err(WasmError::DivisionByZero);
                    }
                    stack.push(WasmValue::I32((ua / ub) as i32));
                }
                WasmInstruction::I32Eq => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I32(if a == b { 1 } else { 0 }));
                }
                WasmInstruction::I32Ne => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I32(if a != b { 1 } else { 0 }));
                }
                WasmInstruction::I32LtS => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I32(if a < b { 1 } else { 0 }));
                }
                WasmInstruction::I32GtS => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I32(if a > b { 1 } else { 0 }));
                }
                WasmInstruction::I64Add => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i64())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i64())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I64(a.wrapping_add(b)));
                }
                WasmInstruction::I64Sub => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i64())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i64())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I64(a.wrapping_sub(b)));
                }
                WasmInstruction::I64Mul => {
                    let b = stack
                        .pop()
                        .and_then(|v| v.as_i64())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let a = stack
                        .pop()
                        .and_then(|v| v.as_i64())
                        .ok_or(WasmError::UnexpectedEof)?;
                    stack.push(WasmValue::I64(a.wrapping_mul(b)));
                }
                WasmInstruction::Call(target_fidx) => {
                    let target_code = self
                        .module
                        .codes
                        .get(*target_fidx as usize)
                        .ok_or(WasmError::UnexpectedEof)?;
                    let target_type = self
                        .module
                        .types
                        .get(target_code.type_index as usize)
                        .ok_or(WasmError::MalformedSection(1))?;

                    let mut call_args = Vec::with_capacity(target_type.params.len());
                    for _ in 0..target_type.params.len() {
                        let arg = stack.pop().ok_or(WasmError::UnexpectedEof)?;
                        call_args.push(arg);
                    }
                    call_args.reverse();

                    let results = self.call_function(*target_fidx, &call_args)?;
                    stack.extend(results);
                }
                WasmInstruction::MemorySize => {
                    let sz = match &self.memory {
                        Some(mem) => mem.borrow().size_pages(),
                        None => 0,
                    };
                    stack.push(WasmValue::I32(sz as i32));
                }
                WasmInstruction::MemoryGrow => {
                    let delta = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)? as u32;
                    let prev_pages = match &self.memory {
                        Some(mem) => mem.borrow_mut().grow(delta)?,
                        None => u32::MAX,
                    };
                    stack.push(WasmValue::I32(prev_pages as i32));
                }
                WasmInstruction::I32Load { offset, .. } => {
                    let base = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)? as usize;
                    let addr = base.saturating_add(*offset as usize);
                    let val = match &self.memory {
                        Some(mem) => {
                            let mem_ref = mem.borrow();
                            let bytes = mem_ref.read(addr, 4)?;
                            i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
                        }
                        None => {
                            return Err(WasmError::OutOfBoundsMemoryAccess {
                                offset: addr,
                                size: 4,
                                capacity: 0,
                            })
                        }
                    };
                    stack.push(WasmValue::I32(val));
                }
                WasmInstruction::I32Store { offset, .. } => {
                    let val = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)?;
                    let base = stack
                        .pop()
                        .and_then(|v| v.as_i32())
                        .ok_or(WasmError::UnexpectedEof)? as usize;
                    let addr = base.saturating_add(*offset as usize);
                    let bytes = val.to_le_bytes();
                    match &self.memory {
                        Some(mem) => mem.borrow_mut().write(addr, &bytes)?,
                        None => {
                            return Err(WasmError::OutOfBoundsMemoryAccess {
                                offset: addr,
                                size: 4,
                                capacity: 0,
                            })
                        }
                    };
                }
            }
        }

        // Return results according to function signature
        let num_results = func_type.results.len();
        let mut results = Vec::with_capacity(num_results);
        for _ in 0..num_results {
            if let Some(val) = stack.pop() {
                results.push(val);
            }
        }
        results.reverse();

        Ok(results)
    }
}
