//! Browser Process Authoritative Coordinator.
//!
//! Controls the browser coordinator process, manages process lifecycles,
//! brokers IPC channels between renderer/GPU/network/storage processes,
//! and orchestrates graceful shutdown and orphan process cleanup.

use crate::channel::IpcChannel;
use crate::crash::CrashSupervisor;
use crate::process::{ProcessExecutionMode, ProcessId, ProcessKind, ProcessMetadata};
use crate::protocol::{ProcessIpcEnvelope, ProcessIpcPayload};
use crate::site_isolation::SiteIsolationPool;
use std::collections::HashMap;

pub const BROWSER_COORDINATOR_PID: ProcessId = 1;

pub struct BrowserCoordinator {
    pub mode: ProcessExecutionMode,
    pool: SiteIsolationPool,
    channels: HashMap<ProcessId, IpcChannel>,
    pub supervisor: CrashSupervisor,
    gpu_pid: Option<ProcessId>,
    network_pid: Option<ProcessId>,
    storage_pid: Option<ProcessId>,
    next_msg_id: u64,
}

impl Default for BrowserCoordinator {
    fn default() -> Self {
        Self::new(ProcessExecutionMode::MultiProcess)
    }
}

impl BrowserCoordinator {
    pub fn new(mode: ProcessExecutionMode) -> Self {
        Self {
            mode,
            pool: SiteIsolationPool::default(),
            channels: HashMap::new(),
            supervisor: CrashSupervisor::new(),
            gpu_pid: None,
            network_pid: None,
            storage_pid: None,
            next_msg_id: 1,
        }
    }

    pub fn execution_mode(&self) -> ProcessExecutionMode {
        self.mode
    }

    pub fn active_process_count(&self) -> usize {
        self.channels.len() + 1
    }

    pub fn list_processes(&self) -> Vec<&ProcessMetadata> {
        self.pool.list_processes()
    }

    pub fn pool(&self) -> &SiteIsolationPool {
        &self.pool
    }

    pub fn pool_mut(&mut self) -> &mut SiteIsolationPool {
        &mut self.pool
    }

    /// Spawns or assigns a dedicated isolated renderer process for a schemeful site.
    pub fn assign_renderer_for_site(
        &mut self,
        tab_id: u32,
        schemeful_site: &str,
        timestamp: u64,
    ) -> (ProcessId, bool) {
        let (pid, reused) =
            self.pool
                .get_or_create_renderer_for_site(schemeful_site, timestamp, self.mode);

        if !reused {
            self.channels.insert(pid, IpcChannel::default());
        }

        self.supervisor.register_tab(tab_id, pid);
        (pid, reused)
    }

    /// Initializes and registers the GPU compositor process.
    pub fn initialize_gpu_process(&mut self, pid: ProcessId) {
        self.gpu_pid = Some(pid);
        self.channels.insert(pid, IpcChannel::default());
    }

    /// Initializes and registers the Network process.
    pub fn initialize_network_process(&mut self, pid: ProcessId) {
        self.network_pid = Some(pid);
        self.channels.insert(pid, IpcChannel::default());
    }

    /// Initializes and registers the Storage process.
    pub fn initialize_storage_process(&mut self, pid: ProcessId) {
        self.storage_pid = Some(pid);
        self.channels.insert(pid, IpcChannel::default());
    }

    /// Sends an IPC message from the browser coordinator to a target process.
    pub fn send_to_process(
        &mut self,
        target_pid: ProcessId,
        payload: ProcessIpcPayload,
    ) -> Result<(), String> {
        let channel = self
            .channels
            .get(&target_pid)
            .ok_or_else(|| format!("No active IPC channel for PID {}", target_pid))?;

        let envelope = ProcessIpcEnvelope::new(
            self.next_msg_id,
            BROWSER_COORDINATOR_PID,
            target_pid,
            payload,
        );
        self.next_msg_id += 1;

        channel
            .send(envelope)
            .map_err(|e| format!("IPC Send Error: {}", e))
    }

    /// Handles a reported or detected child process crash.
    pub fn handle_process_crash(
        &mut self,
        pid: ProcessId,
        kind: ProcessKind,
        exit_code: i32,
        raw_error: &str,
        timestamp: u64,
    ) {
        self.supervisor
            .handle_process_crash(pid, kind, exit_code, raw_error, timestamp);
        self.pool.mark_process_terminated(pid);

        // If GPU process crashed, reset GPU PID so it can be cleanly restarted
        if self.gpu_pid == Some(pid) {
            self.gpu_pid = None;
        }
    }

    /// Executes a clean graceful shutdown sequence across all child processes.
    pub fn shutdown(&mut self) {
        // Broadcast GracefulShutdown to all registered channels
        for (&pid, channel) in &self.channels {
            let envelope = ProcessIpcEnvelope::new(
                self.next_msg_id,
                BROWSER_COORDINATOR_PID,
                pid,
                ProcessIpcPayload::GracefulShutdown,
            );
            self.next_msg_id += 1;
            let _ = channel.send(envelope);
            channel.close();
        }

        self.channels.clear();
    }

    pub fn get_channel(&self, pid: ProcessId) -> Option<&IpcChannel> {
        self.channels.get(&pid)
    }

    pub fn active_renderer_count(&self) -> usize {
        self.pool.active_renderer_count()
    }

    pub fn gpu_pid(&self) -> Option<ProcessId> {
        self.gpu_pid
    }
}
