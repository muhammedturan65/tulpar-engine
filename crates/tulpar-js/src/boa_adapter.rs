//! Boa engine adapter implementing the runtime-independent JsRuntime trait (ADR-0002).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use boa_engine::{
    js_string, object::FunctionObjectBuilder, object::JsObject, property::PropertyDescriptor,
    Context, JsValue as BoaJsValue, NativeFunction, Source,
};

use crate::runtime::{JsError, JsRuntime, JsValue};

/// Helper to convert BoaJsValue to tulpar JsValue with automatic object handle registration.
fn boa_to_tulpar(
    val: &BoaJsValue,
    registry: &Rc<RefCell<HashMap<u64, JsObject>>>,
    next_handle: &Rc<RefCell<u64>>,
) -> JsValue {
    if val.is_undefined() {
        JsValue::Undefined
    } else if val.is_null() {
        JsValue::Null
    } else if let Some(b) = val.as_boolean() {
        JsValue::Boolean(b)
    } else if let Some(n) = val.as_number() {
        JsValue::Number(n)
    } else if let Some(s) = val.as_string() {
        JsValue::String(s.to_std_string_escaped())
    } else if let Some(bi) = val.as_bigint() {
        JsValue::BigInt(bi.to_string())
    } else if let Some(obj) = val.as_object() {
        // Check if object is already in registry
        let mut reg = registry.borrow_mut();
        for (id, existing) in reg.iter() {
            if JsObject::equals(existing, &obj) {
                return JsValue::Object(*id);
            }
        }
        let handle = {
            let mut nh = next_handle.borrow_mut();
            let h = *nh;
            *nh += 1;
            h
        };
        reg.insert(handle, obj.clone());
        JsValue::Object(handle)
    } else {
        JsValue::Undefined
    }
}

/// Helper to convert tulpar JsValue to BoaJsValue.
fn tulpar_to_boa(val: &JsValue, registry: &Rc<RefCell<HashMap<u64, JsObject>>>) -> BoaJsValue {
    match val {
        JsValue::Undefined => BoaJsValue::undefined(),
        JsValue::Null => BoaJsValue::null(),
        JsValue::Boolean(b) => BoaJsValue::from(*b),
        JsValue::Number(n) => BoaJsValue::from(*n),
        JsValue::String(s) => BoaJsValue::from(js_string!(s.as_str())),
        JsValue::BigInt(_) => BoaJsValue::null(),
        JsValue::Object(handle) => {
            if let Some(obj) = registry.borrow().get(handle) {
                BoaJsValue::from(obj.clone())
            } else {
                BoaJsValue::null()
            }
        }
    }
}

/// Helper to convert Boa errors to Tulpar JsError.
fn convert_boa_error(err: boa_engine::JsError) -> JsError {
    let full = err.to_string();
    let lower = full.to_lowercase();
    if lower.contains("runtimelimit")
        || lower.contains("runtime limit")
        || lower.contains("loop iteration")
        || lower.contains("recursion")
    {
        JsError::range_error(format!("Runtime limit exceeded: {}", full))
    } else if let Some((name, msg)) = full.split_once(':') {
        JsError::new(name.trim(), msg.trim())
    } else {
        JsError::new("Error", full)
    }
}

/// Boa implementation of the JsRuntime adapter.
/// Completely encapsulates all Boa-specific types behind the JsRuntime trait.
pub struct BoaRuntimeAdapter {
    context: Context,
    instruction_count: u64,
    instruction_limit: Option<u64>,
    object_registry: Rc<RefCell<HashMap<u64, JsObject>>>,
    next_handle: Rc<RefCell<u64>>,
}

impl BoaRuntimeAdapter {
    /// Creates a new Boa ECMAScript runtime instance with global realm.
    pub fn new() -> Self {
        let mut context = Context::default();
        // Default safe recursion limit
        context.runtime_limits_mut().set_recursion_limit(512);

        // Initialize ECMA-262 Annex B compatibility globals (ADR-0027)
        let annex_b_shim = r#"
            if (typeof globalThis.escape === 'undefined') {
                globalThis.escape = function(s) {
                    return encodeURI(String(s));
                };
            }
            if (typeof globalThis.unescape === 'undefined') {
                globalThis.unescape = function(s) {
                    return decodeURI(String(s));
                };
            }
            if (typeof String.prototype.substr === 'undefined') {
                String.prototype.substr = function(start, len) {
                    const str = String(this);
                    const s = start < 0 ? Math.max(str.length + start, 0) : start;
                    return len !== undefined ? str.substring(s, s + Math.max(len, 0)) : str.substring(s);
                };
            }
        "#;
        let _ = context.eval(Source::from_bytes(annex_b_shim.as_bytes()));

        Self {
            context,
            instruction_count: 0,
            instruction_limit: None,
            object_registry: Rc::new(RefCell::new(HashMap::new())),
            next_handle: Rc::new(RefCell::new(1)),
        }
    }

    /// Access the underlying Boa context for host bindings.
    pub fn context_mut(&mut self) -> &mut Context {
        &mut self.context
    }

    /// Access the underlying Boa context as read-only.
    pub fn context(&self) -> &Context {
        &self.context
    }

    fn register_object(&mut self, obj: JsObject) -> u64 {
        let handle = {
            let mut nh = self.next_handle.borrow_mut();
            let h = *nh;
            *nh += 1;
            h
        };
        self.object_registry.borrow_mut().insert(handle, obj);
        handle
    }

    fn get_object(&self, handle: u64) -> Result<JsObject, JsError> {
        self.object_registry
            .borrow()
            .get(&handle)
            .cloned()
            .ok_or_else(|| JsError::reference_error(format!("Invalid object handle: {}", handle)))
    }
}

impl Default for BoaRuntimeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl JsRuntime for BoaRuntimeAdapter {
    fn execute_script(&mut self, script: &str) -> Result<JsValue, JsError> {
        self.instruction_count += 1;
        if let Some(limit) = self.instruction_limit {
            if self.instruction_count > limit {
                return Err(JsError::range_error(format!(
                    "Instruction execution limit exceeded: {} > {}",
                    self.instruction_count, limit
                )));
            }
        }
        let source = Source::from_bytes(script);
        match self.context.eval(source) {
            Ok(res) => {
                // HTML Living Standard: Perform microtask checkpoint at end of script execution
                let _ = self.context.run_jobs();
                Ok(boa_to_tulpar(
                    &res,
                    &self.object_registry,
                    &self.next_handle,
                ))
            }
            Err(err) => Err(convert_boa_error(err)),
        }
    }

    fn register_global_function(
        &mut self,
        name: &str,
        func: Box<dyn Fn(&[JsValue]) -> Result<JsValue, JsError> + 'static>,
    ) -> Result<(), JsError> {
        let func_rc = Rc::new(func);
        let registry_clone = self.object_registry.clone();
        let next_handle_clone = self.next_handle.clone();

        // SAFETY: Closure captures Rust Rcs and contains no Boa GC-managed pointers directly.
        let native_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let tulpar_args: Vec<JsValue> = args
                    .iter()
                    .map(|v| boa_to_tulpar(v, &registry_clone, &next_handle_clone))
                    .collect();

                match func_rc(&tulpar_args) {
                    Ok(ret) => Ok(tulpar_to_boa(&ret, &registry_clone)),
                    Err(err) => {
                        let js_err =
                            boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!(err
                                .message
                                .as_str())));
                        Err(js_err)
                    }
                }
            })
        };

        let js_name = js_string!(name);
        self.context
            .register_global_callable(js_name, 0, native_fn)
            .map_err(convert_boa_error)?;

        Ok(())
    }

    fn register_global_property(&mut self, name: &str, value: JsValue) -> Result<(), JsError> {
        let global = self.context.global_object();
        let js_name = js_string!(name);
        let boa_val = tulpar_to_boa(&value, &self.object_registry);

        global
            .set(js_name, boa_val, false, &mut self.context)
            .map_err(convert_boa_error)?;

        Ok(())
    }

    fn get_global_property(&mut self, name: &str) -> Result<JsValue, JsError> {
        let global = self.context.global_object();
        let js_name = js_string!(name);

        let val = global
            .get(js_name, &mut self.context)
            .map_err(convert_boa_error)?;

        Ok(boa_to_tulpar(
            &val,
            &self.object_registry,
            &self.next_handle,
        ))
    }

    fn create_object(&mut self) -> Result<u64, JsError> {
        let obj = JsObject::with_null_proto();
        Ok(self.register_object(obj))
    }

    fn set_object_property(
        &mut self,
        handle: u64,
        name: &str,
        value: JsValue,
    ) -> Result<(), JsError> {
        let obj = self.get_object(handle)?;
        let js_name = js_string!(name);
        let boa_val = tulpar_to_boa(&value, &self.object_registry);

        obj.set(js_name, boa_val, false, &mut self.context)
            .map_err(convert_boa_error)?;

        Ok(())
    }

    fn get_object_property(&mut self, handle: u64, name: &str) -> Result<JsValue, JsError> {
        let obj = self.get_object(handle)?;
        let js_name = js_string!(name);

        let val = obj
            .get(js_name, &mut self.context)
            .map_err(convert_boa_error)?;

        Ok(boa_to_tulpar(
            &val,
            &self.object_registry,
            &self.next_handle,
        ))
    }

    fn define_object_accessor(
        &mut self,
        handle: u64,
        name: &str,
        getter: Box<dyn Fn() -> Result<JsValue, JsError> + 'static>,
        setter: Option<Box<dyn Fn(JsValue) -> Result<(), JsError> + 'static>>,
    ) -> Result<(), JsError> {
        let obj = self.get_object(handle)?;
        let getter_rc = Rc::new(getter);
        let reg_getter = self.object_registry.clone();

        // SAFETY: Closure captures Rust Rc and does not contain Boa GC-managed types.
        let getter_fn = unsafe {
            NativeFunction::from_closure(move |_this, _args, _context| match getter_rc() {
                Ok(val) => Ok(tulpar_to_boa(&val, &reg_getter)),
                Err(e) => Err(boa_engine::JsError::from_opaque(BoaJsValue::from(
                    js_string!(e.message.as_str()),
                ))),
            })
        };

        let mut desc_builder = PropertyDescriptor::builder()
            .get(FunctionObjectBuilder::new(self.context.realm(), getter_fn).build())
            .configurable(true)
            .enumerable(true);

        if let Some(s) = setter {
            let setter_rc = Rc::new(s);
            let reg_setter = self.object_registry.clone();
            let next_setter = self.next_handle.clone();

            let setter_fn = unsafe {
                NativeFunction::from_closure(move |_this, args, _context| {
                    let val = match args.get(0) {
                        Some(v) => boa_to_tulpar(v, &reg_setter, &next_setter),
                        None => JsValue::Undefined,
                    };
                    setter_rc(val).map_err(|e| {
                        boa_engine::JsError::from_opaque(BoaJsValue::from(js_string!(e
                            .message
                            .as_str())))
                    })?;
                    Ok(BoaJsValue::undefined())
                })
            };
            desc_builder = desc_builder
                .set(FunctionObjectBuilder::new(self.context.realm(), setter_fn).build());
        }

        let desc = desc_builder.build();
        let js_name = js_string!(name);
        obj.define_property_or_throw(js_name, desc, &mut self.context)
            .map_err(convert_boa_error)?;

        Ok(())
    }

    fn define_object_method(
        &mut self,
        handle: u64,
        name: &str,
        method: Box<dyn Fn(&[JsValue]) -> Result<JsValue, JsError> + 'static>,
    ) -> Result<(), JsError> {
        let obj = self.get_object(handle)?;
        let method_rc = Rc::new(method);
        let reg_method = self.object_registry.clone();
        let next_method = self.next_handle.clone();

        // SAFETY: Closure captures Rust Rc and does not contain Boa GC-managed types.
        let method_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let tulpar_args: Vec<JsValue> = args
                    .iter()
                    .map(|v| boa_to_tulpar(v, &reg_method, &next_method))
                    .collect();

                match method_rc(&tulpar_args) {
                    Ok(ret) => Ok(tulpar_to_boa(&ret, &reg_method)),
                    Err(e) => Err(boa_engine::JsError::from_opaque(BoaJsValue::from(
                        js_string!(e.message.as_str()),
                    ))),
                }
            })
        };

        let js_name = js_string!(name);
        let fn_obj = FunctionObjectBuilder::new(self.context.realm(), method_fn).build();
        obj.set(js_name, BoaJsValue::from(fn_obj), false, &mut self.context)
            .map_err(convert_boa_error)?;

        Ok(())
    }

    fn call_function(
        &mut self,
        func_handle: u64,
        this_handle: Option<u64>,
        args: &[JsValue],
    ) -> Result<JsValue, JsError> {
        let func_obj = self.get_object(func_handle)?;
        let this_val = match this_handle {
            Some(h) => BoaJsValue::from(self.get_object(h)?),
            None => BoaJsValue::undefined(),
        };

        let boa_args: Vec<BoaJsValue> = args
            .iter()
            .map(|a| tulpar_to_boa(a, &self.object_registry))
            .collect();
        match func_obj.call(&this_val, &boa_args, &mut self.context) {
            Ok(ret) => Ok(boa_to_tulpar(
                &ret,
                &self.object_registry,
                &self.next_handle,
            )),
            Err(e) => Err(convert_boa_error(e)),
        }
    }

    fn run_jobs(&mut self) -> Result<usize, JsError> {
        self.context.run_jobs().map_err(convert_boa_error)?;
        Ok(1)
    }

    fn gc(&mut self) {
        // Boa uses reference-counted GC with cycle detection
    }

    fn instruction_count(&self) -> u64 {
        self.instruction_count
    }

    fn set_instruction_limit(&mut self, limit: Option<u64>) {
        self.instruction_limit = limit;
        if let Some(l) = limit {
            self.context
                .runtime_limits_mut()
                .set_loop_iteration_limit(l);
            self.context
                .runtime_limits_mut()
                .set_recursion_limit(l.min(512) as usize);
        } else {
            self.context
                .runtime_limits_mut()
                .set_loop_iteration_limit(u64::MAX);
            self.context.runtime_limits_mut().set_recursion_limit(512);
        }
    }
}
