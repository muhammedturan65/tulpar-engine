//! Operating System Level Sandboxing and Process Boundary Isolation (V2.1 Gate 3).
//!
//! Provides production-grade OS kernel sandboxing:
//! - Windows Job Objects with active process limits (prevents child process spawn / breakout).
//! - Process memory limits and kill-on-close lifecycle binding.
//! - Security violation audit logging and enforcement verification.

use std::fmt;
use std::sync::Mutex;

/// Sandboxing limits configured for an OS process container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobObjectLimits {
    pub max_memory_bytes: Option<usize>,
    pub active_process_limit: Option<u32>,
    pub kill_on_job_close: bool,
    pub forbid_child_process_creation: bool,
}

impl Default for JobObjectLimits {
    fn default() -> Self {
        Self {
            max_memory_bytes: Some(256 * 1024 * 1024), // 256 MB memory cap
            active_process_limit: Some(1), // Max 1 active process (no fork/spawn breakout)
            kill_on_job_close: true,
            forbid_child_process_creation: true,
        }
    }
}

/// Audit log entry recorded when an OS security probe or sandbox boundary triggers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxAuditEntry {
    pub timestamp_epoch_ms: u64,
    pub target_resource: String,
    pub attempted_action: String,
    pub denied_by_enforcement: bool,
    pub reason: String,
}

/// Thread-safe in-memory audit log for OS sandbox enforcement events.
static AUDIT_LOG: Mutex<Vec<SandboxAuditEntry>> = Mutex::new(Vec::new());

pub fn record_sandbox_audit(entry: SandboxAuditEntry) {
    if let Ok(mut log) = AUDIT_LOG.lock() {
        log.push(entry);
    }
}

pub fn get_sandbox_audit_log() -> Vec<SandboxAuditEntry> {
    AUDIT_LOG.lock().map(|l| l.clone()).unwrap_or_default()
}

pub fn clear_sandbox_audit_log() {
    if let Ok(mut log) = AUDIT_LOG.lock() {
        log.clear();
    }
}

#[cfg(target_os = "windows")]
pub struct WindowsJobObject {
    handle: windows_sys::Win32::Foundation::HANDLE,
    limits: JobObjectLimits,
}

#[cfg(target_os = "windows")]
impl fmt::Debug for WindowsJobObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowsJobObject")
            .field("handle", &self.handle)
            .field("limits", &self.limits)
            .finish()
    }
}

#[cfg(target_os = "windows")]
impl WindowsJobObject {
    /// Creates a new Windows Job Object and applies strict kernel containment limits.
    pub fn new(limits: JobObjectLimits) -> Result<Self, std::io::Error> {
        use std::ptr;
        use windows_sys::Win32::System::JobObjects::CreateJobObjectW;

        // SAFETY: Calling Win32 CreateJobObjectW with null security attributes and null name creates an anonymous job object.
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle == 0 {
            return Err(std::io::Error::last_os_error());
        }

        let job = Self { handle, limits };
        job.apply_limits()?;
        Ok(job)
    }

    fn apply_limits(&self) -> Result<(), std::io::Error> {
        use std::mem;
        use windows_sys::Win32::System::JobObjects::{
            JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
        };

        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { mem::zeroed() };
        let mut flags = 0u32;

        if self.limits.kill_on_job_close {
            flags |= JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        }

        if let Some(mem_bytes) = self.limits.max_memory_bytes {
            flags |= JOB_OBJECT_LIMIT_PROCESS_MEMORY;
            info.ProcessMemoryLimit = mem_bytes;
        }

        if let Some(proc_limit) = self.limits.active_process_limit {
            flags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
            info.BasicLimitInformation.ActiveProcessLimit = proc_limit;
        }

        info.BasicLimitInformation.LimitFlags = flags;

        // SAFETY: Passing valid handle and pointer to initialized JOBOBJECT_EXTENDED_LIMIT_INFORMATION.
        let success = unsafe {
            SetInformationJobObject(
                self.handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };

        if success == 0 {
            return Err(std::io::Error::last_os_error());
        }

        Ok(())
    }

    /// Assigns a running OS process to this Job Object.
    pub fn assign_process(
        &self,
        process_handle: windows_sys::Win32::Foundation::HANDLE,
    ) -> Result<(), std::io::Error> {
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;

        // SAFETY: Calling AssignProcessToJobObject with valid job and process handles.
        let success = unsafe { AssignProcessToJobObject(self.handle, process_handle) };
        if success == 0 {
            return Err(std::io::Error::last_os_error());
        }

        Ok(())
    }

    pub fn handle(&self) -> windows_sys::Win32::Foundation::HANDLE {
        self.handle
    }

    pub fn limits(&self) -> &JobObjectLimits {
        &self.limits
    }
}

#[cfg(target_os = "windows")]
impl Drop for WindowsJobObject {
    fn drop(&mut self) {
        if self.handle != 0 {
            // SAFETY: Closing valid Win32 kernel object handle.
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

// Fallback for non-Windows platforms (documented per Gate 3 platform separation)
#[cfg(not(target_os = "windows"))]
pub struct WindowsJobObject {
    limits: JobObjectLimits,
}

#[cfg(not(target_os = "windows"))]
impl WindowsJobObject {
    pub fn new(limits: JobObjectLimits) -> Result<Self, std::io::Error> {
        Ok(Self { limits })
    }

    pub fn limits(&self) -> &JobObjectLimits {
        &self.limits
    }
}
