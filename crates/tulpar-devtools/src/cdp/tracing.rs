//! Performance Tracing and Flamegraph Export for DevTools Tracing domain.
//! Conforms to Chrome Trace Event Format specification.

use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChromeTraceEvent {
    pub name: String,
    pub cat: String,
    pub ph: String, // "B" (Begin), "E" (End), "X" (Complete), "I" (Instant)
    pub ts: u64,    // Microseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dur: Option<u64>,
    pub pid: u32,
    pub tid: u32,
    #[serde(skip_serializing_if = "serde_json::Value::is_null")]
    pub args: serde_json::Value,
}

pub struct PerformanceTracer {
    is_tracing: bool,
    start_instant: Option<Instant>,
    events: Vec<ChromeTraceEvent>,
    enabled_categories: Vec<String>,
}

impl Default for PerformanceTracer {
    fn default() -> Self {
        Self::new()
    }
}

impl PerformanceTracer {
    pub fn new() -> Self {
        Self {
            is_tracing: false,
            start_instant: None,
            events: Vec::new(),
            enabled_categories: Vec::new(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.is_tracing
    }

    /// Starts a tracing session with specified category filters.
    pub fn start(&mut self, categories: &[&str]) {
        self.is_tracing = true;
        self.start_instant = Some(Instant::now());
        self.events.clear();
        self.enabled_categories = categories.iter().map(|s| s.to_string()).collect();

        // Initial metadata event
        self.record_instant(
            "TracingStartedInBrowser",
            "disabled-by-default-devtools.timeline",
            serde_json::json!({ "version": "1.3" }),
        );
    }

    /// Records a complete event (Phase 'X') with duration in microseconds.
    pub fn record_complete(
        &mut self,
        name: &str,
        category: &str,
        start_us: u64,
        duration_us: u64,
        args: serde_json::Value,
    ) {
        if !self.is_tracing {
            return;
        }

        self.events.push(ChromeTraceEvent {
            name: name.to_string(),
            cat: category.to_string(),
            ph: "X".to_string(),
            ts: start_us,
            dur: Some(duration_us),
            pid: 1,
            tid: 1,
            args,
        });
    }

    /// Records an instant marker event (Phase 'I').
    pub fn record_instant(&mut self, name: &str, category: &str, args: serde_json::Value) {
        if !self.is_tracing {
            return;
        }

        let ts = self
            .start_instant
            .map(|t| t.elapsed().as_micros() as u64)
            .unwrap_or(0);

        self.events.push(ChromeTraceEvent {
            name: name.to_string(),
            cat: category.to_string(),
            ph: "I".to_string(),
            ts,
            dur: None,
            pid: 1,
            tid: 1,
            args,
        });
    }

    /// Ends tracing session and returns all collected trace events.
    pub fn end(&mut self) -> Vec<ChromeTraceEvent> {
        self.is_tracing = false;
        self.start_instant = None;
        std::mem::take(&mut self.events)
    }

    /// Generates flamegraph export JSON compatible with DevTools and Speedscope.
    pub fn export_flamegraph_json(events: &[ChromeTraceEvent]) -> serde_json::Value {
        let mut frames = Vec::new();
        for ev in events {
            if ev.ph == "X" {
                frames.push(serde_json::json!({
                    "name": ev.name,
                    "category": ev.cat,
                    "start": ev.ts,
                    "duration": ev.dur.unwrap_or(0)
                }));
            }
        }

        serde_json::json!({
            "schema": "speedscope.json",
            "traceEvents": events,
            "flamegraph": {
                "profileName": "Tulpar Engine Performance Profile",
                "units": "microseconds",
                "frames": frames
            }
        })
    }
}
