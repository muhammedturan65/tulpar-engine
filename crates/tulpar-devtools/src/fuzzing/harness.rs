//! Continuous fuzzing harness targeting core Tulpar parsers.
//! Evaluates HTML, CSS, SVG, URL, IPC, Image, and Network inputs.

use crate::fuzzing::corpus::{CorpusManager, CrashDeduplicator};
use std::panic::catch_unwind;
use tulpar_css::{CssParser, OriginKind};
use tulpar_html::HtmlParser;
use tulpar_net::h2::H2Frame;
use tulpar_net::TulparUrl;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuzzTargetKind {
    Html,
    Css,
    Url,
    Http2,
    Ipc,
    Svg,
}

pub struct FuzzTarget {
    pub kind: FuzzTargetKind,
    pub name: &'static str,
}

pub struct FuzzEngine {
    pub corpus: CorpusManager,
    pub deduplicator: CrashDeduplicator,
    pub total_executions: u64,
}

impl Default for FuzzEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl FuzzEngine {
    pub fn new() -> Self {
        let mut corpus = CorpusManager::new();
        // Seed initial valid inputs
        corpus.add_entry(
            b"<html><head><title>Fuzz</title></head><body><p>Hello</p></body></html>".to_vec(),
            1,
        );
        corpus.add_entry(
            b"body { margin: 0; color: #ff0000; font-size: 16px; }".to_vec(),
            2,
        );
        corpus.add_entry(
            b"https://tulpar.org:8080/search?q=rust#section1".to_vec(),
            3,
        );

        Self {
            corpus,
            deduplicator: CrashDeduplicator::new(),
            total_executions: 0,
        }
    }

    /// Executes a fuzz iteration against a designated target parser with panic isolation.
    pub fn fuzz_once(&mut self, target: FuzzTargetKind, payload: &[u8]) -> bool {
        self.total_executions += 1;
        let target_name = match target {
            FuzzTargetKind::Html => "HtmlParser",
            FuzzTargetKind::Css => "CssParser",
            FuzzTargetKind::Url => "UrlParser",
            FuzzTargetKind::Http2 => "Http2FrameParser",
            FuzzTargetKind::Ipc => "IpcParser",
            FuzzTargetKind::Svg => "SvgParser",
        };

        let result = catch_unwind(|| {
            match target {
                FuzzTargetKind::Html => {
                    if let Ok(text) = std::str::from_utf8(payload) {
                        let _tree = HtmlParser::parse(text);
                    }
                }
                FuzzTargetKind::Css => {
                    if let Ok(text) = std::str::from_utf8(payload) {
                        let _sheet = CssParser::parse_stylesheet(text, OriginKind::Author);
                    }
                }
                FuzzTargetKind::Url => {
                    if let Ok(text) = std::str::from_utf8(payload) {
                        let _parsed = TulparUrl::parse(text);
                    }
                }
                FuzzTargetKind::Http2 => {
                    let _frame = H2Frame::parse(payload);
                }
                FuzzTargetKind::Ipc => {
                    // Try decoding as JSON IPC message
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(payload) {
                        let _str = val.to_string();
                    }
                }
                FuzzTargetKind::Svg => {
                    // SVG parsing via HTML parser
                    if let Ok(text) = std::str::from_utf8(payload) {
                        let _tree = HtmlParser::parse(text);
                    }
                }
            }
        });

        if let Err(err) = result {
            let msg = if let Some(s) = err.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = err.downcast_ref::<String>() {
                s.clone()
            } else {
                "Unknown panic".to_string()
            };

            self.deduplicator.record_crash(target_name, payload, &msg);
            false
        } else {
            true
        }
    }
}
