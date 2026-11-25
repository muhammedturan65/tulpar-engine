# Security & Privacy Gates

## Mandatory threat assumptions
- Web content is hostile.
- Renderer can be compromised.
- IPC input can be malformed or malicious.
- Network peers and downloaded files are untrusted.
- Extensions are potentially malicious.
- GPU/media/font/image parsers process attacker-controlled data.

## Mandatory controls
- Browser process owns policy and permission decisions.
- Renderer sandbox enforced at OS level.
- Origin/site isolation and storage partitioning.
- PSL public and private suffix support.
- TLS certificate validation.
- Resource limits, timeouts, cancellation and backpressure.
- Safe download handling.
- Secure IPC schema validation.
- No secret in logs/crash dumps.
- Signed update chain and rollback protection.
- Privacy controls for DNS, telemetry, crash reports and tracking protection.

## Security test classes
- parser fuzzing
- IPC fuzzing
- sandbox denial probes
- cross-origin isolation
- navigation/redirect/CORS
- storage/cookie partitioning
- GPU/media/image/font malformed inputs
- extension permission escalation
- update signature/rollback tests

Critical/High findings block release. Security claims require evidence, not flags or documentation
alone.
