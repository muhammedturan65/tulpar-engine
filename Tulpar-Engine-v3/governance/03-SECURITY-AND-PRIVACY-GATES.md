# Security & Privacy Hard Gates

## Threat domains
Renderer RCE, sandbox escape, GPU process compromise, IPC confused deputy, origin/site confusion, PSL/cookie leakage, CORS/CSP bypass, TLS downgrade, DNS leak, cache poisoning, extension privilege escalation, WebRTC IP leak, malicious media/font/image, shader DoS, JIT code execution, storage cross-site leakage, update rollback, private browsing residue.

## Mandatory controls
- Threat model per subsystem and trust boundary diagram.
- Least privilege and OS-enforced sandbox proof.
- IPC schema validation, bounds, rate limits, authentication.
- Origin/site/storage partition tests.
- Parser and decoder fuzzing.
- Permissions default-deny and user-visible grants.
- Private mode disk/cache/log/crash residue tests.
- Secure update signature and anti-rollback tests.
- Privacy data inventory, retention, opt-in and deletion policy.

Critical/high exploitable finding blocks milestone/release. Safe Rust is not a security certification. A `sandboxed=true` flag is not OS enforcement evidence.
