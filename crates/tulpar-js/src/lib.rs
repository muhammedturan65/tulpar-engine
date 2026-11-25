//! Tulpar Engine JavaScript runtime adapter, HTML event loop, and WebIDL DOM bindings.
//! Implements Milestone M005 and adheres strictly to ADR-0002.

pub mod runtime;
pub mod boa_adapter;
pub mod event_loop;
pub mod timers;
pub mod dom_bindings;

pub use runtime::{JsError, JsRuntime, JsValue};
pub use boa_adapter::BoaRuntimeAdapter;
pub use event_loop::{EventLoop, EventLoopState, TaskSource, Task, Microtask};
pub use timers::TimerManager;
pub use dom_bindings::{DomBridge, DomEvent, WebIdl};
