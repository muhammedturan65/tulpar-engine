//! Runtime-independent JavaScript engine interface and value representations.
//! Aligned with ADR-0002 to ensure complete engine isolation (e.g. Boa vs future engines).

use std::fmt;

/// Runtime-independent representation of a JavaScript value.
#[derive(Debug, Clone, PartialEq)]
pub enum JsValue {
    Undefined,
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    BigInt(String),
    Object(u64), // Opaque handle to a runtime object or element wrapper
}

impl JsValue {
    pub fn is_undefined(&self) -> bool {
        matches!(self, Self::Undefined)
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn is_null_or_undefined(&self) -> bool {
        matches!(self, Self::Null | Self::Undefined)
    }

    pub fn as_boolean(&self) -> Option<bool> {
        match self {
            Self::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_string(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_object_handle(&self) -> Option<u64> {
        match self {
            Self::Object(id) => Some(*id),
            _ => None,
        }
    }

    pub fn to_js_string(&self) -> String {
        match self {
            Self::Undefined => "undefined".to_string(),
            Self::Null => "null".to_string(),
            Self::Boolean(b) => b.to_string(),
            Self::Number(n) => {
                if n.is_nan() {
                    "NaN".to_string()
                } else if n.is_infinite() {
                    if *n > 0.0 {
                        "Infinity".to_string()
                    } else {
                        "-Infinity".to_string()
                    }
                } else if n.fract() == 0.0 && *n >= i64::MIN as f64 && *n <= i64::MAX as f64 {
                    format!("{:.0}", n)
                } else {
                    n.to_string()
                }
            }
            Self::String(s) => s.clone(),
            Self::BigInt(b) => format!("{}n", b),
            Self::Object(id) => format!("[object Object #{}]", id),
        }
    }
}

impl fmt::Display for JsValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_js_string())
    }
}

impl From<()> for JsValue {
    fn from(_: ()) -> Self {
        Self::Undefined
    }
}

impl From<bool> for JsValue {
    fn from(b: bool) -> Self {
        Self::Boolean(b)
    }
}

impl From<f64> for JsValue {
    fn from(n: f64) -> Self {
        Self::Number(n)
    }
}

impl From<i32> for JsValue {
    fn from(n: i32) -> Self {
        Self::Number(n as f64)
    }
}

impl From<u32> for JsValue {
    fn from(n: u32) -> Self {
        Self::Number(n as f64)
    }
}

impl From<usize> for JsValue {
    fn from(n: usize) -> Self {
        Self::Number(n as f64)
    }
}

impl From<&str> for JsValue {
    fn from(s: &str) -> Self {
        Self::String(s.to_string())
    }
}

impl From<String> for JsValue {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}

/// Runtime-independent representation of a JavaScript error or exception.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsError {
    pub name: String,
    pub message: String,
    pub stack: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

impl JsError {
    pub fn new(name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
            stack: None,
            line: None,
            column: None,
        }
    }

    pub fn type_error(message: impl Into<String>) -> Self {
        Self::new("TypeError", message)
    }

    pub fn reference_error(message: impl Into<String>) -> Self {
        Self::new("ReferenceError", message)
    }

    pub fn syntax_error(message: impl Into<String>) -> Self {
        Self::new("SyntaxError", message)
    }

    pub fn range_error(message: impl Into<String>) -> Self {
        Self::new("RangeError", message)
    }
}

impl fmt::Display for JsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.message)
    }
}

impl std::error::Error for JsError {}

/// Abstract interface for JavaScript runtime engines per ADR-0002.
/// The DOM binding layer interacts ONLY through this interface.
pub trait JsRuntime {
    /// Evaluates a JavaScript source code string in the global realm.
    fn execute_script(&mut self, script: &str) -> Result<JsValue, JsError>;

    /// Registers a global function accessible to JavaScript code.
    fn register_global_function(
        &mut self,
        name: &str,
        func: Box<dyn Fn(&[JsValue]) -> Result<JsValue, JsError> + 'static>,
    ) -> Result<(), JsError>;

    /// Registers a global property or object.
    fn register_global_property(&mut self, name: &str, value: JsValue) -> Result<(), JsError>;

    /// Reads a global property value.
    fn get_global_property(&mut self, name: &str) -> Result<JsValue, JsError>;

    /// Creates a new host object in the runtime realm and returns its unique handle.
    fn create_object(&mut self) -> Result<u64, JsError>;

    /// Sets a property on an object identified by handle.
    fn set_object_property(
        &mut self,
        handle: u64,
        name: &str,
        value: JsValue,
    ) -> Result<(), JsError>;

    /// Reads a property from an object identified by handle.
    fn get_object_property(&mut self, handle: u64, name: &str) -> Result<JsValue, JsError>;

    /// Defines a getter/setter accessor property on an object identified by handle.
    fn define_object_accessor(
        &mut self,
        handle: u64,
        name: &str,
        getter: Box<dyn Fn() -> Result<JsValue, JsError> + 'static>,
        setter: Option<Box<dyn Fn(JsValue) -> Result<(), JsError> + 'static>>,
    ) -> Result<(), JsError>;

    /// Defines a method on an object identified by handle.
    fn define_object_method(
        &mut self,
        handle: u64,
        name: &str,
        method: Box<dyn Fn(&[JsValue]) -> Result<JsValue, JsError> + 'static>,
    ) -> Result<(), JsError>;

    /// Invokes a JavaScript function object (e.g. callback passed to setTimeout, event listener, or microtask).
    fn call_function(
        &mut self,
        func_handle: u64,
        this_handle: Option<u64>,
        args: &[JsValue],
    ) -> Result<JsValue, JsError>;

    /// Executes any queued ECMAScript promise jobs / microtasks until idle.
    fn run_jobs(&mut self) -> Result<usize, JsError>;

    /// Triggers garbage collection if supported.
    fn gc(&mut self);

    /// Total number of instructions or evaluated operations.
    fn instruction_count(&self) -> u64;

    /// Sets an instruction execution / loop iteration limit to prevent infinite loops (DoS protection).
    fn set_instruction_limit(&mut self, limit: Option<u64>);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_js_value_representations_and_conversions() {
        assert_eq!(JsValue::Undefined.to_js_string(), "undefined");
        assert_eq!(JsValue::Null.to_js_string(), "null");
        assert_eq!(JsValue::Boolean(true).to_js_string(), "true");
        assert_eq!(JsValue::Number(42.5).to_js_string(), "42.5");
        assert_eq!(JsValue::Number(100.0).to_js_string(), "100");
        assert_eq!(JsValue::String("hello".to_string()).to_js_string(), "hello");
        assert_eq!(
            JsValue::BigInt("9007199254740991".to_string()).to_js_string(),
            "9007199254740991n"
        );

        assert!(JsValue::Undefined.is_undefined());
        assert!(JsValue::Null.is_null());
        assert!(JsValue::Null.is_null_or_undefined());
        assert_eq!(JsValue::from(true).as_boolean(), Some(true));
        assert_eq!(JsValue::from(123).as_number(), Some(123.0));
        assert_eq!(JsValue::from("tulpar").as_string(), Some("tulpar"));
        assert_eq!(JsValue::Object(99).as_object_handle(), Some(99));
    }

    #[test]
    fn test_js_error_formatting() {
        let err = JsError::type_error("expected string");
        assert_eq!(err.name, "TypeError");
        assert_eq!(err.message, "expected string");
        assert_eq!(err.to_string(), "TypeError: expected string");
    }
}
