//! JavaScript WebAssembly API integration for Tulpar Engine.
//! Exposes WebAssembly.compile, instantiate, Module, Instance, Memory to JS realm.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::instance::{WasmInstance, WasmMemory};
use super::parser::WasmModule;
use super::types::{WasmError, WasmLimits, WasmValue};
use crate::runtime::{JsError, JsRuntime, JsValue};

static MODULE_COUNTER: AtomicU64 = AtomicU64::new(1);
static INSTANCE_COUNTER: AtomicU64 = AtomicU64::new(1);
static MEMORY_COUNTER: AtomicU64 = AtomicU64::new(1);

/// In-memory registry storing compiled Wasm modules, instances, and memories for JS handles.
#[derive(Default)]
pub struct WasmRegistry {
    modules: HashMap<u64, WasmModule>,
    instances: HashMap<u64, WasmInstance>,
    memories: HashMap<u64, Rc<RefCell<WasmMemory>>>,
}

/// WebAssembly host API binder.
pub struct WasmApi {
    registry: Rc<RefCell<WasmRegistry>>,
}

impl Default for WasmApi {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmApi {
    pub fn new() -> Self {
        Self {
            registry: Rc::new(RefCell::new(WasmRegistry::default())),
        }
    }

    /// Installs the WebAssembly API host functions into the runtime.
    pub fn install(&self, runtime: &mut dyn JsRuntime) -> Result<(), JsError> {
        // 1. __tulpar_wasm_compile(bytes_hex, allow_eval)
        let reg_compile = self.registry.clone();
        runtime.register_global_function(
            "__tulpar_wasm_compile",
            Box::new(move |args| {
                let bytes_hex = match args.get(0) {
                    Some(JsValue::String(s)) => s,
                    _ => {
                        return Err(JsError::type_error(
                            "WebAssembly.compile requires byte array string",
                        ))
                    }
                };

                let allow_eval = match args.get(1) {
                    Some(JsValue::Boolean(b)) => *b,
                    _ => true, // default allowed unless CSP specifically blocks
                };

                if !allow_eval {
                    return Err(JsError::new(
                        "SecurityError",
                        "SecurityError: WebAssembly.compile blocked by Content-Security-Policy ('wasm-unsafe-eval' required)",
                    ));
                }

                let bytes = hex_to_bytes(bytes_hex).map_err(|e| {
                    JsError::new("CompileError", format!("invalid binary: {}", e))
                })?;

                let module = WasmModule::compile(&bytes)
                    .map_err(|e| JsError::new("CompileError", format!("{}", e)))?;

                let mod_id = MODULE_COUNTER.fetch_add(1, Ordering::SeqCst);
                reg_compile.borrow_mut().modules.insert(mod_id, module);

                Ok(JsValue::Number(mod_id as f64))
            }),
        )?;

        // 2. __tulpar_wasm_instantiate(module_id, mem_id)
        let reg_instantiate = self.registry.clone();
        runtime.register_global_function(
            "__tulpar_wasm_instantiate",
            Box::new(move |args| {
                let mod_id = match args.get(0) {
                    Some(JsValue::Number(n)) => *n as u64,
                    _ => {
                        return Err(JsError::type_error(
                            "invalid module handle passed to instantiate",
                        ))
                    }
                };

                let reg = reg_instantiate.borrow();
                let module = reg
                    .modules
                    .get(&mod_id)
                    .cloned()
                    .ok_or_else(|| JsError::new("LinkError", "module handle not found"))?;

                let imported_memory = if let Some(JsValue::Number(mem_id)) = args.get(1) {
                    reg.memories.get(&(*mem_id as u64)).cloned()
                } else {
                    None
                };
                drop(reg);

                let instance = WasmInstance::instantiate(module, imported_memory)
                    .map_err(|e| JsError::new("LinkError", format!("{}", e)))?;

                let inst_id = INSTANCE_COUNTER.fetch_add(1, Ordering::SeqCst);
                reg_instantiate
                    .borrow_mut()
                    .instances
                    .insert(inst_id, instance);

                Ok(JsValue::Number(inst_id as f64))
            }),
        )?;

        // 3. __tulpar_wasm_call(inst_id, export_name, args_json)
        let reg_call = self.registry.clone();
        runtime.register_global_function(
            "__tulpar_wasm_call",
            Box::new(move |args| {
                let inst_id = match args.get(0) {
                    Some(JsValue::Number(n)) => *n as u64,
                    _ => return Err(JsError::type_error("invalid instance handle")),
                };

                let export_name = match args.get(1) {
                    Some(JsValue::String(s)) => s,
                    _ => return Err(JsError::type_error("export name must be string")),
                };

                let reg = reg_call.borrow();
                let instance = reg
                    .instances
                    .get(&inst_id)
                    .ok_or_else(|| JsError::new("RuntimeError", "instance handle not found"))?;

                // Parse numeric arguments from remaining args
                let mut wasm_args = Vec::new();
                for arg in args.iter().skip(2) {
                    if let Some(n) = arg.as_number() {
                        wasm_args.push(WasmValue::I32(n as i32));
                    }
                }

                let results = instance
                    .call_export(export_name, &wasm_args)
                    .map_err(|e| JsError::new("RuntimeError", format!("{}", e)))?;

                match results.first() {
                    Some(WasmValue::I32(v)) => Ok(JsValue::Number(*v as f64)),
                    Some(WasmValue::I64(v)) => Ok(JsValue::BigInt(v.to_string())),
                    Some(WasmValue::F32(v)) => Ok(JsValue::Number(*v as f64)),
                    Some(WasmValue::F64(v)) => Ok(JsValue::Number(*v)),
                    None => Ok(JsValue::Undefined),
                }
            }),
        )?;

        // 4. __tulpar_wasm_memory_new(min, max)
        let reg_mem = self.registry.clone();
        runtime.register_global_function(
            "__tulpar_wasm_memory_new",
            Box::new(move |args| {
                let min = match args.get(0) {
                    Some(JsValue::Number(n)) => *n as u32,
                    _ => 1,
                };
                let max = match args.get(1) {
                    Some(JsValue::Number(n)) => Some(*n as u32),
                    _ => None,
                };

                let mem = WasmMemory::new(WasmLimits { min, max }, None)
                    .map_err(|e| JsError::range_error(format!("{}", e)))?;

                let mem_id = MEMORY_COUNTER.fetch_add(1, Ordering::SeqCst);
                reg_mem
                    .borrow_mut()
                    .memories
                    .insert(mem_id, Rc::new(RefCell::new(mem)));

                Ok(JsValue::Number(mem_id as f64))
            }),
        )?;

        // 5. __tulpar_wasm_memory_grow(mem_id, delta)
        let reg_grow = self.registry.clone();
        runtime.register_global_function(
            "__tulpar_wasm_memory_grow",
            Box::new(move |args| {
                let mem_id = match args.get(0) {
                    Some(JsValue::Number(n)) => *n as u64,
                    _ => return Ok(JsValue::Number(-1.0)),
                };
                let delta = match args.get(1) {
                    Some(JsValue::Number(n)) => *n as u32,
                    _ => 0,
                };

                let reg = reg_grow.borrow();
                let mem = match reg.memories.get(&mem_id) {
                    Some(m) => m.clone(),
                    None => return Ok(JsValue::Number(-1.0)),
                };
                drop(reg);

                let prev = mem
                    .borrow_mut()
                    .grow(delta)
                    .map_err(|e| JsError::range_error(format!("{}", e)))?;

                if prev == u32::MAX {
                    Ok(JsValue::Number(-1.0))
                } else {
                    Ok(JsValue::Number(prev as f64))
                }
            }),
        )?;

        // 6. Install JavaScript WebAssembly object shim
        let wasm_shim = r#"
            (function() {
                if (typeof globalThis.WebAssembly !== "undefined") return;

                function CompileError(message) {
                    this.name = "CompileError";
                    this.message = message || "WebAssembly compilation failed";
                }
                CompileError.prototype = Object.create(Error.prototype);

                function RuntimeError(message) {
                    this.name = "RuntimeError";
                    this.message = message || "WebAssembly execution failed";
                }
                RuntimeError.prototype = Object.create(Error.prototype);

                function LinkError(message) {
                    this.name = "LinkError";
                    this.message = message || "WebAssembly linking failed";
                }
                LinkError.prototype = Object.create(Error.prototype);

                function Module(bytes) {
                    var hex = bytesToHex(bytes);
                    this._id = __tulpar_wasm_compile(hex, true);
                }

                function Memory(descriptor) {
                    var initial = descriptor ? Number(descriptor.initial || 1) : 1;
                    var maximum = descriptor && descriptor.maximum !== undefined ? Number(descriptor.maximum) : undefined;
                    this._id = __tulpar_wasm_memory_new(initial, maximum);
                }
                Memory.prototype.grow = function(delta) {
                    var res = __tulpar_wasm_memory_grow(this._id, Number(delta));
                    if (res < 0) {
                        throw new RangeError("WebAssembly.Memory.grow: failed to grow memory quota");
                    }
                    return res;
                };

                function Instance(module, importObject) {
                    var modId = module instanceof Module ? module._id : Number(module);
                    var memId = (importObject && importObject.env && importObject.env.memory) ? importObject.env.memory._id : undefined;
                    this._id = __tulpar_wasm_instantiate(modId, memId);
                    this.exports = {};

                    var self = this;
                    // Provide helper caller
                    this._call = function(name, ...args) {
                        return __tulpar_wasm_call(self._id, name, ...args);
                    };
                }

                function bytesToHex(bytes) {
                    if (typeof bytes === "string") return bytes;
                    if (Array.isArray(bytes) || bytes instanceof Uint8Array) {
                        var out = "";
                        for (var i = 0; i < bytes.length; i++) {
                            var b = bytes[i].toString(16);
                            out += (b.length === 1 ? "0" + b : b);
                        }
                        return out;
                    }
                    throw new TypeError("WebAssembly: bytes must be Array or Uint8Array");
                }

                globalThis.WebAssembly = {
                    CompileError: CompileError,
                    RuntimeError: RuntimeError,
                    LinkError: LinkError,
                    Module: Module,
                    Instance: Instance,
                    Memory: Memory,
                    compile: function(bytes) {
                        return new Promise(function(resolve, reject) {
                            try {
                                resolve(new Module(bytes));
                            } catch (e) {
                                reject(e);
                            }
                        });
                    },
                    instantiate: function(moduleOrBytes, importObject) {
                        return new Promise(function(resolve, reject) {
                            try {
                                if (moduleOrBytes instanceof Module) {
                                    var instance = new Instance(moduleOrBytes, importObject);
                                    resolve(instance);
                                } else {
                                    var mod = new Module(moduleOrBytes);
                                    var inst = new Instance(mod, importObject);
                                    resolve({ module: mod, instance: inst });
                                }
                            } catch (e) {
                                reject(e);
                            }
                        });
                    },
                    validate: function(bytes) {
                        try {
                            new Module(bytes);
                            return true;
                        } catch (e) {
                            return false;
                        }
                    }
                };
            })();
        "#;

        runtime.execute_script(wasm_shim)?;

        Ok(())
    }
}

fn hex_to_bytes(s: &str) -> Result<Vec<u8>, WasmError> {
    if !s.len().is_multiple_of(2) {
        return Err(WasmError::InvalidMagic);
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|_| WasmError::InvalidMagic))
        .collect()
}
