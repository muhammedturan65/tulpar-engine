//! WHATWG Streams Standard implementation for Tulpar Engine.
//! Provides ReadableStream, WritableStream, and TransformStream abstractions in 100% Safe Rust.

use std::collections::VecDeque;

/// Value chunk within a stream pipeline.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamChunk {
    Bytes(Vec<u8>),
    Text(String),
}

/// State of a stream chunk read operation.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamReadResult {
    pub value: Option<StreamChunk>,
    pub done: bool,
}

/// Readable stream queuing and state management conforming to WHATWG Streams.
#[derive(Debug, Clone, Default)]
pub struct ReadableStream {
    queue: VecDeque<StreamChunk>,
    is_closed: bool,
    is_errored: Option<String>,
    is_locked: bool,
}

impl ReadableStream {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            is_closed: false,
            is_errored: None,
            is_locked: false,
        }
    }

    pub fn locked(&self) -> bool {
        self.is_locked
    }

    pub fn acquire_reader(&mut self) -> Result<(), String> {
        if self.is_locked {
            return Err(
                "TypeError: ReadableStream is already locked to another reader".to_string(),
            );
        }
        self.is_locked = true;
        Ok(())
    }

    pub fn release_reader(&mut self) {
        self.is_locked = false;
    }

    pub fn enqueue(&mut self, chunk: StreamChunk) -> Result<(), String> {
        if self.is_closed {
            return Err("TypeError: Cannot enqueue chunk into closed ReadableStream".to_string());
        }
        if let Some(ref err) = self.is_errored {
            return Err(format!("TypeError: Stream is errored: {}", err));
        }
        self.queue.push_back(chunk);
        Ok(())
    }

    pub fn close(&mut self) {
        self.is_closed = true;
    }

    pub fn error(&mut self, reason: impl Into<String>) {
        self.is_errored = Some(reason.into());
        self.queue.clear();
    }

    pub fn read(&mut self) -> Result<StreamReadResult, String> {
        if let Some(ref err) = self.is_errored {
            return Err(format!("TypeError: Stream read failed: {}", err));
        }

        if let Some(chunk) = self.queue.pop_front() {
            Ok(StreamReadResult {
                value: Some(chunk),
                done: false,
            })
        } else if self.is_closed {
            Ok(StreamReadResult {
                value: None,
                done: true,
            })
        } else {
            // No data currently in queue, but stream is still open
            Ok(StreamReadResult {
                value: None,
                done: false,
            })
        }
    }

    pub fn cancel(&mut self, _reason: &str) {
        self.queue.clear();
        self.is_closed = true;
    }

    pub fn pipe_to(&mut self, dest: &mut WritableStream) -> Result<usize, String> {
        if self.is_locked || dest.locked() {
            return Err("TypeError: Cannot pipe streams while locked".to_string());
        }

        let mut chunks_transferred = 0;
        while let Ok(res) = self.read() {
            if let Some(chunk) = res.value {
                dest.write(chunk)?;
                chunks_transferred += 1;
            }
            if res.done {
                break;
            }
        }
        dest.close()?;
        Ok(chunks_transferred)
    }
}

/// Writable stream receiving chunks and managing backpressure.
#[derive(Debug, Clone, Default)]
pub struct WritableStream {
    written_chunks: Vec<StreamChunk>,
    is_closed: bool,
    is_aborted: Option<String>,
    is_locked: bool,
}

impl WritableStream {
    pub fn new() -> Self {
        Self {
            written_chunks: Vec::new(),
            is_closed: false,
            is_aborted: None,
            is_locked: false,
        }
    }

    pub fn locked(&self) -> bool {
        self.is_locked
    }

    pub fn acquire_writer(&mut self) -> Result<(), String> {
        if self.is_locked {
            return Err("TypeError: WritableStream is already locked to a writer".to_string());
        }
        self.is_locked = true;
        Ok(())
    }

    pub fn release_writer(&mut self) {
        self.is_locked = false;
    }

    pub fn write(&mut self, chunk: StreamChunk) -> Result<(), String> {
        if self.is_closed {
            return Err("TypeError: Cannot write to a closed WritableStream".to_string());
        }
        if let Some(ref err) = self.is_aborted {
            return Err(format!("TypeError: WritableStream is aborted: {}", err));
        }
        self.written_chunks.push(chunk);
        Ok(())
    }

    pub fn close(&mut self) -> Result<(), String> {
        self.is_closed = true;
        Ok(())
    }

    pub fn abort(&mut self, reason: &str) {
        self.is_aborted = Some(reason.to_string());
        self.is_closed = true;
    }

    pub fn written_chunks(&self) -> &[StreamChunk] {
        &self.written_chunks
    }
}

/// Transform stream linking readable and writable endpoints.
#[derive(Debug, Clone, Default)]
pub struct TransformStream {
    pub readable: ReadableStream,
    pub writable: WritableStream,
}

impl TransformStream {
    pub fn new() -> Self {
        Self {
            readable: ReadableStream::new(),
            writable: WritableStream::new(),
        }
    }

    /// Transforms chunks from writable and pushes to readable.
    pub fn transform_identity(&mut self) -> Result<usize, String> {
        let mut count = 0;
        for chunk in self.writable.written_chunks.drain(..) {
            self.readable.enqueue(chunk)?;
            count += 1;
        }
        if self.writable.is_closed {
            self.readable.close();
        }
        Ok(count)
    }
}
