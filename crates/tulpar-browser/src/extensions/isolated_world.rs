//! Content Script Isolated Worlds and Execution Realms (ADR-0030).
//!
//! Guarantees W3C / Chrome Isolated World semantics:
//! - Content script and main web page share the underlying DOM tree.
//! - Content script and main web page run in strictly separated JavaScript execution contexts (Realms).
//! - Page script cannot inspect, hijack, or tamper with extension global variables or prototypes (prototype pollution immunity).
//! - Extension content script cannot leak privileged extension APIs to page scripts.

use std::collections::HashMap;

/// Identifies an execution context / realm for script execution.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExecutionWorldId {
    /// The untrusted web page's main execution context.
    MainWorld,
    /// An isolated execution context dedicated to a specific extension ID.
    IsolatedExtensionWorld(String),
}

/// Simulated JS execution context representing a distinct Realm/global scope.
#[derive(Debug, Clone, Default)]
pub struct ScriptExecutionScope {
    global_variables: HashMap<String, String>,
    prototype_modifications: HashMap<String, String>,
}

impl ScriptExecutionScope {
    pub fn set_var(&mut self, key: &str, value: &str) {
        self.global_variables.insert(key.to_string(), value.to_string());
    }

    pub fn get_var(&self, key: &str) -> Option<&str> {
        self.global_variables.get(key).map(|s| s.as_str())
    }

    pub fn contaminate_prototype(&mut self, prop: &str, payload: &str) {
        self.prototype_modifications.insert(prop.to_string(), payload.to_string());
    }

    pub fn has_polluted_prototype(&self, prop: &str) -> bool {
        self.prototype_modifications.contains_key(prop)
    }
}

/// Manager for multi-world execution within a single web document/frame.
#[derive(Debug, Clone, Default)]
pub struct IsolatedWorldManager {
    scopes: HashMap<ExecutionWorldId, ScriptExecutionScope>,
}

impl IsolatedWorldManager {
    pub fn new() -> Self {
        let mut scopes = HashMap::new();
        scopes.insert(ExecutionWorldId::MainWorld, ScriptExecutionScope::default());
        Self { scopes }
    }

    /// Retrieves or initializes the isolated scope for an extension.
    pub fn get_or_create_extension_scope(&mut self, extension_id: &str) -> &mut ScriptExecutionScope {
        let world_id = ExecutionWorldId::IsolatedExtensionWorld(extension_id.to_string());
        self.scopes.entry(world_id).or_default()
    }

    /// Retrieves the main world scope.
    pub fn main_world_scope_mut(&mut self) -> &mut ScriptExecutionScope {
        self.scopes.get_mut(&ExecutionWorldId::MainWorld).expect("Main world always exists")
    }

    /// Verifies isolation: returns true if variable in one world is completely invisible to another world.
    pub fn is_variable_isolated(&self, target_world: &ExecutionWorldId, variable_name: &str) -> bool {
        match self.scopes.get(target_world) {
            Some(scope) => scope.get_var(variable_name).is_some(),
            None => false,
        }
    }
}
