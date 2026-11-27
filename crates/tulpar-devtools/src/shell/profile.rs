//! Multi-profile management and ephemeral Incognito session isolation.
//! Strictly conforms to M021:
//! - Multi-profile storage directory separation.
//! - Incognito mode uses ephemeral in-memory SQLite and isolated cookie jar.
//! - Zero disk persistence in Incognito; complete isolation from regular profiles.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tulpar_net::CookieJar;
use tulpar_storage::StorageEngine;

#[derive(Debug, Clone)]
pub struct UserProfile {
    pub name: String,
    pub is_incognito: bool,
    pub data_dir: PathBuf,
}

pub struct IncognitoSession {
    pub session_id: String,
    pub cookie_jar: CookieJar,
    pub storage_engine: StorageEngine,
}

impl IncognitoSession {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            cookie_jar: CookieJar::new(),
            storage_engine: StorageEngine::in_memory().expect("in-memory storage engine"),
        }
    }
}

pub struct ProfileManager {
    base_data_dir: PathBuf,
    profiles: HashMap<String, UserProfile>,
    active_profile_name: String,
    incognito_sessions: HashMap<String, IncognitoSession>,
}

impl ProfileManager {
    pub fn new(base_data_dir: impl AsRef<Path>) -> Self {
        let base = base_data_dir.as_ref().to_path_buf();
        let default_dir = base.join("Default");

        let mut profiles = HashMap::new();
        profiles.insert(
            "Default".to_string(),
            UserProfile {
                name: "Default".to_string(),
                is_incognito: false,
                data_dir: default_dir,
            },
        );

        Self {
            base_data_dir: base,
            profiles,
            active_profile_name: "Default".to_string(),
            incognito_sessions: HashMap::new(),
        }
    }

    /// Creates a new named persistent profile with isolated storage directory.
    pub fn create_profile(&mut self, name: &str) -> Result<UserProfile, String> {
        if self.profiles.contains_key(name) {
            return Err(format!("Profile '{}' already exists", name));
        }

        let dir = self.base_data_dir.join(format!("Profile_{}", name));
        let profile = UserProfile {
            name: name.to_string(),
            is_incognito: false,
            data_dir: dir,
        };

        self.profiles.insert(name.to_string(), profile.clone());
        Ok(profile)
    }

    /// Launches an ephemeral Incognito session with in-memory storage.
    pub fn create_incognito_session(&mut self, session_id: &str) -> &mut IncognitoSession {
        self.incognito_sessions
            .entry(session_id.to_string())
            .or_insert_with(|| IncognitoSession::new(session_id))
    }

    /// Closes and permanently wipes an Incognito session from memory.
    pub fn close_incognito_session(&mut self, session_id: &str) -> bool {
        self.incognito_sessions.remove(session_id).is_some()
    }

    pub fn active_profile(&self) -> &UserProfile {
        self.profiles
            .get(&self.active_profile_name)
            .expect("active profile")
    }

    pub fn list_profiles(&self) -> Vec<&UserProfile> {
        self.profiles.values().collect()
    }
}
