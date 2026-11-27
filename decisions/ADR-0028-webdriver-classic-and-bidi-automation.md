# ADR-0028: WebDriver Classic and WebDriver BiDi Automation Architecture

## Status
**Accepted** (Milestone M029)

## Context
Browser automation is essential for automated testing, continuous integration (CI), real-world web compatibility analysis, and WPT harness orchestration. The browser industry historically used W3C WebDriver (Classic), which relies on HTTP request-response polling. Modern standards have evolved to W3C WebDriver BiDi, a bidirectional JSON-RPC protocol over WebSockets that provides asynchronous event streaming (network events, DOM mutations, console logs, and script evaluation).

To achieve industry parity and support automated regression testing across 100–300 representative test sites, Tulpar Engine requires a lightweight, 100% Safe Rust WebDriver automation implementation supporting both Classic and BiDi paradigms.

## Decision

1. **Dual Architecture (Classic REST + BiDi WebSocket):**
   - **WebDriver Classic:** Exposes standard W3C REST endpoints:
     - `POST /session`: Allocates session and initializes BrowserContext.
     - `DELETE /session/{session_id}`: Closes session.
     - `POST /session/{session_id}/url`: Navigates to a target URL.
     - `GET /session/{session_id}/url`: Queries the current URL.
     - `GET /session/{session_id}/title`: Queries document title.
     - `POST /session/{session_id}/element`: Finds elements by CSS selector.
     - `POST /session/{session_id}/element/{element_id}/click`: Dispatches synthetic click events.
     - `POST /session/{session_id}/element/{element_id}/value`: Sends keyboard inputs.
     - `GET /session/{session_id}/screenshot`: Captures base64 viewport image.
   - **WebDriver BiDi:** Exposes bi-directional event stream over WebSockets:
     - `session.new` / `session.status`
     - `browsingContext.navigate` / `browsingContext.create` / `browsingContext.close`
     - `script.evaluate` / `script.callFunction`
     - `network.beforeRequestSent` / `network.responseCompleted`
     - `log.entryAdded` (console and JavaScript error capture)

2. **Headless & Headed Parity:**
   - Automation must produce identical DOM trees, CSS styling, layout fragments, and network executions regardless of whether running headless (offscreen surface) or headed (OS desktop window).

3. **Privacy Redaction & Clean Profile:**
   - Automation crawls must default to ephemeral clean profiles (`incognito`/isolated partition).
   - Any captured network traces or DOM dumps must automatically redact credentials, Authorization headers, and sensitive cookies before serializing artifacts.

## Consequences

- **Positive:** Enables automated end-to-end execution of WPT suites and representative 100–300 page corpora without third-party drivers.
- **Positive:** Supports modern BiDi clients (Puppeteer, Playwright, Selenium BiDi) with zero native C++ dependencies.
- **Constraints:** High-frequency bi-directional event streaming requires non-blocking IPC queues to avoid backpressure on the main event loop.
