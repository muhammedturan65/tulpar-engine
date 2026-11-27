//! Background Service Worker Lifecycle and Memory Quota Management.
//! Conforms to Manifest V3 event-driven architecture.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServiceWorkerState {
    Stopped,
    Starting,
    Idle,
    Running,
    Sleeping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServiceWorkerEvent {
    OnInstalled,
    OnStartup,
    OnMessage { payload: String },
    OnAlarm { name: String },
    OnActionClicked,
}

pub struct ExtensionServiceWorker {
    pub extension_id: String,
    pub script_path: String,
    pub state: ServiceWorkerState,
    pub current_memory_bytes: usize,
    pub memory_quota_bytes: usize,
    pub handled_events_count: u64,
}

impl ExtensionServiceWorker {
    pub const DEFAULT_MEMORY_QUOTA: usize = 32 * 1024 * 1024; // 32 MiB

    pub fn new(extension_id: impl Into<String>, script_path: impl Into<String>) -> Self {
        Self {
            extension_id: extension_id.into(),
            script_path: script_path.into(),
            state: ServiceWorkerState::Stopped,
            current_memory_bytes: 1024 * 1024, // 1 MiB baseline
            memory_quota_bytes: Self::DEFAULT_MEMORY_QUOTA,
            handled_events_count: 0,
        }
    }

    /// Dispatches an event to the background service worker, waking it if asleep.
    pub fn dispatch_event(&mut self, event: ServiceWorkerEvent) -> Result<(), &'static str> {
        // Wake up worker if stopped or sleeping
        self.state = ServiceWorkerState::Running;

        // Check memory quota
        if self.current_memory_bytes > self.memory_quota_bytes {
            self.state = ServiceWorkerState::Stopped;
            return Err("Extension service worker exceeded memory quota (32 MiB); terminated");
        }

        // Process event
        match event {
            ServiceWorkerEvent::OnInstalled => {}
            ServiceWorkerEvent::OnStartup => {}
            ServiceWorkerEvent::OnMessage { .. } => {}
            ServiceWorkerEvent::OnAlarm { .. } => {}
            ServiceWorkerEvent::OnActionClicked => {}
        }

        self.handled_events_count += 1;
        // After dispatching, worker returns to Idle state
        self.state = ServiceWorkerState::Idle;
        Ok(())
    }

    /// Puts the service worker into sleeping/dormant state to conserve system resources.
    pub fn sleep(&mut self) {
        if self.state == ServiceWorkerState::Idle {
            self.state = ServiceWorkerState::Sleeping;
        }
    }

    pub fn update_memory_usage(&mut self, bytes: usize) {
        self.current_memory_bytes = bytes;
    }
}

pub struct ServiceWorkerLifecycle;

impl ServiceWorkerLifecycle {
    pub fn can_sleep(worker: &ExtensionServiceWorker) -> bool {
        worker.state == ServiceWorkerState::Idle
    }
}
