# Tulpar Engine Security Policy and Disclosure Process

The Tulpar Engine project takes the security and privacy of our users and developers extremely seriously. This document outlines our vulnerability disclosure process, response SLA, and safe harbor policy.

---

## 1. Reporting a Vulnerability

If you discover a security vulnerability in Tulpar Engine (such as a sandbox escape, cross-origin data leak, memory corruption, or remote code execution), **DO NOT create a public GitHub issue.**

Please report the issue privately by emailing:
**`security@tulpar.org`**

### What to include in your report:
- Type of vulnerability (e.g. sandbox bypass, CORB bypass, memory leak, DoS).
- Exact version or Git commit of Tulpar Engine.
- Minimal, reproducible proof-of-concept (PoC) code or HTML testcase.
- Potential impact and any known mitigation.

We support PGP-encrypted security reports upon request.

---

## 2. Response and Remediation SLA

The Tulpar Security Response Team commits to the following timelines:

| Severity Level | CVSS Score Range | Initial Response SLA | Fix & Advisory Release SLA |
| :--- | :--- | :--- | :--- |
| **Critical** | 9.0 – 10.0 | $\le$ 12 hours | $\le$ 24–48 hours (Emergency Hotfix) |
| **High** | 7.0 – 8.9 | $\le$ 24 hours | $\le$ 7 calendar days |
| **Medium** | 4.0 – 6.9 | $\le$ 48 hours | $\le$ 30 calendar days |
| **Low / Informational** | 0.1 – 3.9 | $\le$ 5 business days | Next scheduled minor release train |

---

## 3. Safe Harbor

Activities conducted in good faith to identify vulnerabilities in Tulpar Engine are considered authorized:
- We will not initiate legal action against researchers who discover and report vulnerabilities responsibly.
- We will work with you to understand and resolve the issue quickly.
- We will publicly acknowledge your contribution in our release notes and security advisories (unless you prefer anonymity).

---

## 4. Supported Versions

| Version | Supported | Notes |
| :--- | :--- | :--- |
| **v2.0.x** | **Yes** | Current GA Stable train |
| **v1.x** | No | Superseded by v2.0 architecture |
