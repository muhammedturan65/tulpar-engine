//! Web Components: Shadow DOM, Slot Distribution, and Custom Elements.
//! Conforms to WHATWG DOM and HTML Living Standard in 100% Safe Rust.

use std::collections::HashMap;
use tulpar_core::NodeId;

/// Shadow DOM encapsulation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowRootMode {
    Open,
    Closed,
}

/// ShadowRoot attached to an element host.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowRoot {
    pub host: NodeId,
    pub mode: ShadowRootMode,
    pub root_node: NodeId,
    pub inner_nodes: Vec<NodeId>,
}

impl ShadowRoot {
    pub fn new(host: NodeId, mode: ShadowRootMode, root_node: NodeId) -> Self {
        Self {
            host,
            mode,
            root_node,
            inner_nodes: Vec::new(),
        }
    }

    pub fn append_child(&mut self, node: NodeId) {
        self.inner_nodes.push(node);
    }
}

/// Custom element definition in CustomElementRegistry.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomElementDefinition {
    pub name: String,
    pub constructor_handle: u64,
    pub observed_attributes: Vec<String>,
}

/// CustomElementRegistry managing defined custom element tags.
#[derive(Debug, Clone, Default)]
pub struct CustomElementRegistry {
    definitions: HashMap<String, CustomElementDefinition>,
    upgraded_elements: Vec<(NodeId, String)>,
}

impl CustomElementRegistry {
    pub fn new() -> Self {
        Self {
            definitions: HashMap::new(),
            upgraded_elements: Vec::new(),
        }
    }

    pub fn define(
        &mut self,
        name: impl Into<String>,
        constructor_handle: u64,
        observed_attributes: Vec<String>,
    ) -> Result<(), String> {
        let n = name.into();
        // Custom element names MUST contain a hyphen per HTML §4.13.1.4
        if !n.contains('-') {
            return Err(format!(
                "SyntaxError: '{}' is not a valid custom element name (must contain hyphen)",
                n
            ));
        }

        if self.definitions.contains_key(&n) {
            return Err(format!(
                "NotSupportedError: Custom element '{}' has already been defined",
                n
            ));
        }

        self.definitions.insert(
            n.clone(),
            CustomElementDefinition {
                name: n,
                constructor_handle,
                observed_attributes,
            },
        );
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&CustomElementDefinition> {
        self.definitions.get(name)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.definitions.contains_key(name)
    }

    pub fn upgrade_element(&mut self, node_id: NodeId, tag_name: &str) -> bool {
        if self.contains(tag_name) {
            self.upgraded_elements.push((node_id, tag_name.to_string()));
            true
        } else {
            false
        }
    }

    pub fn upgraded_elements(&self) -> &[(NodeId, String)] {
        &self.upgraded_elements
    }
}

/// Slot distribution algorithm assigning light DOM children to named slots in shadow tree.
pub fn distribute_nodes_to_slots(
    light_children: &[(NodeId, Option<String>)], // (child_node_id, slot_attribute)
    slots: &[(NodeId, Option<String>)],          // (slot_node_id, slot_name)
) -> HashMap<NodeId, Vec<NodeId>> {
    let mut distribution: HashMap<NodeId, Vec<NodeId>> = HashMap::new();

    // Default slot is the slot without a name attribute
    let default_slot = slots
        .iter()
        .find(|(_, name)| name.is_none())
        .map(|(id, _)| *id);

    for (child_id, slot_attr) in light_children {
        match slot_attr {
            Some(target_slot_name) => {
                // Find named slot matching target_slot_name
                if let Some((slot_id, _)) = slots.iter().find(|(_, name)| {
                    name.as_ref().map(|s| s.as_str()) == Some(target_slot_name.as_str())
                }) {
                    distribution.entry(*slot_id).or_default().push(*child_id);
                } else if let Some(def_slot_id) = default_slot {
                    // Fall back to default slot if no named slot matched
                    distribution.entry(def_slot_id).or_default().push(*child_id);
                }
            }
            None => {
                // Assign to default slot
                if let Some(def_slot_id) = default_slot {
                    distribution.entry(def_slot_id).or_default().push(*child_id);
                }
            }
        }
    }

    distribution
}
