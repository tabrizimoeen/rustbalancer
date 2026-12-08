# RustBalancer engineering instructions

- Use stable Rust, Edition 2024, and the Cargo workspace. Forbid unsafe code in first-party crates.
- Use Tokio and Hyper for the core engine. Keep dependency directions documented and acyclic.
- Keep request paths free of panics and synchronous locks across await points. Use bounded resources, streaming I/O, cancellation-safe ownership, and atomic accounting where appropriate.
- Preserve TCP half-closes. Never automatically replay potentially transmitted non-idempotent HTTP requests.
- Validate all configuration before activation. Require authentication for administrative endpoints by default.
- Maintain Windows development and Linux deployment support. Document major decisions in ADRs.
- Run formatting, workspace checks, strict Clippy, tests, and release builds at each phase. Record actual results in PROJECT_STATUS.md. Measure before making performance claims.

## Graphify

Use the committed `graphify-out/graph.json` to orient yourself in the Rust code and Cargo dependency graph. Confirm important details against the source. When changing Rust code or Cargo manifests, regenerate the graph using the commands in the README.

## Bilingual issue tracking

- Read the English GitHub issues by default when planning work; do not read both
  translated backlogs routinely. Read the counterpart when needed to preserve
  its current edits during a paired update, and verify both writes.

- For task/issue work requested in this project, maintain corresponding issues in both `tabrizimoeen/rustbalancer` repositories: GitLab titles and descriptions in Persian; GitHub titles and descriptions in English. The user has authorized this paired workflow; do not ask again for each mirror operation.
- Keep scope, acceptance criteria, priority, dependencies, checklist progress and open/closed state equivalent. Translate substantive task updates into the language of each destination.
- Before creating an issue, check both trackers for an existing counterpart. Use reciprocal links and stable mirror markers to identify pairs; never assume issue numbers match.
- Preserve unrelated labels, comments and edits. Do not copy secrets, confidential/private-only information, or unrelated material into the public GitHub repository.
- Verify both writes. If one service fails, report the incomplete pair and retry by its existing links/markers rather than creating duplicates. Do not claim continuous synchronization is configured.
- This is an agent-executed workflow when working on requested tasks, not an unattended webhook service. Manual changes outside agent work require an explicitly deployed synchronization service to propagate automatically.
- Repository mirroring covers Git history separately from issues; issue synchronization does not authorize unrelated code pushes or deployments.
- See `docs/issue-mirroring.md` for repository URLs, current issue pairs and the synchronization design.

## Publishing from this checkout

- This checkout's local Git configuration sets `remote.pushDefault=origin` and two `remote.origin.pushurl` values, for GitLab and GitHub. A normal `git push` (or `git push origin <branch>`) publishes to both destinations. Fetch/pull from origin still uses GitLab.
- For authorized code publication, use the paired push configuration and verify each destination separately. A partial push failure is not synchronization success; report it and retry without force-pushing unrelated changes.
- This local configuration is not transferred by cloning and is not a server-side GitLab mirror. It does not synchronize issues or edits made directly in either hosting service.
