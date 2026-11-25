//! Capability status tracking and diagnostic declarations.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityStatus {
    ImplementedAndTested,
    ImplementedPartiallyTested,
    Experimental,
    BehindFeatureFlag,
    Unsupported,
    Unimplemented,
    Blocked,
}

impl fmt::Display for CapabilityStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ImplementedAndTested => write!(f, "Implemented and tested"),
            Self::ImplementedPartiallyTested => write!(f, "Implemented, partially tested"),
            Self::Experimental => write!(f, "Experimental"),
            Self::BehindFeatureFlag => write!(f, "Behind feature flag"),
            Self::Unsupported => write!(f, "Unsupported"),
            Self::Unimplemented => write!(f, "Unimplemented"),
            Self::Blocked => write!(f, "Blocked"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsystemCapability {
    pub subsystem: &'static str,
    pub feature: &'static str,
    pub status: CapabilityStatus,
    pub notes: &'static str,
}

impl SubsystemCapability {
    pub const fn new(
        subsystem: &'static str,
        feature: &'static str,
        status: CapabilityStatus,
        notes: &'static str,
    ) -> Self {
        Self {
            subsystem,
            feature,
            status,
            notes,
        }
    }
}

pub fn get_engine_capabilities() -> Vec<SubsystemCapability> {
    vec![
        SubsystemCapability::new(
            "Architecture",
            "M000 Base Architecture & ADRs",
            CapabilityStatus::ImplementedAndTested,
            "Documented in architecture/ and decisions/",
        ),
        SubsystemCapability::new(
            "Security",
            "Public Suffix List & Site Isolation (R-005)",
            CapabilityStatus::ImplementedAndTested,
            "ICANN and Private suffix matching with fail-closed fallback",
        ),
        SubsystemCapability::new(
            "HTML",
            "Tokenizer & State Machine",
            CapabilityStatus::ImplementedAndTested,
            "WHATWG state machine, entities, doctype, rawtext, comments",
        ),
        SubsystemCapability::new(
            "HTML",
            "Tree Construction",
            CapabilityStatus::ImplementedAndTested,
            "Insertion modes, open elements, foster parenting, auto-closing",
        ),
        SubsystemCapability::new(
            "DOM",
            "Core DOM Nodes & Mutations",
            CapabilityStatus::ImplementedAndTested,
            "Arena tree, cycle prevention, element attributes, namespaces",
        ),
        SubsystemCapability::new(
            "CSS",
            "Syntax Parser & Cascade",
            CapabilityStatus::ImplementedAndTested,
            "CSS Syntax Level 3, Selectors Level 4, Cascade Level 4, variables",
        ),
        SubsystemCapability::new(
            "Layout",
            "Box Model & Formatting Contexts",
            CapabilityStatus::ImplementedAndTested,
            "Block/Inline formatting contexts, Box model, margin collapse, sizing, fragment tree",
        ),
        SubsystemCapability::new(
            "Paint",
            "Display List & 2D Compositing",
            CapabilityStatus::ImplementedAndTested,
            "Retained display list, CSS 2.1 Appendix E stacking contexts, 2D software rasterizer & PPM export",
        ),
        SubsystemCapability::new(
            "JS",
            "Boa Runtime Adapter & WebIDL",
            CapabilityStatus::ImplementedAndTested,
            "Boa adapter (ADR-0002), HTML Living Standard event loop, microtask queues, WebIDL DOM bindings",
        ),
        SubsystemCapability::new(
            "Network",
            "Rustls & HTTP/1.1 Fetch Pipeline",
            CapabilityStatus::ImplementedAndTested,
            "WHATWG URL, HTTP/1.1 client, Rustls TLS 1.3 cert verification, CookieJar, CORS, Fetch API (H2/Quinn planned)",
        ),
        SubsystemCapability::new(
            "Storage",
            "SQLite Origin-Partitioned Storage",
            CapabilityStatus::ImplementedAndTested,
            "Origin/site partitioned SQLite schema, QuotaManager (5MB), WebStorage & HTTP cache (ADR-0006)",
        ),
        SubsystemCapability::new(
            "Security",
            "OS Sandbox & Honest Capability Reporting",
            CapabilityStatus::ImplementedAndTested,
            "Windows Job Objects/Tokens, Linux seccomp/namespaces, macOS Seatbelt architecture, honest unconfined reporting",
        ),
        SubsystemCapability::new(
            "Security",
            "Capability IPC & Site Isolation Boundary",
            CapabilityStatus::ImplementedAndTested,
            "Mediator-enforced denial of raw files/sockets for renderers, origin spoofing rejection, payload fuzzing",
        ),
        SubsystemCapability::new(
            "Security",
            "W3C Permissions & Lifecycle Store",
            CapabilityStatus::ImplementedAndTested,
            "Origin-partitioned prompt/grant/deny/remember lifecycle, session scoping, JSON persistence",
        ),
        SubsystemCapability::new(
            "Security",
            "CSP Level 3, Mixed Content & Sensitive Redaction",
            CapabilityStatus::ImplementedAndTested,
            "Directive fallback, connect/script-src enforcement, active mixed content blocking, crash log sanitization",
        ),
        SubsystemCapability::new(
            "Graphics",
            "Image Decode & Decompression Bomb Defense",
            CapabilityStatus::ImplementedAndTested,
            "PNG/JPEG/WebP/GIF sniffing, BMP & PPM decoders, 16K dimension limits, 64MB memory cap, 250:1 ratio cap",
        ),
        SubsystemCapability::new(
            "Graphics",
            "HTML5 Canvas 2D API & State Model",
            CapabilityStatus::ImplementedAndTested,
            "W3C Canvas 2D rendering context, save/restore state stack, 2D affine transforms, paths, fill/stroke, ImageData",
        ),
        SubsystemCapability::new(
            "Graphics",
            "Safe SVG Vector Subset",
            CapabilityStatus::ImplementedAndTested,
            "Safe SVG shapes renderer with script execution and external network tracking strictly blocked",
        ),
        SubsystemCapability::new(
            "Media",
            "Audio/Video Lifecycle & Codec Matrix",
            CapabilityStatus::ImplementedAndTested,
            "WebM/VP8/VP9/AV1/Opus royalty-free priority; H.264/AAC platform delegation; monotonic MediaClock sync",
        ),
        SubsystemCapability::new(
            "Graphics",
            "GPU Resource Management & CPU Fallback",
            CapabilityStatus::ImplementedAndTested,
            "wgpu hardware abstraction with automatic seamless fallback to SoftwareSurface on device loss (ADR-0003)",
        ),
        SubsystemCapability::new(
            "Process & IPC",
            "Browser Coordinator & Channel Brokerage",
            CapabilityStatus::ImplementedAndTested,
            "Authoritative PID 1 coordinator, bounded IPC channel queues with backpressure, versioned protocol (v1)",
        ),
        SubsystemCapability::new(
            "Process & IPC",
            "Site Isolation & Schemeful Process Pool",
            CapabilityStatus::ImplementedAndTested,
            "Strict schemeful site separation, renderer process pool, cross-site colocation prevention",
        ),
        SubsystemCapability::new(
            "Process & IPC",
            "Shared Memory Zero-Copy Buffer Transfer",
            CapabilityStatus::ImplementedAndTested,
            "SharedMemoryBuffer with exclusive take_data ownership transfer and allocation caps",
        ),
        SubsystemCapability::new(
            "Process & IPC",
            "Crash Supervisor & Tab Recovery",
            CapabilityStatus::ImplementedAndTested,
            "Sanitized crash reports, tab health states, automated tab recovery, GPU crash recovery",
        ),
        SubsystemCapability::new(
            "Process & IPC",
            "Prioritized Task Scheduler",
            CapabilityStatus::ImplementedAndTested,
            "Preemptive prioritized scheduling (Input/Nav > Compositing > Default > Idle) with worker thread pool",
        ),
        SubsystemCapability::new(
            "UI & Shell",
            "Tab Strip & Navigation History",
            CapabilityStatus::ImplementedAndTested,
            "Multi-window management, TabStrip, back/forward history stacks, Omnibox URL/search parsing",
        ),
        SubsystemCapability::new(
            "DevTools",
            "Chrome DevTools Protocol (CDP) 1.3 Transport",
            CapabilityStatus::ImplementedAndTested,
            "JSON-RPC 2.0 message schema, session lifecycle, unsupported method rejection (-32601)",
        ),
        SubsystemCapability::new(
            "DevTools",
            "CDP Domain Matrix (Browser, Target, Page, Runtime, DOM, CSS, Network, Log, Input)",
            CapabilityStatus::ImplementedAndTested,
            "9 domain implementations with sandbox evaluation boundary & DevTools target security",
        ),
    ]
}
