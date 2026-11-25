//! Site Isolation and Process Reuse Engine.
//!
//! Enforces W3C / Chromium style Site Isolation:
//! Different schemeful sites (e.g. https://a.com vs https://b.com) are NEVER colocated
//! in the same renderer process. Same-site navigations reuse existing renderers.

use crate::process::{ProcessExecutionMode, ProcessId, ProcessKind, ProcessMetadata, ProcessState};
use std::collections::HashMap;

pub const DEFAULT_MAX_RENDERERS: usize = 16;

#[derive(Debug)]
pub struct SiteIsolationPool {
    max_renderers: usize,
    site_to_pid: HashMap<String, ProcessId>,
    processes: HashMap<ProcessId, ProcessMetadata>,
    next_pid: ProcessId,
}

impl Default for SiteIsolationPool {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_RENDERERS)
    }
}

impl SiteIsolationPool {
    pub fn new(max_renderers: usize) -> Self {
        Self {
            max_renderers,
            site_to_pid: HashMap::new(),
            processes: HashMap::new(),
            next_pid: 100, // Starts above browser coordinator PID (1)
        }
    }

    pub fn max_renderers(&self) -> usize {
        self.max_renderers
    }

    /// Assigns or retrieves a renderer process for a schemeful site under Site Isolation.
    /// Returns (ProcessId, was_reused).
    pub fn get_or_create_renderer_for_site(
        &mut self,
        schemeful_site: &str,
        timestamp: u64,
        mode: ProcessExecutionMode,
    ) -> (ProcessId, bool) {
        // Check if an existing healthy renderer is already dedicated to this site
        if let Some(&pid) = self.site_to_pid.get(schemeful_site) {
            if let Some(proc_meta) = self.processes.get(&pid) {
                if proc_meta.state.is_alive() {
                    return (pid, true);
                }
            }
        }

        // Must allocate a NEW distinct process for this site
        let new_pid = self.next_pid;
        self.next_pid += 1;

        let meta = ProcessMetadata::new(
            new_pid,
            ProcessKind::Renderer,
            Some(schemeful_site.to_string()),
            mode,
            timestamp,
        );

        self.processes.insert(new_pid, meta);
        self.site_to_pid.insert(schemeful_site.to_string(), new_pid);

        (new_pid, false)
    }

    /// Marks a process as crashed or terminated, removing its site binding.
    pub fn mark_process_terminated(&mut self, pid: ProcessId) {
        if let Some(proc) = self.processes.get_mut(&pid) {
            proc.state = ProcessState::Terminated;
            if let Some(ref site) = proc.assigned_site {
                self.site_to_pid.remove(site);
            }
        }
    }

    pub fn get_process(&self, pid: ProcessId) -> Option<&ProcessMetadata> {
        self.processes.get(&pid)
    }

    pub fn active_renderer_count(&self) -> usize {
        self.processes
            .values()
            .filter(|p| p.kind == ProcessKind::Renderer && p.state.is_alive())
            .count()
    }

    pub fn site_assignment_count(&self) -> usize {
        self.site_to_pid.len()
    }

    pub fn list_processes(&self) -> Vec<&ProcessMetadata> {
        let mut list: Vec<&ProcessMetadata> = self.processes.values().collect();
        list.sort_by_key(|p| p.pid);
        list
    }
}
