//! Shared Memory and Zero-Copy Buffer Transfer Abstraction.
//!
//! Provides safe buffer ownership transfer between processes (Renderer/GPU and Browser)
//! with allocation caps, lifetime tracking, and prevention of use-after-free/double-free.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

pub const MAX_SHMEM_BUFFER_BYTES: usize = 32 * 1024 * 1024; // 32 MB max per buffer

static BUFFER_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShmemError {
    SizeExceedsMaximum { requested: usize, max: usize },
    BufferAlreadyConsumed,
    AccessViolation,
}

impl fmt::Display for ShmemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SizeExceedsMaximum { requested, max } => {
                write!(
                    f,
                    "Requested shared buffer size {} exceeds maximum allowed {}",
                    requested, max
                )
            }
            Self::BufferAlreadyConsumed => write!(
                f,
                "Shared memory buffer has already been consumed / transferred"
            ),
            Self::AccessViolation => write!(f, "Shared memory buffer access violation"),
        }
    }
}

impl std::error::Error for ShmemError {}

/// A shared memory buffer handle with strict single-ownership semantics.
#[derive(Debug)]
pub struct SharedMemoryBuffer {
    pub buffer_id: u64,
    pub width: u32,
    pub height: u32,
    data: Option<Vec<u8>>,
    pub is_read_only: bool,
}

impl SharedMemoryBuffer {
    pub fn allocate(width: u32, height: u32) -> Result<Self, ShmemError> {
        let size = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);

        if size > MAX_SHMEM_BUFFER_BYTES {
            return Err(ShmemError::SizeExceedsMaximum {
                requested: size,
                max: MAX_SHMEM_BUFFER_BYTES,
            });
        }

        let buffer_id = BUFFER_ID_COUNTER.fetch_add(1, Ordering::SeqCst);
        Ok(Self {
            buffer_id,
            width,
            height,
            data: Some(vec![0; size]),
            is_read_only: false,
        })
    }

    pub fn len(&self) -> usize {
        self.data.as_ref().map(|d| d.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Borrows buffer bytes for reading.
    pub fn as_slice(&self) -> Result<&[u8], ShmemError> {
        self.data
            .as_deref()
            .ok_or(ShmemError::BufferAlreadyConsumed)
    }

    /// Borrows buffer bytes for writing (only if not read-only).
    pub fn as_mut_slice(&mut self) -> Result<&mut [u8], ShmemError> {
        if self.is_read_only {
            return Err(ShmemError::AccessViolation);
        }
        self.data
            .as_deref_mut()
            .ok_or(ShmemError::BufferAlreadyConsumed)
    }

    /// Transfers exclusive ownership of the underlying pixel buffer to the consumer.
    /// After this call, the handle becomes consumed (empty) preventing double-free or data races.
    pub fn take_data(&mut self) -> Result<Vec<u8>, ShmemError> {
        self.data.take().ok_or(ShmemError::BufferAlreadyConsumed)
    }
}
