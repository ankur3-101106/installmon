# Project Roadmap: InstallMon

[InstallMon](../README.md) > [Documentation Hub](README.md) > Project Roadmap

InstallMon aims to answer: **what software changed on this Linux host, how did it
get here, and what evidence supports that explanation?**

This roadmap prioritizes reliable observations and useful installation provenance
before adding more collection backends. It is based on the repository reviewed on
2026-12-22. GitHub's latest published release is `v0.1.0`; changes on `main` may not
be present in that release. Version targets below are proposals, not release dates
or promises of compatibility. Every milestone remains planned until its exit
criteria are demonstrated.

## Current baseline

| Area | Implemented in the repository | Remaining limitation |
| --- | --- | --- |
| Process collection | `/proc` polling approximately every 800 ms; installer command recognition | Short-lived processes can be missed; PID reuse and process lifecycle need stronger handling |
| Filesystem collection | Nonrecursive inotify watches on selected existing directories | Missing trees are not picked up automatically; delete/rename semantics and overflow recovery need implementation |
| Sessions | Recognized installer processes create sessions and process events | Sessions remain active; child process grouping and filesystem-to-session linkage are incomplete |
| Provenance | Models, tables, and APIs for software, installations, artifacts, and evidence | The daemon does not populate a complete linked installation history; source models do not establish collected origins |
| Storage | SQLite WAL, schema v1, transactional batch API, event pruning API | Daemon writes are generally individual; retention and recovery are not an operational workflow |
| Interfaces | 14 explicit CLI subcommands and a six-tab TUI | JSON behavior, error handling, pagination, and completeness need contract tests |
| Service lifecycle | systemd user/system operations and standalone spawning | Stop/uninstall error reporting, duplicate prevention, process identity, and shutdown confirmation need hardening |
| Kernel backends | Capability probes for BTF, audit, and fanotify | No event collectors for these backends; selected fields now stay with implemented procfs/inotify, while runtime health still needs stronger checks |
| Distribution | Installer and four-target GNU/musl release build matrix | Cross-compilation is not runtime verification; only the x86_64 GNU release target currently receives a host smoke test |
| Privacy | Argument sanitization and sanitizer tests | All persistence, logging, metadata, and export paths need coverage before claiming complete redaction |

These are implemented foundations, not evidence that every supported environment
or workflow is production-ready. See the [architecture](development/architecture.md)
and [compatibility matrix](reference/compatibility.md) alongside the source when
assessing support claims.

## Milestone sequence

| Order | Proposed target | Outcome | Depends on |
| --- | --- | --- | --- |
| 1 | `0.1.x` hardening | Accurate collection, status, and lifecycle reporting | Existing baseline |
| 2 | `0.2` provenance | An installation can be explained from command to artifact | Milestone 1 |
| 3 | `0.3` continuous operation | Configurable, bounded, recoverable monitoring | Milestone 2; configuration and recursive watching can begin earlier |
| 4 | `0.4` integrity and audit | Recorded artifacts can be compared with later filesystem state | Milestones 2–3 |
| 5 | `0.5+` kernel collection | Optional kernel collectors improve measured coverage | Milestones 1–3 and a stable collector interface |
| 6 | `1.0` readiness | Documented contracts and repeatable operational evidence | Stable core milestones; experimental collectors may remain optional |

## 1. Establish a trustworthy baseline — proposed 0.1.x

**Goal:** Report what InstallMon actually observes and make failures visible.

- [ ] Separate host capability detection, implemented backends, selected backends,
  and successfully running collectors. Align CLI, TUI, stored snapshots, and daemon
  heartbeats; explain degraded operation.
- [ ] Interpret inotify masks correctly. Implement deletion, rename pairing,
  attribute changes, watch invalidation, and overflow detection. Do not infer
  creation merely because a file is executable.
- [ ] Stop recording the daemon's PID as the actor responsible for an inotify
  change. Represent unavailable actor identity explicitly.
- [ ] Track process identity using PID plus process start information; retry
  transient inspection failures and avoid suppressing observations after PID reuse.
- [ ] Define user/system monitoring boundaries and test them, including custom
  database paths, UID filtering, permissions, and service-launched daemons.
- [ ] Prevent duplicate daemon instances per scope/database. Make heartbeat writes
  atomic, verify process identity and freshness, and confirm shutdown before
  claiming success. Propagate stop, restart, and uninstall failures.
- [ ] Audit redaction boundaries using synthetic credentials. Verify persisted
  records, source URLs, metadata, logs, CLI output, and exports.
- [ ] Add isolated daemon and service regression fixtures. Correct documentation
  that describes capability probes or model definitions as working collectors.

**Exit criteria:** Fixtures demonstrate correct event semantics, PID reuse
handling, scope isolation, failure reporting, and secret redaction. Status agrees
with the collectors that are running. Existing workspace CI remains green.

## 2. Complete installation provenance — proposed 0.2

**Goal:** Make `inspect` explain a recorded installation using linked evidence.

- [ ] Introduce a correlation component that connects installer roots, descendants,
  process observations, and candidate filesystem changes.
- [ ] Implement session transitions for active, completed, interrupted, and unknown
  outcomes. Handle daemon restart and partial observation without inventing an exit
  status or treating a disappeared process as proof of successful installation.
- [ ] Populate process, installation, artifact, source, and evidence records from
  collected activity. Add missing persistence APIs and migrations as required.
- [ ] Extract sanitized source URLs, repository identifiers, destinations, and
  version hints where the observations support them.
- [ ] Keep directly observed facts separate from inferred associations. Explain
  confidence, uncertainty, and competing candidate sessions.
- [ ] Define software identity beyond basename so the same executable name in
  different paths or scopes does not collapse unrelated installations.
- [ ] Show the command → session → installation → artifact/evidence chain in CLI
  JSON and the TUI. Distinguish baseline discovery from an observed installation.
- [ ] Add deterministic scenarios for direct download/copy, archive extraction,
  source builds, package manager activity, and concurrent installers. Use local
  fixtures; avoid depending on live package repositories.

**Exit criteria:** A fixture installing a local executable yields a completed or
explicitly uncertain session, a linked software installation, artifact records,
and supporting evidence visible through `inspect --json`. Concurrent fixtures do
not receive unjustified cross-links. A baseline scan does not fabricate provenance.

## 3. Support sustained monitoring — proposed 0.3

**Goal:** Run continuously with explicit coverage and bounded resource use.

- [ ] Add validated configuration for watched roots, exclusions, recursion,
  polling interval, retention, and collector selection. Document defaults and
  configuration/CLI precedence; avoid collecting the daemon's own database/logs.
- [ ] Implement recursive inotify discovery for existing trees and newly created
  or moved directories. Handle absent roots appearing later, watch limits,
  invalidated watches, symlinks, and rescan after overflow.
- [ ] Decouple collection, correlation, and persistence through bounded queues.
  Batch writes and define backpressure, flush, shutdown, and loss accounting.
- [ ] Surface queue depth, dropped events, watch counts, storage failures, and
  coverage gaps through diagnostics and heartbeat/status output.
- [ ] Turn the existing pruning API into a documented retention workflow that
  preserves referential consistency and useful provenance summaries.
- [ ] Make exports paginated or streaming; remove silent fixed-size truncation.
  Audit all relevant records rather than only the most recent session window.
- [ ] Test migration from existing databases, backup/restore, disk-full behavior,
  locked databases, interrupted writes, and recovery after restart.
- [ ] Establish reproducible idle and burst benchmarks for CPU, memory, event loss,
  write latency, and database growth. Set numerical release budgets from measured
  results before declaring this milestone complete.

**Exit criteria:** A documented soak test covers ordinary and burst workloads;
queues and memory stay within declared limits. Loss and degraded coverage are
visible. Full exports exceed today's fixed limits without omitting records, and
retention/recovery tests preserve database consistency.

## 4. Make integrity auditing useful — proposed 0.4

**Goal:** Explain how recorded artifacts differ from their later state.

- [ ] Compute SHA-256 baselines asynchronously using an established implementation.
  Record when a baseline was captured and which installation produced it.
- [ ] Handle files still being written, replacement during hashing, symlinks,
  permissions, and files too large or inaccessible under configured limits.
- [ ] Compare current hashes and relevant metadata with the baseline; report
  missing, changed, unchanged, and unverifiable artifacts separately.
- [ ] Preserve installation/update history and link a legitimate replacement to
  its own session instead of silently rewriting the previous baseline.
- [ ] Define stable audit JSON and exit codes suitable for automation. Present
  drift as a finding, with evidence, rather than automatically calling it malicious.

**Exit criteria:** Fixtures for unchanged, modified, replaced, removed, and unreadable
artifacts produce distinct results. Hashing stays within the resource budgets
established in milestone 3. Documentation explains that an observed baseline does
not independently prove publisher authenticity or historical trustworthiness.

## 5. Add optional kernel collectors — proposed 0.5+

**Goal:** Improve process and filesystem coverage without losing portable fallbacks.

Start with a shared collector contract for initialization, events, health, lost
records, and shutdown. Retain procfs/inotify as explicit fallbacks. Select the first
kernel backend using measured missed-event cases and compatibility needs.

| Candidate | Deliverable | Acceptance gate |
| --- | --- | --- |
| eBPF process collector | Exec/exit observations with process identity and timestamps | Demonstrated capture of short-lived fixtures, explicit event-loss reporting, and tested fallback on permission or kernel incompatibility |
| Linux Audit collector | Reassemble multi-record events and integrate with the common event model | Tested coexistence with auditd and existing rules; never assume exclusive control of host audit configuration |
| fanotify collector | Mount/filesystem notification coverage where supported | Tested kernel/filesystem/privilege matrix and actor/path limitations; use notification mode unless a separate enforcement feature is explicitly designed |

- [ ] Add each backend behind explicit selection/availability checks and sanitize
  its output before persistence.
- [ ] Deduplicate overlapping observations without obscuring their source.
- [ ] Compare event coverage and overhead against the same procfs/inotify fixtures.
- [ ] Test restricted containers, unsupported kernels, unavailable capabilities,
  collector failure, and recovery. Publish actual limits with benchmark evidence.

**Exit criteria per backend:** It collects real events end to end, passes the shared
provenance fixtures, exposes coverage/loss, and falls back visibly. BTF presence or
a successful probe alone never qualifies a backend as implemented or active.

## 6. Define the stable product — proposed 1.0

**Goal:** Users can depend on documented behavior and upgrade safely.

- [ ] Define and test CLI arguments, JSON schemas, error/exit behavior, configuration
  precedence, and database migration compatibility.
- [ ] Add TUI error recovery and terminal restoration tests; keep interface output
  consistent with the underlying records and collector health.
- [ ] Exercise user/system systemd and standalone lifecycle scenarios. State
  explicitly which non-systemd init systems have native integration, if any.
- [ ] Run release binaries on x86_64 and AArch64, GNU and musl environments using
  suitable native or emulated runners. Test installer fallback and failure paths.
- [ ] Extend platform runtime checks beyond the current host smoke tests. Maintain
  the Rust 1.89 minimum-version job and committed lockfile now used by CI/release
  builds; add reproducibility evidence beyond fixed dependency resolution.
- [ ] Define release checksum verification behavior and publisher verification
  instructions; document the difference between integrity and authenticity.
- [ ] Publish upgrade, backup, retention, recovery, permissions, and troubleshooting
  guides consistent with the tested compatibility matrix.
- [ ] Meet the measured resource/coverage budgets and publish known limitations,
  including procfs polling gaps and inferred filesystem attribution.

**Exit criteria:** All supported core workflows pass on the declared matrix,
upgrades preserve existing data, documented contracts have automated coverage,
and release artifacts have reproducible validation evidence. Experimental kernel
collectors need not block a stable release of the core product.

## Scope and tracking

The default product remains a local Linux observer with CLI/TUI access. Remote
fleet management, hosted dashboards, Windows/macOS collectors, automated rollback
or uninstallation, and blocking filesystem enforcement are outside this sequence.
Revisit them only after concrete demand and a separate design.

Track work as GitHub issues linked to the relevant milestone. Each issue should
identify the observed problem, affected crates, implementation dependencies,
acceptance fixtures, documentation changes, and validation evidence. At the review
date, no open GitHub issues were returned; the milestones above are proposed work,
not an existing assigned backlog. Complete milestones using demonstrated exit
criteria rather than feature counts or calendar estimates.

Immediate implementation order: **accurate backend status → event semantics and
scope/lifecycle correctness → linked provenance → recursive coverage and bounded
operation → integrity audit → optional kernel collectors**.

## Related documentation

- [Architecture Overview](development/architecture.md)
- [Development & Contributing](development/contributing.md)
- [Commit Guidelines](../COMMIT.md)
- [Database Schema](reference/database.md)
- [Security & Sanitization](reference/security.md)
- [Platform Compatibility](reference/compatibility.md)

[← Back to Documentation Hub](README.md) | [← Back to Main README](../README.md)
