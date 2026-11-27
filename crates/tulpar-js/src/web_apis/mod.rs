//! Modern Web APIs for Tulpar Engine conforming to WHATWG and W3C standards.
//! Implements Milestone M019 in 100% Safe Rust per ADR-0013.

pub mod crypto;
pub mod observers;
pub mod service_worker;
pub mod streams;
pub mod url_history;
pub mod web_components;
pub mod websocket;
pub mod workers;

pub use crypto::{CryptoKey, SubtleCrypto, WebCrypto};
pub use observers::{
    DomRectReadOnly, IntersectionObserver, IntersectionObserverEntry, MutationObserver,
    MutationObserverInit, MutationRecord, ResizeObserver, ResizeObserverEntry,
};
pub use service_worker::{
    ServiceWorker, ServiceWorkerContainer, ServiceWorkerRegistration, ServiceWorkerState,
};
pub use streams::{ReadableStream, StreamChunk, StreamReadResult, TransformStream, WritableStream};
pub use url_history::{DomHistory, DomUrl, HistoryEntry, UrlSearchParams};
pub use web_components::{
    distribute_nodes_to_slots, CustomElementDefinition, CustomElementRegistry, ShadowRoot,
    ShadowRootMode,
};
pub use websocket::{WebSocketClient, WebSocketFrame, WebSocketOpcode, WebSocketReadyState};
pub use workers::{
    AbortController, AbortSignal, BroadcastHub, MessageChannel, MessagePort, PerformanceTimeline,
    ThreadWorker, WebWorker,
};
