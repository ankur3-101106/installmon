# Current limits

[Documentation](../README.md) → Current limits

These limits describe the current source, not a guarantee about older releases.
Treat InstallMon as an early inventory and observation tool.

| Area | What to expect today |
| --- | --- |
| Installation origins | For non-package-manager sessions (excluding `apt`, `apt-get`, `dpkg`, `pacman`, `dnf`, `yum`, `zypper`, `apk` and their descendants), the daemon records correlated created/edited files in `artifacts`, `evidence`, `events`, and session metadata; `installations` and `sources` rows are not yet automatically linked |
| Session completion | Daemon-created sessions finalize as `completed` after tracked processes exit (plus a short grace period) or `interrupted` on daemon shutdown; exit codes are not observed |
| Process collection | `/proc` polling (500 ms idle / 100 ms while a tracked session is active) can still miss very short-lived commands; start-time tracking guards against PID reuse |
| File coverage | Fixed existing roots plus temporary dynamic watches (capped) for active session working directories, output hints, and newly created subdirectories; no persistent recursive watch configuration |
| File event accuracy | Inotify masks are decoded for create, modify/close-write, attribute, and delete/move events; queue overflows are logged without full rescan recovery |
| File actor | Inotify events record a process PID only when matched via `/proc/<pid>/fd`; otherwise `pid` is `0` with `actor_known: false` and `observer_pid` in metadata |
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
