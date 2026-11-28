//! Continuous fuzzing engine, corpus management, crash deduplication, and parser targets.
//! Conforms to M021 specification and ADR-0015.

pub mod corpus;
pub mod harness;

pub use corpus::{CorpusEntry, CorpusManager, CrashDeduplicator, CrashReport};
pub use harness::{FuzzEngine, FuzzTargetKind, FuzzTargetMetrics};
