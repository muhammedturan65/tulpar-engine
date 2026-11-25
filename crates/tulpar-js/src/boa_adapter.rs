//! Boa engine adapter implementing the runtime-independent JsRuntime trait (ADR-0002).

use std::sync::Arc;

use boa_engine::{
    js_string, Context, NativeFunction, Source,
};

use crate::runtime::{JsError, JsRuntime, JsValue};

/// Boa implementation of the JsRuntime adapter.
pub struct BoaRuntimeAdapter {
    context: Context,
    instruction_count: u64,
    instruction_limit: Option<u64>,
}

// Boa Context is !Send by default due to Gc pointers, but within Tulpar's single-threaded
// event loop or isolated worker thread model, it is safely owned and operated.
unsafe impl Send for BoaRuntimeAdapter {}

impl BoaRuntimeAdapter {
    /// Creates a new Boa ECMAScript runtime instance with global realm.
    pub fn new() -> Self {
        let context = Context::default();
        Self {
            context,
            instruction_count: 0,
            instruction_limit: None,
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

    fn boa_to_tulpar_val(val: &boa_engine::JsValue) -> JsValue {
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
            let addr = obj.as_ref() as *const _ as usize as u64;
            JsValue::Object(addr)
        } else {
            JsValue::Undefined
        }
    }

    fn tulpar_to_boa_val(val: &JsValue) -> boa_engine::JsValue {
        match val {
            JsValue::Undefined => boa_engine::JsValue::undefined(),
            JsValue::Null => boa_engine::JsValue::null(),
            JsValue::Boolean(b) => boa_engine::JsValue::from(*b),
            JsValue::Number(n) => boa_engine::JsValue::from(*n),
            JsValue::String(s) => boa_engine::JsValue::from(js_string!(s.as_str())),
            JsValue::BigInt(_) => boa_engine::JsValue::null(), // fallback
            JsValue::Object(_) => boa_engine::JsValue::null(),
        }
    }

    fn convert_boa_error(err: boa_engine::JsError) -> JsError {
        let full = err.to_string();
        if let Some((name, msg)) = full.split_once(':') {
            JsError::new(name.trim(), msg.trim())
        } else {
            JsError::new("Error", full)
        }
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
                return Err(JsError::range_error("Maximum instruction limit exceeded"));
            }
        }

        let source = Source::from_bytes(script);
        match self.context.eval(source) {
            Ok(res) => {
                // HTML Living Standard: Perform microtask checkpoint at end of script execution
                let _ = self.context.run_jobs();
                Ok(Self::boa_to_tulpar_val(&res))
            }
            Err(err) => Err(Self::convert_boa_error(err)),
        }
    }

    fn register_global_function(
        &mut self,
        name: &str,
        func: Box<dyn Fn(&[JsValue]) -> Result<JsValue, JsError> + 'static>,
    ) -> Result<(), JsError> {
        let func_arc = Arc::new(func);

        // SAFETY: Closure captures Rust Arc and does not contain Boa GC-managed types.
        let native_fn = unsafe {
            NativeFunction::from_closure(move |_this, args, _context| {
                let tulpar_args: Vec<JsValue> = args.iter().map(BoaRuntimeAdapter::boa_to_tulpar_val).collect();
                match func_arc(&tulpar_args) {
                    Ok(ret) => Ok(BoaRuntimeAdapter::tulpar_to_boa_val(&ret)),
                    Err(err) => {
                        let js_err = boa_engine::JsError::from_opaque(
                            boa_engine::JsValue::from(js_string!(err.message.as_str()))
                        );
                        Err(js_err)
                    }
                }
            })
        };

        let js_name = js_string!(name);
        self.context
            .register_global_callable(js_name, 0, native_fn)
            .map_err(Self::convert_boa_error)?;

        Ok(())
    }

    fn register_global_property(&mut self, name: &str, value: JsValue) -> Result<(), JsError> {
        let global = self.context.global_object();
        let js_name = js_string!(name);
        let boa_val = Self::tulpar_to_boa_val(&value);

        global
            .set(js_name, boa_val, false, &mut self.context)
            .map_err(Self::convert_boa_error)?;

        Ok(())
    }

    fn get_global_property(&mut self, name: &str) -> Result<JsValue, JsError> {
        let global = self.context.global_object();
        let js_name = js_string!(name);

        let val = global
            .get(js_name, &mut self.context)
            .map_err(Self::convert_boa_error)?;

        Ok(Self::boa_to_tulpar_val(&val))
    }

    fn run_jobs(&mut self) -> Result<usize, JsError> {
        self.context.run_jobs().map_err(Self::convert_boa_error)?;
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_boa_adapter_eval_and_variables() {
        let mut adapter = BoaRuntimeAdapter::new();
        let val = adapter.execute_script("const a = 15; const b = 27; a + b").unwrap();
        assert_eq!(val.as_number(), Some(42.0));
    }

    #[test]
    fn test_boa_adapter_register_global_function() {
        let mut adapter = BoaRuntimeAdapter::new();
        adapter
            .register_global_function(
                "multiply",
                Box::new(|args| {
                    let a = args.get(0).and_then(|v| v.as_number()).unwrap_or(0.0);
                    let b = args.get(1).and_then(|v| v.as_number()).unwrap_or(0.0);
                    Ok(JsValue::from(a * b))
                }),
            )
            .unwrap();

        let val = adapter.execute_script("multiply(6, 7)").unwrap();
        assert_eq!(val.as_number(), Some(42.0));
    }

    #[test]
    fn test_boa_adapter_global_properties() {
        let mut adapter = BoaRuntimeAdapter::new();
        adapter.register_global_property("engineName", JsValue::from("Tulpar")).unwrap();
        let val = adapter.get_global_property("engineName").unwrap();
        assert_eq!(val.as_string(), Some("Tulpar"));
    }

    #[test]
    fn test_instruction_limit_guard() {
        let mut adapter = BoaRuntimeAdapter::new();
        adapter.set_instruction_limit(Some(2));
        assert!(adapter.execute_script("1 + 1").is_ok());
        assert!(adapter.execute_script("2 + 2").is_ok());
        let err = adapter.execute_script("3 + 3").unwrap_err();
        assert_eq!(err.name, "RangeError");
    }
}
