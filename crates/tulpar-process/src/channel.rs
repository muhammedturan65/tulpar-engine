//! Bounded IPC Channels with Backpressure and Queue Capacity Limits.
//!
//! Prevents memory exhaustion and IPC deadlocks by bounding in-flight message queues.
//! Rejects sending when queue capacity is reached (Backpressure enforcement).

use crate::protocol::{parse_and_validate_envelope, ProcessIpcEnvelope, ProtocolError};
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

pub const DEFAULT_CHANNEL_CAPACITY: usize = 1000;
pub const MAX_IPC_MESSAGE_SIZE: usize = 16 * 1024 * 1024; // 16 MB

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcChannelError {
    BackpressureLimitReached { pending: usize, capacity: usize },
    ChannelClosed,
    ProtocolViolation(ProtocolError),
}

impl fmt::Display for IpcChannelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BackpressureLimitReached { pending, capacity } => {
                write!(
                    f,
                    "IPC backpressure limit reached: {} messages pending >= capacity {}",
                    pending, capacity
                )
            }
            Self::ChannelClosed => write!(f, "IPC channel is closed"),
            Self::ProtocolViolation(e) => write!(f, "IPC protocol violation: {}", e),
        }
    }
}

impl std::error::Error for IpcChannelError {}

impl From<ProtocolError> for IpcChannelError {
    fn from(err: ProtocolError) -> Self {
        Self::ProtocolViolation(err)
    }
}

/// A bi-directional or point-to-point bounded IPC channel between processes.
#[derive(Debug, Clone)]
pub struct IpcChannel {
    queue: Arc<Mutex<VecDeque<ProcessIpcEnvelope>>>,
    pub capacity: usize,
    pub max_message_size: usize,
    is_closed: Arc<Mutex<bool>>,
}

impl Default for IpcChannel {
    fn default() -> Self {
        Self::new(DEFAULT_CHANNEL_CAPACITY, MAX_IPC_MESSAGE_SIZE)
    }
}

impl IpcChannel {
    pub fn new(capacity: usize, max_message_size: usize) -> Self {
        Self {
            queue: Arc::new(Mutex::new(VecDeque::new())),
            capacity,
            max_message_size,
            is_closed: Arc::new(Mutex::new(false)),
        }
    }

    /// Enqueues an envelope. If queue is full, fails with BackpressureLimitReached.
    pub fn send(&self, envelope: ProcessIpcEnvelope) -> Result<(), IpcChannelError> {
        let closed = self.is_closed.lock().unwrap();
        if *closed {
            return Err(IpcChannelError::ChannelClosed);
        }

        let mut q = self.queue.lock().unwrap();
        if q.len() >= self.capacity {
            return Err(IpcChannelError::BackpressureLimitReached {
                pending: q.len(),
                capacity: self.capacity,
            });
        }

        q.push_back(envelope);
        Ok(())
    }

    /// Sends raw bytes through the channel after validation.
    pub fn send_raw(&self, raw_bytes: &[u8]) -> Result<(), IpcChannelError> {
        let envelope = parse_and_validate_envelope(raw_bytes, self.max_message_size)?;
        self.send(envelope)
    }

    /// Receives the next available message from the channel queue.
    pub fn receive(&self) -> Option<ProcessIpcEnvelope> {
        let mut q = self.queue.lock().unwrap();
        q.pop_front()
    }

    /// Drains all pending messages currently in the channel.
    pub fn drain(&self) -> Vec<ProcessIpcEnvelope> {
        let mut q = self.queue.lock().unwrap();
        q.drain(..).collect()
    }

    /// Returns the number of pending messages waiting in the queue.
    pub fn pending_count(&self) -> usize {
        let q = self.queue.lock().unwrap();
        q.len()
    }

    /// Closes the channel to reject further messages.
    pub fn close(&self) {
        let mut closed = self.is_closed.lock().unwrap();
        *closed = true;
    }

    pub fn is_closed(&self) -> bool {
        let closed = self.is_closed.lock().unwrap();
        *closed
    }
}
