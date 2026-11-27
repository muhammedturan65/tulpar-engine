//! Tulpar Engine JavaScript runtime adapter, HTML event loop, and WebIDL DOM bindings.
//! Implements Milestone M005 and M019, strictly adhering to ADR-0002 and ADR-0013.

#![allow(clippy::type_complexity)]
#![allow(clippy::get_first)]

pub mod boa_adapter;
pub mod dom_bindings;
pub mod event_loop;
pub mod runtime;
pub mod timers;
pub mod wasm;
pub mod web_apis;

pub use boa_adapter::BoaRuntimeAdapter;
pub use dom_bindings::{DomBridge, DomEvent, WebIdl};
pub use event_loop::{EventLoop, EventLoopState, Microtask, Task, TaskSource};
pub use runtime::{JsError, JsRuntime, JsValue};
pub use timers::TimerManager;
pub use wasm::{WasmApi, WasmError, WasmInstance, WasmMemory, WasmModule, WasmValue};
pub use web_apis::*;
