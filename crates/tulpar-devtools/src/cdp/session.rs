//! CDP Session and Target Attachment Lifecycle.
//!
//! Tracks active target sessions, domain enablement (Page.enable, DOM.enable, etc.),
//! and ensures detached sessions reject subsequent commands.

use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct CdpSession {
    pub session_id: String,
    pub target_id: String,
    pub attached_at_epoch_sec: u64,
    pub enabled_domains: HashSet<String>,
}

#[derive(Debug, Default)]
pub struct CdpSessionManager {
    sessions: HashMap<String, CdpSession>,
    next_session_id: u64,
}

impl CdpSessionManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
            next_session_id: 1,
        }
    }

    pub fn attach_to_target(&mut self, target_id: &str, timestamp: u64) -> String {
        let session_id = format!("CB-SESSION-{}", self.next_session_id);
        self.next_session_id += 1;

        let session = CdpSession {
            session_id: session_id.clone(),
            target_id: target_id.to_string(),
            attached_at_epoch_sec: timestamp,
            enabled_domains: HashSet::new(),
        };

        self.sessions.insert(session_id.clone(), session);
        session_id
    }

    pub fn detach_session(&mut self, session_id: &str) -> bool {
        self.sessions.remove(session_id).is_some()
    }

    pub fn get_session(&self, session_id: &str) -> Option<&CdpSession> {
        self.sessions.get(session_id)
    }

    pub fn get_session_mut(&mut self, session_id: &str) -> Option<&mut CdpSession> {
        self.sessions.get_mut(session_id)
    }

    pub fn enable_domain(&mut self, session_id: &str, domain: &str) -> bool {
        if let Some(session) = self.sessions.get_mut(session_id) {
            session.enabled_domains.insert(domain.to_string());
            true
        } else {
            false
        }
    }

    pub fn is_domain_enabled(&self, session_id: &str, domain: &str) -> bool {
        self.sessions
            .get(session_id)
            .map(|s| s.enabled_domains.contains(domain))
            .unwrap_or(false)
    }

    pub fn active_session_count(&self) -> usize {
        self.sessions.len()
    }
}
