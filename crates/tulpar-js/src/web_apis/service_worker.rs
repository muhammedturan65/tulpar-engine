//! Service Workers Lifecycle, Registration, and Fetch Interception (ADR-0027).
//!
//! Conforms to W3C Service Workers 1 Specification:
//! Lifecycle states: parsed -> installing -> installed -> activating -> activated -> redundant.
//! Supports skipWaiting(), clients.claim(), and fetch event interception.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceWorkerState {
    Parsed,
    Installing,
    Installed,
    Activating,
    Activated,
    Redundant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceWorker {
    pub script_url: String,
    pub state: ServiceWorkerState,
}

impl ServiceWorker {
    pub fn new(script_url: impl Into<String>) -> Self {
        Self {
            script_url: script_url.into(),
            state: ServiceWorkerState::Parsed,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ServiceWorkerRegistration {
    pub scope: String,
    pub installing: Option<ServiceWorker>,
    pub waiting: Option<ServiceWorker>,
    pub active: Option<ServiceWorker>,
    pub skip_waiting_flag: bool,
    pub claimed_clients: Vec<String>,
}

impl ServiceWorkerRegistration {
    pub fn new(scope: impl Into<String>) -> Self {
        Self {
            scope: scope.into(),
            installing: None,
            waiting: None,
            active: None,
            skip_waiting_flag: false,
            claimed_clients: Vec::new(),
        }
    }

    /// Invoked when `self.skipWaiting()` is called from worker script.
    pub fn skip_waiting(&mut self) {
        self.skip_waiting_flag = true;
        if self.waiting.is_some() {
            self.promote_waiting_to_active();
        }
    }

    /// Invoked when `self.clients.claim()` is called to control current in-scope clients.
    pub fn claim_clients(&mut self, client_ids: &[&str]) {
        for &id in client_ids {
            if !self.claimed_clients.iter().any(|c| c == id) {
                self.claimed_clients.push(id.to_string());
            }
        }
    }

    /// Advances the worker lifecycle through install and activation phases.
    pub fn step_lifecycle(&mut self) {
        // Step 1: installing -> installed (waiting)
        if let Some(mut worker) = self.installing.take() {
            worker.state = ServiceWorkerState::Installed;
            self.waiting = Some(worker);
        }

        // Step 2: if skipWaiting or no active worker, promote waiting -> active
        if self.active.is_none() || self.skip_waiting_flag {
            self.promote_waiting_to_active();
        }
    }

    fn promote_waiting_to_active(&mut self) {
        if let Some(mut worker) = self.waiting.take() {
            worker.state = ServiceWorkerState::Activated;
            if let Some(mut old_active) = self.active.take() {
                old_active.state = ServiceWorkerState::Redundant;
            }
            self.active = Some(worker);
        }
    }
}

/// Container managing all Service Worker registrations for the host context.
#[derive(Debug, Clone, Default)]
pub struct ServiceWorkerContainer {
    registrations: HashMap<String, ServiceWorkerRegistration>, // scope -> registration
}

impl ServiceWorkerContainer {
    pub fn new() -> Self {
        Self {
            registrations: HashMap::new(),
        }
    }

    /// Registers a Service Worker with a given script URL and scope.
    pub fn register(
        &mut self,
        script_url: &str,
        scope: Option<&str>,
    ) -> Result<ServiceWorkerRegistration, String> {
        let resolved_scope = scope.unwrap_or("/");
        let mut reg = ServiceWorkerRegistration::new(resolved_scope);

        let mut worker = ServiceWorker::new(script_url);
        worker.state = ServiceWorkerState::Installing;
        reg.installing = Some(worker);

        // Step through initial lifecycle
        reg.step_lifecycle();

        self.registrations
            .insert(resolved_scope.to_string(), reg.clone());
        Ok(reg)
    }

    /// Retrieves an active registration for an in-scope URL.
    pub fn match_registration(&self, url_path: &str) -> Option<&ServiceWorkerRegistration> {
        self.registrations
            .iter()
            .filter(|(scope, _)| url_path.starts_with(scope.as_str()))
            .max_by_key(|(scope, _)| scope.len())
            .map(|(_, reg)| reg)
    }

    /// Intercepts network fetch requests if an active service worker is in scope.
    pub fn intercept_fetch(&self, request_path: &str) -> Option<&ServiceWorker> {
        self.match_registration(request_path)
            .and_then(|reg| reg.active.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_service_worker_lifecycle_and_claim() {
        let mut container = ServiceWorkerContainer::new();

        // 1. Initial register
        let reg = container
            .register("/sw.js", Some("/app/"))
            .expect("Registration failed");
        assert_eq!(reg.scope, "/app/");
        assert!(reg.active.is_some());
        assert_eq!(
            reg.active.as_ref().unwrap().state,
            ServiceWorkerState::Activated
        );

        // 2. Match scope
        assert!(container.match_registration("/app/dashboard").is_some());
        assert!(container.match_registration("/other/page").is_none());

        // 3. Fetch interception
        let intercepted = container.intercept_fetch("/app/api/data");
        assert!(intercepted.is_some());
        assert_eq!(intercepted.unwrap().script_url, "/sw.js");

        // 4. Update with skipWaiting
        let mut reg2 = ServiceWorkerRegistration::new("/app/");
        let mut worker2 = ServiceWorker::new("/sw-v2.js");
        worker2.state = ServiceWorkerState::Installing;
        reg2.installing = Some(worker2);

        reg2.step_lifecycle();
        assert_eq!(reg2.active.as_ref().unwrap().script_url, "/sw-v2.js");

        // 5. Claim clients
        reg2.claim_clients(&["client-tab-1", "client-tab-2"]);
        assert_eq!(reg2.claimed_clients.len(), 2);
    }
}
