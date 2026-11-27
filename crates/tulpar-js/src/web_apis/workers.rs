//! Web Workers, MessageChannel, BroadcastChannel, AbortController, and Performance APIs.
//! Conforms to HTML Living Standard and W3C High Resolution Time in 100% Safe Rust.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

/// High-resolution performance timeline manager.
#[derive(Debug, Clone)]
pub struct PerformanceTimeline {
    start_time: Instant,
    marks: Vec<(String, f64)>,
    measures: Vec<(String, f64, f64)>, // (name, start_ms, duration_ms)
}

impl Default for PerformanceTimeline {
    fn default() -> Self {
        Self::new()
    }
}

impl PerformanceTimeline {
    pub fn new() -> Self {
        Self {
            start_time: Instant::now(),
            marks: Vec::new(),
            measures: Vec::new(),
        }
    }

    pub fn now(&self) -> f64 {
        self.start_time.elapsed().as_secs_f64() * 1000.0
    }

    pub fn mark(&mut self, name: impl Into<String>) -> f64 {
        let t = self.now();
        self.marks.push((name.into(), t));
        t
    }

    pub fn measure(
        &mut self,
        name: impl Into<String>,
        start_mark: Option<&str>,
        end_mark: Option<&str>,
    ) -> Result<f64, String> {
        let start_time = if let Some(sm) = start_mark {
            self.marks
                .iter()
                .rfind(|(n, _)| n == sm)
                .map(|(_, t)| *t)
                .ok_or_else(|| format!("SyntaxError: Mark '{}' not found", sm))?
        } else {
            0.0
        };

        let end_time = if let Some(em) = end_mark {
            self.marks
                .iter()
                .rfind(|(n, _)| n == em)
                .map(|(_, t)| *t)
                .ok_or_else(|| format!("SyntaxError: Mark '{}' not found", em))?
        } else {
            self.now()
        };

        let duration = (end_time - start_time).max(0.0);
        self.measures.push((name.into(), start_time, duration));
        Ok(duration)
    }

    pub fn get_marks(&self) -> &[(String, f64)] {
        &self.marks
    }

    pub fn get_measures(&self) -> &[(String, f64, f64)] {
        &self.measures
    }

    pub fn clear_marks(&mut self) {
        self.marks.clear();
    }

    pub fn clear_measures(&mut self) {
        self.measures.clear();
    }
}

/// AbortSignal providing cancellation notification.
#[derive(Debug, Clone, Default)]
pub struct AbortSignal {
    pub aborted: bool,
    pub reason: Option<String>,
}

impl AbortSignal {
    pub fn new() -> Self {
        Self {
            aborted: false,
            reason: None,
        }
    }

    pub fn abort(&mut self, reason: Option<&str>) {
        if !self.aborted {
            self.aborted = true;
            self.reason = Some(
                reason
                    .unwrap_or("AbortError: The operation was aborted")
                    .to_string(),
            );
        }
    }

    pub fn throw_if_aborted(&self) -> Result<(), String> {
        if self.aborted {
            Err(self
                .reason
                .clone()
                .unwrap_or_else(|| "AbortError: The operation was aborted".to_string()))
        } else {
            Ok(())
        }
    }
}

/// AbortController controlling an AbortSignal.
#[derive(Debug, Clone, Default)]
pub struct AbortController {
    pub signal: AbortSignal,
}

impl AbortController {
    pub fn new() -> Self {
        Self {
            signal: AbortSignal::new(),
        }
    }

    pub fn abort(&mut self, reason: Option<&str>) {
        self.signal.abort(reason);
    }
}

/// MessagePort endpoint in a MessageChannel.
#[derive(Debug, Clone, Default)]
pub struct MessagePort {
    queue: Vec<String>,
    is_closed: bool,
}

impl MessagePort {
    pub fn new() -> Self {
        Self {
            queue: Vec::new(),
            is_closed: false,
        }
    }

    pub fn post_message(&mut self, message: impl Into<String>) -> Result<(), String> {
        if self.is_closed {
            return Err("InvalidStateError: MessagePort is closed".to_string());
        }
        self.queue.push(message.into());
        Ok(())
    }

    pub fn take_messages(&mut self) -> Vec<String> {
        std::mem::take(&mut self.queue)
    }

    pub fn close(&mut self) {
        self.is_closed = true;
        self.queue.clear();
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed
    }
}

/// Paired MessageChannel providing two-way communication.
#[derive(Debug, Clone, Default)]
pub struct MessageChannel {
    pub port1: MessagePort,
    pub port2: MessagePort,
}

impl MessageChannel {
    pub fn new() -> Self {
        Self {
            port1: MessagePort::new(),
            port2: MessagePort::new(),
        }
    }

    /// Delivers messages posted on port1 to port2 queue.
    pub fn transfer_port1_to_port2(&mut self) {
        let msgs = self.port1.take_messages();
        for m in msgs {
            let _ = self.port2.post_message(m);
        }
    }

    /// Delivers messages posted on port2 to port1 queue.
    pub fn transfer_port2_to_port1(&mut self) {
        let msgs = self.port2.take_messages();
        for m in msgs {
            let _ = self.port1.post_message(m);
        }
    }
}

/// BroadcastChannel hub managing named pub/sub channels within origin.
#[derive(Debug, Clone, Default)]
pub struct BroadcastHub {
    channels: HashMap<String, Vec<Vec<String>>>, // channel_name -> list of listener queues
}

impl BroadcastHub {
    pub fn new() -> Self {
        Self {
            channels: HashMap::new(),
        }
    }

    pub fn post_message(&mut self, channel_name: &str, sender_id: usize, message: &str) {
        if let Some(listeners) = self.channels.get_mut(channel_name) {
            for (idx, q) in listeners.iter_mut().enumerate() {
                if idx != sender_id {
                    q.push(message.to_string());
                }
            }
        }
    }

    pub fn register_listener(&mut self, channel_name: &str) -> usize {
        let queues = self.channels.entry(channel_name.to_string()).or_default();
        let id = queues.len();
        queues.push(Vec::new());
        id
    }

    pub fn poll_messages(&mut self, channel_name: &str, listener_id: usize) -> Vec<String> {
        if let Some(listeners) = self.channels.get_mut(channel_name) {
            if let Some(q) = listeners.get_mut(listener_id) {
                return std::mem::take(q);
            }
        }
        Vec::new()
    }
}

/// Dedicated Web Worker host representation.
#[derive(Debug, Clone)]
pub struct WebWorker {
    pub id: u64,
    pub script_url: String,
    pub incoming_messages: Vec<String>,
    pub outgoing_messages: Vec<String>,
    pub is_terminated: bool,
}

static WORKER_ID_GEN: AtomicU64 = AtomicU64::new(1);

impl WebWorker {
    pub fn new(script_url: impl Into<String>) -> Self {
        Self {
            id: WORKER_ID_GEN.fetch_add(1, Ordering::SeqCst),
            script_url: script_url.into(),
            incoming_messages: Vec::new(),
            outgoing_messages: Vec::new(),
            is_terminated: false,
        }
    }

    pub fn post_message(&mut self, msg: impl Into<String>) -> Result<(), String> {
        if self.is_terminated {
            return Err("InvalidStateError: Worker is terminated".to_string());
        }
        self.incoming_messages.push(msg.into());
        Ok(())
    }

    pub fn terminate(&mut self) {
        self.is_terminated = true;
        self.incoming_messages.clear();
    }
}

/// OS-thread isolated Web Worker executing in a dedicated background thread (ADR-0027).
pub struct ThreadWorker {
    pub id: u64,
    pub script_url: String,
    tx_to_worker: Sender<String>,
    rx_from_worker: Receiver<String>,
    terminated: Arc<AtomicBool>,
}

impl ThreadWorker {
    /// Spawns a dedicated OS worker thread with bidirectional channel communication.
    pub fn spawn<F>(script_url: impl Into<String>, worker_fn: F) -> Self
    where
        F: FnOnce(Receiver<String>, Sender<String>, Arc<AtomicBool>) + Send + 'static,
    {
        let id = WORKER_ID_GEN.fetch_add(1, Ordering::SeqCst);
        let (tx_to_worker, rx_worker) = channel();
        let (tx_host, rx_from_worker) = channel();
        let terminated = Arc::new(AtomicBool::new(false));
        let term_clone = Arc::clone(&terminated);

        std::thread::Builder::new()
            .name(format!("web-worker-{}", id))
            .spawn(move || {
                worker_fn(rx_worker, tx_host, term_clone);
            })
            .expect("Failed to spawn web worker thread");

        Self {
            id,
            script_url: script_url.into(),
            tx_to_worker,
            rx_from_worker,
            terminated,
        }
    }

    /// Sends a message into the worker thread.
    pub fn post_message(&self, msg: impl Into<String>) -> Result<(), String> {
        if self.terminated.load(Ordering::SeqCst) {
            return Err("InvalidStateError: Worker is terminated".into());
        }
        self.tx_to_worker
            .send(msg.into())
            .map_err(|_| "InvalidStateError: Worker thread disconnected".into())
    }

    /// Receives messages sent from worker back to main thread (`postMessage`).
    pub fn try_recv(&self) -> Option<String> {
        self.rx_from_worker.try_recv().ok()
    }

    /// Signals termination of the worker thread.
    pub fn terminate(&self) {
        self.terminated.store(true, Ordering::SeqCst);
    }

    pub fn is_terminated(&self) -> bool {
        self.terminated.load(Ordering::SeqCst)
    }
}
