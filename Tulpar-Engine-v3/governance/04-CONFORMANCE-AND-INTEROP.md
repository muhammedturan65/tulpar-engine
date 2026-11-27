# Conformance and Interoperability Policy

- WPT, Test262, WebGL CTS, WebGPU CTS, WebRTC/MSE suites are separate.
- Pin exact commit SHA and store runner version, filters, environment and raw result.
- Report pass/fail/timeout/skip/disabled/harness-error separately.
- Test262 measures ECMAScript language behavior, not complete DOM/Web APIs.
- WPT subset score must never be presented as whole web compatibility.
- Flaky quarantine requires owner, expiry date and bug ID; quarantined tests do not count as pass.
- Reference browsers are comparison data, not normative authority.
- Every supported feature links to spec section and tests.
