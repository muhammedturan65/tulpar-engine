---
name: Web Platform Tests (WPT) Conformance Issue
about: Report a divergence from WHATWG / W3C specifications or WPT test suite
title: '[WPT] '
labels: ['conformance', 'wpt', 'spec-divergence']
assignees: ''
---

**Specification & Section**
- Spec: [e.g., WHATWG HTML Living Standard, CSS Box Alignment Level 3, RFC 9113 HTTP/2]
- Section / URL: [e.g., https://html.spec.whatwg.org/multipage/dom.html#...]

**WPT Test Path**
- WPT Path: [e.g., `html/dom/elements/global-attributes/dataset.html`]
- Pinned WPT Commit: [e.g., `f5a8b9c...`]

**Observed Result in Tulpar Engine**
- [ ] FAIL
- [ ] TIMEOUT
- [ ] HARNESS ERROR
- [ ] NOT IMPLEMENTED

**Test Output / Subtest Failure Details**
```
AssertionError: expected ... but got ...
```

**Expected Spec Behavior**
Describe what the normative specification requires in this test case.

**Proposed Resolution / Architectural Note**
Indicate whether fixing this requires modifying tokenizer, tree builder, cascade, layout box model, or JS bindings.
