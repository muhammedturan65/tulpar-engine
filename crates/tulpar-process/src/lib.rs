//! Tulpar Engine Multiprocess Architecture, IPC, Site Isolation, and Task Scheduling (M010).

pub mod channel;
pub mod coordinator;
pub mod crash;
pub mod process;
pub mod protocol;
pub mod scheduler;
pub mod shmem;
pub mod site_isolation;

pub use channel::{IpcChannel, IpcChannelError, DEFAULT_CHANNEL_CAPACITY, MAX_IPC_MESSAGE_SIZE};
pub use coordinator::{BrowserCoordinator, BROWSER_COORDINATOR_PID};
pub use crash::{CrashSupervisor, SanitizedCrashReport, TabHealthState};
pub use process::{ProcessExecutionMode, ProcessId, ProcessKind, ProcessMetadata, ProcessState};
pub use protocol::{
    parse_and_validate_envelope, ProcessIpcEnvelope, ProcessIpcPayload, ProtocolError,
    CURRENT_PROTOCOL_VERSION,
};
pub use scheduler::{ScheduledTask, TaskPriority, TaskScheduler};
pub use shmem::{SharedMemoryBuffer, ShmemError, MAX_SHMEM_BUFFER_BYTES};
pub use site_isolation::{
    ChildFrameParams, CrashContainmentReport, FrameId, FrameState, FrameTree, FrameTreeNode,
    PostMessageError, ProcessSwapResult, RenderFrameHost, SiteIsolationPool, SurfaceId,
    DEFAULT_MAX_RENDERERS,
};
