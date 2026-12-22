# Terminal User Interface

[InstallMon](../../README.md) > [Documentation](../README.md) > Terminal UI

The TUI uses one navigation bar, a main workspace, and three footer lines for
current actions, global shortcuts, and the latest result. Actions belong to the
screen that owns them: inventory work is in Software; daemon control is in Service.

## Start locally

```bash
cargo run --bin installmon -- tui
```

For an installed binary, run `installmon` or `installmon tui`. Select a database
with `--database /path/to/installmon.db`; use `--system` for system scope. The header
shows the selected scope, including when a database path is supplied explicitly.

The minimum terminal size is **72 × 20**; **80 × 24** is supported. Below the minimum,
the TUI shows resize guidance. Wider terminals have more space for paths and details.

## Navigation

| Key | Action |
| --- | --- |
| `Tab` / `Shift+Tab`, or `←` / `→` | Next / previous view |
| `1`–`6` | Open a view directly |
| `r` | Refresh inventory, recent activity, health findings, and service status |
| `?` | Show help for the current view |
| `q` | Quit; inside a menu, close or go back first |
| `Ctrl+C` | Quit from any screen, menu, or text input |
| `Esc` | Close details or go back from a menu |

Data refresh is explicit. Status messages expire after 15 seconds. Paths shown in
inventory are checked against the filesystem when displayed; Health findings are
from the most recent refresh. Terminal state is restored on normal exit and error.

## 1. Overview

A compact summary shows total inventory, missing paths, total sessions, and total
events. A suggested next step points to scanning, missing-entry management, or
inspection. Monitoring status and the daemon's reported collectors are separate
from host capability probes. Detailed service information belongs in Service.

Use `j` / `k` or `PgUp` / `PgDn` to scroll if the overview exceeds the viewport.

## 2. Software

The main table shows name, scope, current path status, and the recorded path.
Statuses are `present`, `missing`, `inaccessible`, or `unknown`. A broken symlink's
missing target counts as missing; an inaccessible path does not.

| Key | Action |
| --- | --- |
| `j` / `k`, or `↓` / `↑` | Select the next / previous entry |
| `PgDown` / `PgUp` | Page through entries |
| `Home` / `End` | Select the first / last entry |
| `/` | Search names and paths as you type; `Enter` applies, `Esc` restores the previous query |
| `f` | Switch between all entries and confirmed missing entries |
| `s` | Scan for new executables; historical entries are kept |
| `Enter` | Open or close the selected entry's details |
| `m` | Manage the selected entry |

Search and the missing filter combine. Selection, details, and actions refer to
the filtered list. `q`, digits, and other characters are text while editing a query.

The management menu offers:

- `k` / `Esc`: keep the entry and its history.
- `r`: recheck the path.
- `l`: relink a missing entry to an existing executable. Enter a literal path and
  press `Enter`; use an absolute path instead of `~` or shell variables.
- `d`: request forgetting a missing inventory record. Press `y` to confirm, or
  `n` / `Esc` to go back. Entries with linked installations are protected.

Relinking retains identity and linked history and records the previous path in
metadata. Forgetting removes only the database inventory entry. It does not delete
files. Both actions reject paths that are no longer confirmed missing.

## 3. Sessions and 4. Events

These views show the latest **100** records, with loaded and total counts stated
in the title. Use the same selection, paging, and detail keys as Software.

Session rows show time, status, scope, and command. Details show classification,
confidence, linked artifacts, and evidence. Event rows show time, event type, PID,
and path. Details show process information, collection source, arguments, and
metadata. Empty screens explain how records are collected; scanning alone does
not create session or event history.

## Reading details

`Enter` opens details beside the list when the workspace is at least **110 columns**
wide. In smaller terminals, details occupy the workspace so fields remain readable.
`Esc` returns to the list. `j` / `k` continues selecting records; `PgUp` / `PgDn`
scrolls the detail text. Long paths and metadata wrap rather than disappear offscreen.

## 5. Health

Health groups database integrity, inventory findings, and suggested actions in one
scrollable report. Use `j` / `k`, `PgUp` / `PgDn`, and `Home` / `End` to read it;
press `r` to recheck. A clean snapshot does not establish binary hash integrity or
software authenticity. Session checks cover the latest 100 sessions.

For missing files, open Software (`2`), press `f`, select an entry, and press `m`.

## 6. Service

Service contains monitoring status, selected scope, startup state, PID, uptime,
paths, and the latest daemon report. Scroll with `j` / `k` or `PgUp` / `PgDn`.

Press `Enter` or `m` to open the single action menu:

1. Set up and start monitoring.
2. Start or stop monitoring, according to its reported state.
3. Restart monitoring.
4. Enable or disable automatic startup.
5. Start a standalone daemon (advanced).
6. Remove service setup while keeping the inventory database.

Choose with `j` / `k` or arrows, then press `Enter`. Every service action requires
`y` to confirm; `n` / `Esc` goes back. The former global `I`, `S`, and `R` shortcuts
are removed. Setup and standalone launch are refused when monitoring is already
reported running. Native systemd support and standalone behavior remain as described
in the [installation guide](../getting-started/installation.md).

## Related documentation

- [CLI reference](../reference/cli.md)
- [Installation and service setup](../getting-started/installation.md)
- [Current capabilities and roadmap](../roadmap.md)
