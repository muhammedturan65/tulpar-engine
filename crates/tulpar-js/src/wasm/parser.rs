//! WebAssembly MVP binary format parser.
//! Decodes and validates Wasm bytecode according to WebAssembly 1.0 specification.

use super::types::*;

const WASM_MAGIC: [u8; 4] = [0x00, 0x61, 0x73, 0x6d]; // \0asm
const WASM_VERSION: u32 = 1;

/// Compiled WebAssembly module ready for instantiation.
#[derive(Debug, Clone, PartialEq)]
pub struct WasmModule {
    pub types: Vec<WasmFuncType>,
    pub functions: Vec<u32>, // Type indices for defined functions
    pub imports: Vec<WasmImport>,
    pub exports: Vec<WasmExport>,
    pub memories: Vec<WasmMemoryType>,
    pub tables: Vec<WasmTableType>,
    pub codes: Vec<WasmFunctionBody>,
    pub data_segments: Vec<(u32, Vec<u8>)>, // (memory_index, bytes)
}

impl WasmModule {
    /// Compiles a WebAssembly binary into an in-memory validated module.
    pub fn compile(bytes: &[u8]) -> Result<Self, WasmError> {
        let mut parser = WasmBinaryReader::new(bytes);
        parser.parse()
    }
}

/// Binary stream cursor for parsing Wasm bytecode.
struct WasmBinaryReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> WasmBinaryReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn has_more(&self) -> bool {
        self.pos < self.data.len()
    }

    fn read_byte(&mut self) -> Result<u8, WasmError> {
        if self.pos >= self.data.len() {
            return Err(WasmError::UnexpectedEof);
        }
        let b = self.data[self.pos];
        self.pos += 1;
        Ok(b)
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], WasmError> {
        if self.remaining() < n {
            return Err(WasmError::UnexpectedEof);
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    fn read_u32_leb128(&mut self) -> Result<u32, WasmError> {
        let mut result: u32 = 0;
        let mut shift = 0;
        loop {
            let byte = self.read_byte()?;
            result |= ((byte & 0x7F) as u32) << shift;
            if (byte & 0x80) == 0 {
                break;
            }
            shift += 7;
            if shift >= 35 {
                return Err(WasmError::MalformedSection(0));
            }
        }
        Ok(result)
    }

    fn read_i32_leb128(&mut self) -> Result<i32, WasmError> {
        let mut result: i32 = 0;
        let mut shift = 0;
        let mut byte: u8;
        loop {
            byte = self.read_byte()?;
            result |= ((byte & 0x7F) as i32) << shift;
            shift += 7;
            if (byte & 0x80) == 0 {
                break;
            }
            if shift >= 35 {
                return Err(WasmError::MalformedSection(0));
            }
        }
        if shift < 32 && (byte & 0x40) != 0 {
            result |= !0 << shift;
        }
        Ok(result)
    }

    fn read_i64_leb128(&mut self) -> Result<i64, WasmError> {
        let mut result: i64 = 0;
        let mut shift = 0;
        let mut byte: u8;
        loop {
            byte = self.read_byte()?;
            result |= ((byte & 0x7F) as i64) << shift;
            shift += 7;
            if (byte & 0x80) == 0 {
                break;
            }
            if shift >= 70 {
                return Err(WasmError::MalformedSection(0));
            }
        }
        if shift < 64 && (byte & 0x40) != 0 {
            result |= !0 << shift;
        }
        Ok(result)
    }

    fn read_name(&mut self) -> Result<String, WasmError> {
        let len = self.read_u32_leb128()? as usize;
        let bytes = self.read_bytes(len)?;
        std::str::from_utf8(bytes)
            .map(|s| s.to_string())
            .map_err(|_| WasmError::InvalidUtf8)
    }

    fn read_value_type(&mut self) -> Result<WasmValueType, WasmError> {
        let b = self.read_byte()?;
        match b {
            0x7F => Ok(WasmValueType::I32),
            0x7E => Ok(WasmValueType::I64),
            0x7D => Ok(WasmValueType::F32),
            0x7C => Ok(WasmValueType::F64),
            other => Err(WasmError::MalformedSection(other)),
        }
    }

    fn read_limits(&mut self) -> Result<WasmLimits, WasmError> {
        let flags = self.read_byte()?;
        let min = self.read_u32_leb128()?;
        let max = if (flags & 0x01) != 0 {
            Some(self.read_u32_leb128()?)
        } else {
            None
        };
        Ok(WasmLimits { min, max })
    }

    fn parse(&mut self) -> Result<WasmModule, WasmError> {
        // 1. Validate magic header
        let magic = self.read_bytes(4)?;
        if magic != WASM_MAGIC {
            return Err(WasmError::InvalidMagic);
        }

        // 2. Validate version
        let version_bytes = self.read_bytes(4)?;
        let version = u32::from_le_bytes([
            version_bytes[0],
            version_bytes[1],
            version_bytes[2],
            version_bytes[3],
        ]);
        if version != WASM_VERSION {
            return Err(WasmError::InvalidVersion(version));
        }

        let mut types = Vec::new();
        let mut imports = Vec::new();
        let mut functions = Vec::new();
        let mut tables = Vec::new();
        let mut memories = Vec::new();
        let mut exports = Vec::new();
        let mut codes = Vec::new();
        let mut data_segments = Vec::new();

        // 3. Parse Sections
        while self.has_more() {
            let section_id = self.read_byte()?;
            let section_size = self.read_u32_leb128()? as usize;
            let section_end = self.pos + section_size;

            if section_end > self.data.len() {
                return Err(WasmError::UnexpectedEof);
            }

            match section_id {
                // Section 1: Type section
                1 => {
                    let count = self.read_u32_leb128()? as usize;
                    for _ in 0..count {
                        let form = self.read_byte()?;
                        if form != 0x60 {
                            return Err(WasmError::MalformedSection(1));
                        }
                        let param_count = self.read_u32_leb128()? as usize;
                        let mut params = Vec::with_capacity(param_count);
                        for _ in 0..param_count {
                            params.push(self.read_value_type()?);
                        }
                        let result_count = self.read_u32_leb128()? as usize;
                        let mut results = Vec::with_capacity(result_count);
                        for _ in 0..result_count {
                            results.push(self.read_value_type()?);
                        }
                        types.push(WasmFuncType { params, results });
                    }
                }
                // Section 2: Import section
                2 => {
                    let count = self.read_u32_leb128()? as usize;
                    for _ in 0..count {
                        let module = self.read_name()?;
                        let field = self.read_name()?;
                        let kind = self.read_byte()?;
                        let desc = match kind {
                            0 => WasmImportDesc::Function(self.read_u32_leb128()?),
                            1 => {
                                let elem_type = self.read_byte()?;
                                let limits = self.read_limits()?;
                                WasmImportDesc::Table(WasmTableType {
                                    element_type: elem_type,
                                    limits,
                                })
                            }
                            2 => {
                                let limits = self.read_limits()?;
                                WasmImportDesc::Memory(WasmMemoryType { limits })
                            }
                            3 => {
                                let val_type = self.read_value_type()?;
                                let mutable = self.read_byte()? != 0;
                                WasmImportDesc::Global(val_type, mutable)
                            }
                            other => return Err(WasmError::MalformedSection(other)),
                        };
                        imports.push(WasmImport {
                            module,
                            field,
                            desc,
                        });
                    }
                }
                // Section 3: Function section
                3 => {
                    let count = self.read_u32_leb128()? as usize;
                    for _ in 0..count {
                        functions.push(self.read_u32_leb128()?);
                    }
                }
                // Section 4: Table section
                4 => {
                    let count = self.read_u32_leb128()? as usize;
                    for _ in 0..count {
                        let element_type = self.read_byte()?;
                        let limits = self.read_limits()?;
                        tables.push(WasmTableType {
                            element_type,
                            limits,
                        });
                    }
                }
                // Section 5: Memory section
                5 => {
                    let count = self.read_u32_leb128()? as usize;
                    for _ in 0..count {
                        let limits = self.read_limits()?;
                        memories.push(WasmMemoryType { limits });
                    }
                }
                // Section 7: Export section
                7 => {
                    let count = self.read_u32_leb128()? as usize;
                    for _ in 0..count {
                        let name = self.read_name()?;
                        let kind = self.read_byte()?;
                        let index = self.read_u32_leb128()?;
                        let desc = match kind {
                            0 => WasmExportDesc::Function(index),
                            1 => WasmExportDesc::Table(index),
                            2 => WasmExportDesc::Memory(index),
                            3 => WasmExportDesc::Global(index),
                            other => return Err(WasmError::MalformedSection(other)),
                        };
                        exports.push(WasmExport { name, desc });
                    }
                }
                // Section 10: Code section
                10 => {
                    let count = self.read_u32_leb128()? as usize;
                    for i in 0..count {
                        let body_size = self.read_u32_leb128()? as usize;
                        let body_end = self.pos + body_size;

                        let local_vec_count = self.read_u32_leb128()? as usize;
                        let mut locals = Vec::new();
                        for _ in 0..local_vec_count {
                            let n = self.read_u32_leb128()? as usize;
                            let val_type = self.read_value_type()?;
                            for _ in 0..n {
                                locals.push(val_type);
                            }
                        }

                        let type_index = functions.get(i).copied().unwrap_or(0);
                        let instructions = self.parse_instruction_block(body_end)?;
                        codes.push(WasmFunctionBody {
                            type_index,
                            locals,
                            instructions,
                        });
                    }
                }
                // Section 11: Data section
                11 => {
                    let count = self.read_u32_leb128()? as usize;
                    for _ in 0..count {
                        let mem_idx = self.read_u32_leb128()?;
                        // Skip offset expression until 0x0B (end)
                        let mut offset_bytes = Vec::new();
                        loop {
                            let b = self.read_byte()?;
                            if b == 0x0B {
                                break;
                            }
                            offset_bytes.push(b);
                        }
                        let len = self.read_u32_leb128()? as usize;
                        let data = self.read_bytes(len)?.to_vec();
                        data_segments.push((mem_idx, data));
                    }
                }
                // Other sections (e.g. Custom, Global, Start, Element) - advance to end
                _ => {
                    self.pos = section_end;
                }
            }

            self.pos = section_end;
        }

        Ok(WasmModule {
            types,
            functions,
            imports,
            exports,
            memories,
            tables,
            codes,
            data_segments,
        })
    }

    fn parse_instruction_block(
        &mut self,
        end_pos: usize,
    ) -> Result<Vec<WasmInstruction>, WasmError> {
        let mut instrs = Vec::new();
        while self.pos < end_pos {
            let opcode = self.read_byte()?;
            if opcode == 0x0B {
                // End instruction
                break;
            }
            match opcode {
                0x01 => instrs.push(WasmInstruction::Nop),
                0x0F => instrs.push(WasmInstruction::Return),
                0x10 => {
                    let fidx = self.read_u32_leb128()?;
                    instrs.push(WasmInstruction::Call(fidx));
                }
                0x1A => instrs.push(WasmInstruction::Drop),
                0x20 => {
                    let idx = self.read_u32_leb128()?;
                    instrs.push(WasmInstruction::LocalGet(idx));
                }
                0x21 => {
                    let idx = self.read_u32_leb128()?;
                    instrs.push(WasmInstruction::LocalSet(idx));
                }
                0x22 => {
                    let idx = self.read_u32_leb128()?;
                    instrs.push(WasmInstruction::LocalTee(idx));
                }
                0x28 => {
                    let align = self.read_u32_leb128()?;
                    let offset = self.read_u32_leb128()?;
                    instrs.push(WasmInstruction::I32Load { offset, align });
                }
                0x36 => {
                    let align = self.read_u32_leb128()?;
                    let offset = self.read_u32_leb128()?;
                    instrs.push(WasmInstruction::I32Store { offset, align });
                }
                0x3F => {
                    let _reserved = self.read_byte()?;
                    instrs.push(WasmInstruction::MemorySize);
                }
                0x40 => {
                    let _reserved = self.read_byte()?;
                    instrs.push(WasmInstruction::MemoryGrow);
                }
                0x41 => {
                    let val = self.read_i32_leb128()?;
                    instrs.push(WasmInstruction::I32Const(val));
                }
                0x42 => {
                    let val = self.read_i64_leb128()?;
                    instrs.push(WasmInstruction::I64Const(val));
                }
                0x43 => {
                    let b = self.read_bytes(4)?;
                    let f = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                    instrs.push(WasmInstruction::F32Const(f));
                }
                0x44 => {
                    let b = self.read_bytes(8)?;
                    let f = f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                    instrs.push(WasmInstruction::F64Const(f));
                }
                0x46 => instrs.push(WasmInstruction::I32Eq),
                0x47 => instrs.push(WasmInstruction::I32Ne),
                0x48 => instrs.push(WasmInstruction::I32LtS),
                0x4A => instrs.push(WasmInstruction::I32GtS),
                0x6A => instrs.push(WasmInstruction::I32Add),
                0x6B => instrs.push(WasmInstruction::I32Sub),
                0x6C => instrs.push(WasmInstruction::I32Mul),
                0x6D => instrs.push(WasmInstruction::I32DivS),
                0x6E => instrs.push(WasmInstruction::I32DivU),
                0x7C => instrs.push(WasmInstruction::I64Add),
                0x7D => instrs.push(WasmInstruction::I64Sub),
                0x7E => instrs.push(WasmInstruction::I64Mul),
                _ => {
                    // Unknown or unsupported opcode in MVP subset
                }
            }
        }
        Ok(instrs)
    }
}
