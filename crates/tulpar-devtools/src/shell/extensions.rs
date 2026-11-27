//! Extension architecture foundation (Manifest V3, isolated worlds, and lifecycle).
//! Conforms to M021:
//! - Validates Manifest V3 format and required fields.
//! - Enforces isolated world execution model for content scripts.
//! - Foundation for full Extension APIs in M023.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtensionState {
    Installed,
    Enabled,
    Disabled,
    Uninstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionManifestV3 {
    pub manifest_version: u32,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub permissions: Vec<String>,
    pub background_service_worker: Option<String>,
    pub content_scripts: Vec<ContentScriptEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentScriptEntry {
    pub matches: Vec<String>,
    pub js_files: Vec<String>,
    pub run_at: String, // "document_idle", "document_start", "document_end"
}

pub struct Extension {
    pub id: String,
    pub manifest: ExtensionManifestV3,
    pub state: ExtensionState,
    pub isolated_world_id: u32,
}

pub struct ExtensionManager {
    next_world_id: u32,
    extensions: HashMap<String, Extension>,
}

impl Default for ExtensionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtensionManager {
    pub fn new() -> Self {
        Self {
            next_world_id: 1000, // Isolated worlds start at ID 1000 to keep clear of main world 0
            extensions: HashMap::new(),
        }
    }

    /// Loads and validates an unpacked Manifest V3 extension.
    pub fn load_manifest_v3(
        &mut self,
        id: impl Into<String>,
        json_str: &str,
    ) -> Result<String, String> {
        let manifest: ExtensionManifestV3 =
            serde_json::from_str(json_str).map_err(|e| format!("Manifest parse error: {}", e))?;

        if manifest.manifest_version != 3 {
            return Err("Only Manifest V3 is supported in Tulpar Engine".to_string());
        }

        if manifest.name.is_empty() || manifest.version.is_empty() {
            return Err("Manifest requires valid 'name' and 'version'".to_string());
        }

        let ext_id = id.into();
        let world_id = self.next_world_id;
        self.next_world_id += 1;

        let ext = Extension {
            id: ext_id.clone(),
            manifest,
            state: ExtensionState::Enabled,
            isolated_world_id: world_id,
        };

        self.extensions.insert(ext_id.clone(), ext);
        Ok(ext_id)
    }

    pub fn set_state(&mut self, id: &str, state: ExtensionState) -> bool {
        if let Some(ext) = self.extensions.get_mut(id) {
            ext.state = state;
            true
        } else {
            false
        }
    }

    pub fn get_extension(&self, id: &str) -> Option<&Extension> {
        self.extensions.get(id)
    }

    pub fn has_permission(&self, id: &str, permission: &str) -> bool {
        self.extensions
            .get(id)
            .map(|ext| {
                ext.state == ExtensionState::Enabled
                    && ext.manifest.permissions.iter().any(|p| p == permission)
            })
            .unwrap_or(false)
    }

    pub fn count_enabled(&self) -> usize {
        self.extensions
            .values()
            .filter(|e| e.state == ExtensionState::Enabled)
            .count()
    }
}
