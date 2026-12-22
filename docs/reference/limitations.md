# Current limits

[Documentation](../README.md) → Current limits

These limits describe the current source, not a guarantee about older releases.
Treat InstallMon as an early inventory and observation tool.

| Area | What to expect today |
| --- | --- |
| Installation origins | The daemon creates sessions but does not reliably link installed files, installations, sources, and evidence |
| Session completion | Daemon-created sessions are not automatically completed |
| Process collection | Roughly 800 ms polling can miss short-lived commands; process/PID reuse handling is incomplete |
| File coverage | Fixed, existing roots only; no recursive watches or watch configuration |
| File event accuracy | The daemon infers create/modify from executable state instead of fully decoding the event mask; delete/rename collection is incomplete |
| File actor | Inotify observations currently record the daemon PID; it is not proof of the process that changed the file |
| Backends | procfs and inotify are implemented; eBPF, Audit, and fanotify collectors are not |
| Scope | Storage/watch selection, not a strict UID boundary |
| Inventory identity | Scans match primarily by executable name; duplicate names at different paths may collapse |
| Timestamps | Scans do not refresh `last_seen_at` for already known names |
| Service state | Some stop/uninstall errors are ignored; heartbeat freshness and general duplicate prevention need work |
| Custom databases | Service setup/detached spawning does not forward `--database` |
| Fallback storage | Failure to open a default path can use shared `/tmp/installmon/installmon.db` |
| Auditing | Checks SQLite integrity, missing inventory paths, and a recent session window; no binary hash comparison |
| Exports | Fixed record limits and incomplete format/entity validation; not backups |
| Retention | No configured automatic retention or resource budgets |
| Secrets | Pattern-based redaction does not cover every field or every secret format |
| Platform claims | Cross-compilation does not prove runtime support on every distribution or architecture |

The TUI makes inventory review easier; it does not remove the collector limits.
`present` means the recorded path resolves. It does not prove the file is the same
version, runs correctly, or came from a trusted publisher.

Use [the roadmap](../roadmap.md) to see the planned order of fixes. Fixes need
regression evidence before their limitations can be removed from this page.
