//! Site Isolation, Out-of-Process Iframes (OOPIF), FrameTree, and Process Swap Engine.
//!
//! Enforces W3C / Chromium style Site Isolation:
//! Different schemeful sites (e.g. https://a.com vs https://b.com) are NEVER colocated
//! in the same renderer process. Cross-origin iframes run in dedicated out-of-process
//! renderers (OOPIF), and navigations perform seamless process swaps.

use crate::process::{ProcessExecutionMode, ProcessId, ProcessKind, ProcessMetadata, ProcessState};
use std::collections::HashMap;

pub const DEFAULT_MAX_RENDERERS: usize = 16;

pub type FrameId = u64;
pub type SurfaceId = u64;

/// Lifecycle state of a Frame within the FrameTree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameState {
    Active,
    Navigating,
    Crashed,
}

/// Representation of a render frame host bound to a specific process and site.
#[derive(Debug, Clone)]
pub struct RenderFrameHost {
    pub frame_id: FrameId,
    pub process_id: ProcessId,
    pub schemeful_site: String,
    pub url: String,
    pub bounds: (f32, f32, f32, f32), // (x, y, width, height)
    pub surface_id: SurfaceId,
    pub state: FrameState,
}

impl RenderFrameHost {
    pub fn new(
        frame_id: FrameId,
        process_id: ProcessId,
        schemeful_site: impl Into<String>,
        url: impl Into<String>,
        bounds: (f32, f32, f32, f32),
        surface_id: SurfaceId,
    ) -> Self {
        Self {
            frame_id,
            process_id,
            schemeful_site: schemeful_site.into(),
            url: url.into(),
            bounds,
            surface_id,
            state: FrameState::Active,
        }
    }

    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        let (bx, by, bw, bh) = self.bounds;
        x >= bx && x <= (bx + bw) && y >= by && y <= (by + bh)
    }
}

/// Node within the hierarchical FrameTree.
#[derive(Debug, Clone)]
pub struct FrameTreeNode {
    pub frame_id: FrameId,
    pub parent_id: Option<FrameId>,
    pub current_host: RenderFrameHost,
    pub child_frames: Vec<FrameId>,
}

/// Result of navigating a frame under Site Isolation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSwapResult {
    pub frame_id: FrameId,
    pub old_process_id: ProcessId,
    pub new_process_id: ProcessId,
    pub swapped: bool,
}

/// Report summarizing crash containment across frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashContainmentReport {
    pub tab_crashed: bool,
    pub contained_iframe_count: usize,
    pub surviving_frame_count: usize,
    pub crashed_process_id: ProcessId,
}

/// Error types for cross-frame postMessage operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostMessageError {
    SourceFrameNotFound(FrameId),
    TargetFrameNotFound(FrameId),
    TargetOriginMismatch { expected: String, actual: String },
    TargetFrameCrashed(FrameId),
}

/// Site Isolation Pool managing dedicated render processes per site.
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

/// Parameters required to instantiate a child frame in the FrameTree.
#[derive(Debug, Clone)]
pub struct ChildFrameParams<'a> {
    pub parent_id: FrameId,
    pub child_site: &'a str,
    pub child_url: &'a str,
    pub bounds: (f32, f32, f32, f32),
}

impl<'a> ChildFrameParams<'a> {
    pub fn new(
        parent_id: FrameId,
        child_site: &'a str,
        child_url: &'a str,
        bounds: (f32, f32, f32, f32),
    ) -> Self {
        Self {
            parent_id,
            child_site,
            child_url,
            bounds,
        }
    }
}

/// Out-of-Process Frame Tree managing browsing context hierarchy and OOPIFs.
pub struct FrameTree {
    pub root_frame_id: FrameId,
    pub nodes: HashMap<FrameId, FrameTreeNode>,
    next_frame_id: FrameId,
    next_surface_id: SurfaceId,
}

impl FrameTree {
    /// Creates a new FrameTree with a top-level root frame for the given initial site.
    pub fn new(
        initial_site: &str,
        initial_url: &str,
        viewport_bounds: (f32, f32, f32, f32),
        pool: &mut SiteIsolationPool,
        timestamp: u64,
        mode: ProcessExecutionMode,
    ) -> Self {
        let root_id = 1;
        let (root_pid, _) = pool.get_or_create_renderer_for_site(initial_site, timestamp, mode);
        let root_surface_id = 1;

        let root_host = RenderFrameHost::new(
            root_id,
            root_pid,
            initial_site,
            initial_url,
            viewport_bounds,
            root_surface_id,
        );

        let root_node = FrameTreeNode {
            frame_id: root_id,
            parent_id: None,
            current_host: root_host,
            child_frames: Vec::new(),
        };

        let mut nodes = HashMap::new();
        nodes.insert(root_id, root_node);

        Self {
            root_frame_id: root_id,
            nodes,
            next_frame_id: 2,
            next_surface_id: 2,
        }
    }

    /// Adds a child frame (`<iframe>`) to the tree, allocating a dedicated process if cross-site.
    pub fn add_child_frame(
        &mut self,
        params: ChildFrameParams<'_>,
        pool: &mut SiteIsolationPool,
        timestamp: u64,
        mode: ProcessExecutionMode,
    ) -> Option<(FrameId, ProcessId)> {
        if !self.nodes.contains_key(&params.parent_id) {
            return None;
        }

        let frame_id = self.next_frame_id;
        self.next_frame_id += 1;

        let surface_id = self.next_surface_id;
        self.next_surface_id += 1;

        // Obtain renderer process: if cross-site, a new OOPIF renderer is assigned
        let (proc_id, _) = pool.get_or_create_renderer_for_site(params.child_site, timestamp, mode);

        let host = RenderFrameHost::new(
            frame_id,
            proc_id,
            params.child_site,
            params.child_url,
            params.bounds,
            surface_id,
        );

        let node = FrameTreeNode {
            frame_id,
            parent_id: Some(params.parent_id),
            current_host: host,
            child_frames: Vec::new(),
        };

        self.nodes.insert(frame_id, node);
        if let Some(parent) = self.nodes.get_mut(&params.parent_id) {
            parent.child_frames.push(frame_id);
        }

        Some((frame_id, proc_id))
    }

    /// Navigates a frame to a new URL, performing an automatic Process Swap if the site changes.
    pub fn navigate_frame(
        &mut self,
        frame_id: FrameId,
        new_site: &str,
        new_url: &str,
        pool: &mut SiteIsolationPool,
        timestamp: u64,
        mode: ProcessExecutionMode,
    ) -> Option<ProcessSwapResult> {
        let node = self.nodes.get_mut(&frame_id)?;
        let old_pid = node.current_host.process_id;
        let is_site_change = node.current_host.schemeful_site != new_site;

        if is_site_change {
            // Process Swap: acquire renderer for the new site
            let (new_pid, _) = pool.get_or_create_renderer_for_site(new_site, timestamp, mode);
            node.current_host.process_id = new_pid;
            node.current_host.schemeful_site = new_site.to_string();
            node.current_host.url = new_url.to_string();
            node.current_host.state = FrameState::Active;

            Some(ProcessSwapResult {
                frame_id,
                old_process_id: old_pid,
                new_process_id: new_pid,
                swapped: true,
            })
        } else {
            // Same-site navigation: retain existing process
            node.current_host.url = new_url.to_string();
            Some(ProcessSwapResult {
                frame_id,
                old_process_id: old_pid,
                new_process_id: old_pid,
                swapped: false,
            })
        }
    }

    /// Spatially routes an input coordinate (x, y) to the deepest hit frame and its renderer PID.
    pub fn route_input_event(&self, x: f32, y: f32) -> Option<(FrameId, ProcessId)> {
        self.hit_test_node(self.root_frame_id, x, y)
    }

    fn hit_test_node(&self, frame_id: FrameId, x: f32, y: f32) -> Option<(FrameId, ProcessId)> {
        let node = self.nodes.get(&frame_id)?;
        if !node.current_host.contains_point(x, y) {
            return None;
        }

        // Search children in reverse order (top-most z-order)
        for &child_id in node.child_frames.iter().rev() {
            if let Some(hit) = self.hit_test_node(child_id, x, y) {
                return Some(hit);
            }
        }

        Some((node.frame_id, node.current_host.process_id))
    }

    /// Dispatches a cross-origin postMessage with structured clone and targetOrigin verification.
    pub fn post_message(
        &self,
        source_id: FrameId,
        target_id: FrameId,
        target_origin: &str,
        payload: &[u8],
    ) -> Result<Vec<u8>, PostMessageError> {
        if !self.nodes.contains_key(&source_id) {
            return Err(PostMessageError::SourceFrameNotFound(source_id));
        }
        let target_node = self
            .nodes
            .get(&target_id)
            .ok_or(PostMessageError::TargetFrameNotFound(target_id))?;

        if target_node.current_host.state == FrameState::Crashed {
            return Err(PostMessageError::TargetFrameCrashed(target_id));
        }

        // Verify targetOrigin unless wildcard "*"
        if target_origin != "*" && target_node.current_host.schemeful_site != target_origin {
            return Err(PostMessageError::TargetOriginMismatch {
                expected: target_origin.to_string(),
                actual: target_node.current_host.schemeful_site.clone(),
            });
        }

        // Structured clone simulation: returns cloned bytes
        Ok(payload.to_vec())
    }

    /// Handles an unexpected process crash, isolating the failure to affected frames.
    pub fn handle_process_crash(
        &mut self,
        crashed_pid: ProcessId,
        pool: &mut SiteIsolationPool,
    ) -> CrashContainmentReport {
        pool.mark_process_terminated(crashed_pid);

        let mut tab_crashed = false;
        let mut contained_iframe_count = 0;
        let mut surviving_frame_count = 0;

        for node in self.nodes.values_mut() {
            if node.current_host.process_id == crashed_pid {
                node.current_host.state = FrameState::Crashed;
                if node.frame_id == self.root_frame_id {
                    tab_crashed = true;
                } else {
                    contained_iframe_count += 1;
                }
            } else if node.current_host.state == FrameState::Active {
                surviving_frame_count += 1;
            }
        }

        CrashContainmentReport {
            tab_crashed,
            contained_iframe_count,
            surviving_frame_count,
            crashed_process_id: crashed_pid,
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}
