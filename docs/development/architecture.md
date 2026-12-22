# Architecture

[Documentation](../README.md) → Architecture

There are two main inputs: a one-time scan and a running monitoring daemon. Both
save records in SQLite. The CLI and TUI read those records.

```mermaid
flowchart LR
    Scan[Directory scan] --> Inventory[Software inventory]
    Proc[procfs polling] --> Args[Argument redaction]
    Args --> Sessions[Installer sessions and process events]
    Watch[inotify watches] --> Files[File events and executable discoveries]
    Inventory --> DB[(SQLite)]
    Sessions --> DB
    Files --> DB
    DB --> CLI[CLI reports]
    DB --> TUI[Terminal views]
```

There is deliberately no completed correlation engine shown here: the daemon does
not yet reliably connect file changes to the installer session responsible for them.

## Crate responsibilities

| Crate | Responsibility |
| --- | --- |
| `installmon-core` | Event/provenance types and redaction helpers |
| `installmon-platform` | Linux capability probes, paths, heartbeat and service management |
| `installmon-database` | SQLite schema, migrations, records, queries, guarded inventory changes |
| `installmon-cli` | CLI arguments, dispatch, reports, foreground monitoring loop |
| `installmon-tui` | State, navigation, screen rendering, action menus |

The command parser lives in `crates/cli/src/args.rs`; execution starts in `lib.rs`.
Command handlers live under `commands/`. The monitoring implementation is currently
`daemon.rs`; it is not a separate process-monitoring library yet.

## Scan flow

1. Select explicit directories or the default local-prefix subset of PATH.
2. Read direct entries and check regular-file executable bits.
3. Match existing software primarily by name.
4. Insert new discoveries. Keep older entries, including missing ones.

A scan does not run the discovered executables or reconstruct their origins.

## Daemon flow

1. Select fixed roots for the chosen scope and watch roots that already exist.
2. Read inotify notifications and record file events; register executables in bin roots.
3. Poll `/proc` roughly every 800 ms, skipping processes already seen.
4. Recognize installer commands, sanitize arguments, create a session and event.
5. Update a scope-based heartbeat roughly every two seconds.

This loop has collection and attribution limits. See [current limits](../reference/limitations.md).
Host probes for BTF/audit/fanotify are separate from implemented collectors.

## TUI structure

`app/mod.rs` owns shared state and refreshes data. Other app modules handle
inventory, keyboard navigation, and service actions. `ui/` renders the six views
using shared layout helpers. Filters operate on the visible software list so a
management action applies to the row the user selected.

Details appear beside lists on wide terminals and replace them on smaller ones.
Service changes go through one menu and a confirmation step. Terminal cleanup runs
on normal exit and returned errors. The TUI reads recent sessions/events, rather
than all historical records, and labels loaded counts separately from totals.

## Boundaries

- Storage APIs are not a universal secret-sanitization boundary.
- Service setup/detached spawning uses scope defaults rather than forwarding a
  custom database argument.
- Default-path failure can fall back to temporary shared storage.
- Configuration files, an IPC server, recursive monitoring, and kernel collectors
  are not implemented.

See [repository source map](repository.md), [configuration](../operations/configuration.md),
and the [roadmap](../roadmap.md).
