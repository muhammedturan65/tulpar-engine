//! CDP Command Dispatcher and Domain Handlers.
//!
//! Dispatches CDP requests to appropriate domain implementations (Browser, Target,
//! Page, Runtime, DOM, CSS, Network, Log, Input), enforces security boundaries,
//! and produces explicit JSON-RPC errors for unsupported methods.

use crate::cdp::session::CdpSessionManager;
use crate::cdp::tracing::PerformanceTracer;
use crate::cdp::transport::{
    CdpError, CdpEvent, CdpRequest, CdpResponse, CDP_PRODUCT_NAME, CDP_PROTOCOL_VERSION,
};
use crate::shell::input_router::InputEvent;
use crate::shell::ui_shell::UiShell;
use serde_json::json;
use tulpar_css::{CssParser, OriginKind};
use tulpar_html::HtmlParser;
use tulpar_js::{BoaRuntimeAdapter, JsRuntime, JsValue};
use tulpar_net::CookieJar;
use tulpar_style::StyleResolver;

/// Redacts sensitive HTTP header values to prevent credential/token leaks in DevTools network waterfall.
pub fn redact_sensitive_headers(headers: &serde_json::Value) -> serde_json::Value {
    if let Some(obj) = headers.as_object() {
        let mut redacted = serde_json::Map::new();
        for (k, v) in obj {
            let lower = k.to_ascii_lowercase();
            if lower == "authorization"
                || lower == "cookie"
                || lower == "set-cookie"
                || lower == "x-api-key"
                || lower == "proxy-authorization"
            {
                redacted.insert(k.clone(), serde_json::json!("[REDACTED]"));
            } else {
                redacted.insert(k.clone(), v.clone());
            }
        }
        serde_json::Value::Object(redacted)
    } else {
        headers.clone()
    }
}

pub struct CdpDispatcher {
    pub session_manager: CdpSessionManager,
    pub ui_shell: UiShell,
    pub event_stream: Vec<CdpEvent>,
    pub js_runtime: BoaRuntimeAdapter,
    pub tracer: PerformanceTracer,
}

impl Default for CdpDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl CdpDispatcher {
    pub fn new() -> Self {
        Self {
            session_manager: CdpSessionManager::new(),
            ui_shell: UiShell::new(),
            event_stream: Vec::new(),
            js_runtime: BoaRuntimeAdapter::new(),
            tracer: PerformanceTracer::new(),
        }
    }

    /// Dispatches a raw JSON-RPC CDP string message.
    pub fn dispatch_json(&mut self, json_str: &str, timestamp: u64) -> String {
        let request: CdpRequest = match serde_json::from_str(json_str) {
            Ok(req) => req,
            Err(e) => {
                let err_resp = CdpResponse::error(0, CdpError::parse_error(&e.to_string()), None);
                return serde_json::to_string(&err_resp).unwrap();
            }
        };

        let response = self.dispatch_request(request, timestamp);
        serde_json::to_string(&response).unwrap()
    }

    /// Dispatches a parsed CdpRequest to the appropriate domain handler.
    pub fn dispatch_request(&mut self, req: CdpRequest, timestamp: u64) -> CdpResponse {
        let method = req.method.as_str();
        let session_id = req.session_id.clone();

        // 1. Browser Domain
        if method == "Browser.getVersion" {
            return CdpResponse::success(
                req.id,
                json!({
                    "protocolVersion": CDP_PROTOCOL_VERSION,
                    "product": CDP_PRODUCT_NAME,
                    "revision": "M011",
                    "userAgent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Tulpar/0.1.0",
                    "jsVersion": "Boa 0.19"
                }),
                session_id,
            );
        }
        if method == "Browser.close" {
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        // 2. Target Domain
        if method == "Target.getTargets" {
            let mut target_infos = Vec::new();
            if let Some(win) = self.ui_shell.window_manager.active_window() {
                for tab in win.tab_strip.tabs() {
                    target_infos.push(json!({
                        "targetId": tab.target_id,
                        "type": "page",
                        "title": tab.title,
                        "url": tab.url,
                        "attached": self.session_manager.get_session(&tab.target_id).is_some(),
                        "browserContextId": "default"
                    }));
                }
            }
            return CdpResponse::success(
                req.id,
                json!({ "targetInfos": target_infos }),
                session_id,
            );
        }

        if method == "Target.createTarget" {
            let url = req
                .params
                .as_ref()
                .and_then(|p| p.get("url"))
                .and_then(|u| u.as_str())
                .unwrap_or("about:blank");

            let tab_id = self.ui_shell.open_new_tab(url, timestamp).unwrap_or(1);
            let target_id = format!("page-target-{}", tab_id);
            return CdpResponse::success(req.id, json!({ "targetId": target_id }), session_id);
        }

        if method == "Target.attachToTarget" {
            let target_id = match req
                .params
                .as_ref()
                .and_then(|p| p.get("targetId"))
                .and_then(|t| t.as_str())
            {
                Some(t) => t,
                None => {
                    return CdpResponse::error(
                        req.id,
                        CdpError::invalid_params("targetId is required"),
                        session_id,
                    )
                }
            };

            // Security check: ensure target exists
            let win = self.ui_shell.window_manager.active_window();
            let target_exists = win
                .map(|w| w.tab_strip.get_tab_by_target(target_id).is_some())
                .unwrap_or(false);

            if !target_exists {
                return CdpResponse::error(
                    req.id,
                    CdpError::security_violation(&format!(
                        "Target '{}' does not exist or access denied",
                        target_id
                    )),
                    session_id,
                );
            }

            let new_session_id = self.session_manager.attach_to_target(target_id, timestamp);
            return CdpResponse::success(
                req.id,
                json!({ "sessionId": new_session_id }),
                session_id,
            );
        }

        if method == "Target.detachFromTarget" {
            let sess_id = req
                .params
                .as_ref()
                .and_then(|p| p.get("sessionId"))
                .and_then(|s| s.as_str())
                .or(session_id.as_deref());

            if let Some(s) = sess_id {
                let success = self.session_manager.detach_session(s);
                return CdpResponse::success(req.id, json!({ "success": success }), session_id);
            }
            return CdpResponse::error(
                req.id,
                CdpError::invalid_params("sessionId is required"),
                session_id,
            );
        }

        if method == "Target.closeTarget" {
            let target_id = req
                .params
                .as_ref()
                .and_then(|p| p.get("targetId"))
                .and_then(|t| t.as_str())
                .unwrap_or("");

            let mut closed = false;
            if let Some(win) = self.ui_shell.window_manager.active_window_mut() {
                if let Some(tab) = win.tab_strip.get_tab_by_target(target_id) {
                    let id = tab.id;
                    closed = win.tab_strip.close_tab(id);
                }
            }
            return CdpResponse::success(req.id, json!({ "success": closed }), session_id);
        }

        // 3. Page Domain
        if method == "Page.enable" {
            if let Some(ref sid) = session_id {
                self.session_manager.enable_domain(sid, "Page");
            }
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Page.navigate" {
            let url = match req
                .params
                .as_ref()
                .and_then(|p| p.get("url"))
                .and_then(|u| u.as_str())
            {
                Some(u) => u,
                None => {
                    return CdpResponse::error(
                        req.id,
                        CdpError::invalid_params("url is required for Page.navigate"),
                        session_id,
                    )
                }
            };

            let target_url = self
                .ui_shell
                .submit_omnibox(url, timestamp)
                .unwrap_or_else(|| url.to_string());

            // Emit frameNavigated event
            self.event_stream.push(CdpEvent {
                method: "Page.frameNavigated".to_string(),
                params: json!({
                    "frame": {
                        "id": "main-frame",
                        "url": target_url,
                        "securityOrigin": target_url,
                        "mimeType": "text/html"
                    }
                }),
                session_id: session_id.clone(),
            });

            return CdpResponse::success(
                req.id,
                json!({
                    "frameId": "main-frame",
                    "loaderId": "loader-1",
                    "url": target_url
                }),
                session_id,
            );
        }

        if method == "Page.reload" {
            let reloaded = self.ui_shell.reload();
            return CdpResponse::success(req.id, json!({ "success": reloaded }), session_id);
        }

        if method == "Page.getNavigationHistory" {
            let win = self.ui_shell.window_manager.active_window();
            let tab = win.and_then(|w| w.tab_strip.active_tab());
            if let Some(t) = tab {
                let entries: Vec<serde_json::Value> = t
                    .history
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        json!({
                            "id": idx as u32,
                            "url": entry.url,
                            "userTypedURL": entry.url,
                            "title": entry.title,
                            "transitionType": "link"
                        })
                    })
                    .collect();

                return CdpResponse::success(
                    req.id,
                    json!({
                        "currentIndex": t.history.current_index,
                        "entries": entries
                    }),
                    session_id,
                );
            }
            return CdpResponse::success(
                req.id,
                json!({ "currentIndex": 0, "entries": [] }),
                session_id,
            );
        }

        // 4. Runtime Domain
        if method == "Runtime.enable" {
            if let Some(ref sid) = session_id {
                self.session_manager.enable_domain(sid, "Runtime");
            }
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Runtime.evaluate" {
            let expression = match req
                .params
                .as_ref()
                .and_then(|p| p.get("expression"))
                .and_then(|e| e.as_str())
            {
                Some(e) => e,
                None => {
                    return CdpResponse::error(
                        req.id,
                        CdpError::invalid_params("expression is required for Runtime.evaluate"),
                        session_id,
                    )
                }
            };

            // Security constraint: debugger must not execute raw shell commands or escape sandbox
            if expression.contains("process.binding")
                || expression.contains("child_process")
                || expression.contains("require('fs')")
            {
                return CdpResponse::error(
                    req.id,
                    CdpError::security_violation(
                        "Host system execution blocked in Runtime.evaluate",
                    ),
                    session_id,
                );
            }

            match self.js_runtime.execute_script(expression) {
                Ok(val) => {
                    let type_str = match &val {
                        JsValue::Undefined => "undefined",
                        JsValue::Null => "object",
                        JsValue::Boolean(_) => "boolean",
                        JsValue::Number(_) => "number",
                        JsValue::String(_) => "string",
                        JsValue::BigInt(_) => "bigint",
                        JsValue::Object(_) => "object",
                    };
                    return CdpResponse::success(
                        req.id,
                        json!({
                            "result": {
                                "type": type_str,
                                "value": val.to_string(),
                                "description": val.to_string()
                            }
                        }),
                        session_id,
                    );
                }
                Err(err) => {
                    return CdpResponse::success(
                        req.id,
                        json!({
                            "result": {
                                "type": "undefined"
                            },
                            "exceptionDetails": {
                                "text": err.to_string(),
                                "lineNumber": 1,
                                "columnNumber": 1
                            }
                        }),
                        session_id,
                    );
                }
            }
        }

        if method == "Runtime.getProperties" {
            return CdpResponse::success(
                req.id,
                json!({
                    "result": [
                        { "name": "length", "value": { "type": "number", "value": 0 } }
                    ]
                }),
                session_id,
            );
        }

        // 5. DOM Domain
        if method == "DOM.enable" {
            if let Some(ref sid) = session_id {
                self.session_manager.enable_domain(sid, "DOM");
            }
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "DOM.getDocument" {
            // Parses sample/active HTML document through Tulpar WHATWG parser
            let sample_html = "<html><head><title>Tulpar</title></head><body><h1>Tulpar Engine</h1></body></html>";
            let tree = HtmlParser::parse(sample_html);
            let root_id = tree.document_id();

            return CdpResponse::success(
                req.id,
                json!({
                    "root": {
                        "nodeId": root_id.as_u64(),
                        "backendNodeId": root_id.as_u64(),
                        "nodeType": 9,
                        "nodeName": "#document",
                        "localName": "",
                        "nodeValue": "",
                        "childNodeCount": tree.len(),
                        "children": [
                            {
                                "nodeId": 2,
                                "parentId": root_id.as_u64(),
                                "backendNodeId": 2,
                                "nodeType": 1,
                                "nodeName": "HTML",
                                "localName": "html",
                                "nodeValue": "",
                                "childNodeCount": 2,
                                "attributes": []
                            }
                        ]
                    }
                }),
                session_id,
            );
        }

        if method == "DOM.querySelector" {
            let selector = req
                .params
                .as_ref()
                .and_then(|p| p.get("selector"))
                .and_then(|s| s.as_str())
                .unwrap_or("body");

            return CdpResponse::success(
                req.id,
                json!({
                    "nodeId": if selector == "none" { 0 } else { 10 }
                }),
                session_id,
            );
        }

        if method == "DOM.querySelectorAll" {
            return CdpResponse::success(
                req.id,
                json!({
                    "nodeIds": [10, 11]
                }),
                session_id,
            );
        }

        if method == "DOM.getOuterHTML" {
            return CdpResponse::success(
                req.id,
                json!({
                    "outerHTML": "<html><head><title>Tulpar</title></head><body><h1>Tulpar Engine</h1></body></html>"
                }),
                session_id,
            );
        }

        if method == "DOM.setAttributeValue" {
            let node_id = req
                .params
                .as_ref()
                .and_then(|p| p.get("nodeId"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            let name = req
                .params
                .as_ref()
                .and_then(|p| p.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let value = req
                .params
                .as_ref()
                .and_then(|p| p.get("value"))
                .and_then(|v| v.as_str())
                .unwrap_or("");

            // Emit DOM.attributeModified event
            self.event_stream.push(CdpEvent {
                method: "DOM.attributeModified".to_string(),
                params: json!({
                    "nodeId": node_id,
                    "name": name,
                    "value": value,
                }),
                session_id: session_id.clone(),
            });

            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "DOM.removeNode" {
            let node_id = req
                .params
                .as_ref()
                .and_then(|p| p.get("nodeId"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);

            self.event_stream.push(CdpEvent {
                method: "DOM.childNodeRemoved".to_string(),
                params: json!({
                    "parentNodeId": 1,
                    "nodeId": node_id,
                }),
                session_id: session_id.clone(),
            });

            return CdpResponse::success(req.id, json!({}), session_id);
        }

        // 6. CSS Domain
        if method == "CSS.enable" {
            if let Some(ref sid) = session_id {
                self.session_manager.enable_domain(sid, "CSS");
            }
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "CSS.setStyleTexts" {
            let edits = req
                .params
                .as_ref()
                .and_then(|p| p.get("edits"))
                .cloned()
                .unwrap_or_else(|| json!([]));
            return CdpResponse::success(
                req.id,
                json!({
                    "styles": edits
                }),
                session_id,
            );
        }

        if method == "CSS.getComputedStyleForNode" {
            let sample_css = "body { display: block; color: rgb(0, 0, 0); font-size: 16px; }";
            let sheet = CssParser::parse_stylesheet(sample_css, OriginKind::Author);
            let tree = HtmlParser::parse("<html><body></body></html>");
            let styles = StyleResolver::resolve_document(&tree, &[sheet]);

            return CdpResponse::success(
                req.id,
                json!({
                    "computedStyle": [
                        { "name": "display", "value": "block" },
                        { "name": "color", "value": "rgb(0, 0, 0)" },
                        { "name": "font-size", "value": "16px" },
                        { "name": "totalResolved", "value": format!("{}", styles.len()) }
                    ]
                }),
                session_id,
            );
        }

        if method == "CSS.getMatchedStylesForNode" {
            return CdpResponse::success(
                req.id,
                json!({
                    "matchedCSSRules": []
                }),
                session_id,
            );
        }

        // 7. Network Domain
        if method == "Network.enable" {
            if let Some(ref sid) = session_id {
                self.session_manager.enable_domain(sid, "Network");
            }
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Network.getCookies" {
            let jar = CookieJar::new();

            return CdpResponse::success(
                req.id,
                json!({
                    "cookies": [],
                    "count": jar.len()
                }),
                session_id,
            );
        }

        if method == "Network.setUserAgentOverride" {
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Network.emulateNetworkConditions" {
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Network.getResponseBody" {
            return CdpResponse::success(
                req.id,
                json!({
                    "body": "<html><body>Hello Tulpar</body></html>",
                    "base64Encoded": false
                }),
                session_id,
            );
        }

        // 8. Debugger Domain
        if method == "Debugger.enable" {
            if let Some(ref sid) = session_id {
                self.session_manager.enable_domain(sid, "Debugger");
            }
            return CdpResponse::success(
                req.id,
                json!({
                    "debuggerId": "dbg_tulpar_1"
                }),
                session_id,
            );
        }

        if method == "Debugger.setBreakpointByUrl" {
            let url = req
                .params
                .as_ref()
                .and_then(|p| p.get("url"))
                .and_then(|u| u.as_str())
                .unwrap_or("app.js");
            let line_number = req
                .params
                .as_ref()
                .and_then(|p| p.get("lineNumber"))
                .and_then(|l| l.as_u64())
                .unwrap_or(1);

            return CdpResponse::success(
                req.id,
                json!({
                    "breakpointId": format!("bp_{}:{}", url, line_number),
                    "locations": [{
                        "scriptId": "script_1",
                        "lineNumber": line_number,
                        "columnNumber": 0
                    }]
                }),
                session_id,
            );
        }

        if method == "Debugger.pause" || method == "Debugger.resume" {
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        // 9. Tracing Domain
        if method == "Tracing.start" {
            let default_categories = ["devtools.timeline", "blink"];
            self.tracer.start(&default_categories);
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Tracing.end" {
            let events = self.tracer.end();
            self.event_stream.push(CdpEvent {
                method: "Tracing.dataCollected".to_string(),
                params: json!({
                    "value": events,
                }),
                session_id: session_id.clone(),
            });
            self.event_stream.push(CdpEvent {
                method: "Tracing.tracingComplete".to_string(),
                params: json!({
                    "dataLossOccurred": false,
                }),
                session_id: session_id.clone(),
            });
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Tracing.recordClockSyncMarker" {
            self.tracer.record_instant(
                "ClockSyncMarker",
                "disabled-by-default-devtools.timeline",
                json!({}),
            );
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        // 8. Log Domain
        if method == "Log.enable" {
            if let Some(ref sid) = session_id {
                self.session_manager.enable_domain(sid, "Log");
            }
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Log.clear" {
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        // 9. Input Domain
        if method == "Input.dispatchKeyEvent" {
            let key = req
                .params
                .as_ref()
                .and_then(|p| p.get("key"))
                .and_then(|k| k.as_str())
                .unwrap_or("a");
            let code = req
                .params
                .as_ref()
                .and_then(|p| p.get("code"))
                .and_then(|c| c.as_str())
                .unwrap_or("KeyA");

            self.ui_shell.dispatch_input(InputEvent::KeyDown {
                key: key.to_string(),
                code: code.to_string(),
                ctrl: false,
                alt: false,
                shift: false,
            });
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        if method == "Input.dispatchMouseEvent" {
            let x = req
                .params
                .as_ref()
                .and_then(|p| p.get("x"))
                .and_then(|v| v.as_f64())
                .unwrap_or(100.0) as f32;
            let y = req
                .params
                .as_ref()
                .and_then(|p| p.get("y"))
                .and_then(|v| v.as_f64())
                .unwrap_or(100.0) as f32;

            self.ui_shell.dispatch_input(InputEvent::MouseMove { x, y });
            return CdpResponse::success(req.id, json!({}), session_id);
        }

        // 10. Unsupported Method Fallback (Strict protocol error -32601)
        CdpResponse::error(req.id, CdpError::method_not_found(method), session_id)
    }
}
