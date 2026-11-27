# Release & Supply Chain Gate

Every release candidate:
- Built from clean tagged commit with pinned toolchain.
- Actual artifact SBOM CycloneDX/SPDX validated.
- Provenance and hashes generated from build pipeline, not handwritten claims.
- Signed artifacts and update metadata; key custody/rotation documented.
- Anti-rollback, staged rollout, rollback and offline recovery tested.
- Install/update/uninstall/profile migration tested on each claimed platform.
- WPT regression, security suite, fuzz regression corpus and performance budgets pass.
- Privacy review for crash reporting/telemetry.
- Independent security and architecture review says RELEASE GO.

Never store signing secrets in source repo or agent prompts.
