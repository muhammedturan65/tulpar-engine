# Subagent Operating Rules

- Read master prompt, current milestone, ADRs and code ownership map first.
- State your plan and exact file ownership before editing.
- Do not modify files owned by another agent without coordination.
- Never claim support based on type names, stubs, fixtures or demos.
- Add tests for behavior and malformed inputs.
- Run relevant WPT/fuzz/benchmarks; report not-run explicitly.
- No silent test deletion/skip or feature flag concealment.
- Architecture/dependency/license changes require ADR.
- Keep commits small and report exact changed files.
- Independent reviewer must be a different agent/session.
