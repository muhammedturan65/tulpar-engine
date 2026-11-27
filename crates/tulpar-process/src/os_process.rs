//! Operating System Child Process Spawning and Cross-Process IPC (V2.1 Gate 3).
//!
//! Manages:
//! - Spawning separate OS child processes with std::process::Command.
//! - Sandboxing child process inside kernel Job Object container.
//! - Bidirectional IPC over OS pipe boundaries (stdin / stdout).
//! - Message framing, schema validation, payload bounds, and crash recovery.

use crate::channel::MAX_IPC_MESSAGE_SIZE;
use crate::os_sandbox::{JobObjectLimits, WindowsJobObject};
use crate::protocol::ProcessIpcEnvelope;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};

#[derive(Debug)]
pub struct OsChildProcess {
    child: Child,
    pid: u32,
    sandbox: Option<WindowsJobObject>,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl OsChildProcess {
    /// Spawns an external OS process and attaches sandbox enforcement.
    pub fn spawn(
        mut command: Command,
        sandbox_limits: Option<JobObjectLimits>,
    ) -> Result<Self, std::io::Error> {
        command.stdin(Stdio::piped());
        command.stdout(Stdio::piped());
        command.stderr(Stdio::piped());

        let mut child = command.spawn()?;
        let pid = child.id();

        #[cfg(target_os = "windows")]
        let sandbox = if let Some(limits) = sandbox_limits {
            use std::os::windows::io::AsRawHandle;
            let job = WindowsJobObject::new(limits)?;
            let raw_proc_handle = child.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
            job.assign_process(raw_proc_handle)?;
            Some(job)
        } else {
            None
        };

        #[cfg(not(target_os = "windows"))]
        let sandbox = sandbox_limits.map(|limits| WindowsJobObject::new(limits).unwrap());

        let stdin = BufWriter::new(
            child
                .stdin
                .take()
                .ok_or_else(|| std::io::Error::other("Failed to capture stdin"))?,
        );
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| std::io::Error::other("Failed to capture stdout"))?,
        );

        Ok(Self {
            child,
            pid,
            sandbox,
            stdin,
            stdout,
        })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn sandbox(&self) -> Option<&WindowsJobObject> {
        self.sandbox.as_ref()
    }

    /// Sends a validated IPC envelope across the OS process boundary into the child's stdin.
    pub fn send_envelope(&mut self, envelope: &ProcessIpcEnvelope) -> Result<(), std::io::Error> {
        let serialized = serde_json::to_string(envelope)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

        if serialized.len() > MAX_IPC_MESSAGE_SIZE {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "IPC message size {} exceeds maximum boundary of {}",
                    serialized.len(),
                    MAX_IPC_MESSAGE_SIZE
                ),
            ));
        }

        self.stdin.write_all(serialized.as_bytes())?;
        self.stdin.write_all(b"\n")?;
        self.stdin.flush()?;
        Ok(())
    }

    /// Receives a validated IPC envelope from the child's stdout across the OS process boundary.
    pub fn receive_envelope(&mut self) -> Result<ProcessIpcEnvelope, std::io::Error> {
        let mut line = String::new();
        let bytes_read = self.stdout.read_line(&mut line)?;

        if bytes_read == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "Child process closed stdout pipe (process terminated or crashed)",
            ));
        }

        if line.len() > MAX_IPC_MESSAGE_SIZE {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Received IPC message exceeds MAX_IPC_MESSAGE_SIZE",
            ));
        }

        let envelope: ProcessIpcEnvelope = serde_json::from_str(line.trim_end())
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

        Ok(envelope)
    }

    /// Checks if the OS child process has terminated or crashed.
    pub fn try_wait(&mut self) -> Result<Option<ExitStatus>, std::io::Error> {
        self.child.try_wait()
    }

    /// Terminates the child process.
    pub fn kill(&mut self) -> Result<(), std::io::Error> {
        self.child.kill()
    }

    /// Waits for child process to exit and returns its exit status.
    pub fn wait(&mut self) -> Result<ExitStatus, std::io::Error> {
        self.child.wait()
    }
}
