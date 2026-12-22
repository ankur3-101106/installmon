# Troubleshooting

[Documentation](../README.md) → Troubleshooting

## A new command is not recognized

You may be running an older installed binary rather than the current checkout.
Both may report `0.1.0`. Check the path and supported commands:

```bash
command -v installmon
installmon --help
./target/release/installmon --help
```

Build and install using the [installation guide](../getting-started/installation.md).
For a local test, use `cargo run --locked --bin installmon -- tui`.

## Files are gone but inventory entries remain

That is historical inventory. Run `installmon list --missing`, then choose keep,
relink, or forget. Forgetting previews by default and requires `--yes` to change
records. See [inventory](../user-guide/inventory.md).

An `inaccessible` path is not a confirmed missing path. Resolve permissions or the
filesystem problem before trying to remove its entry.

## My inventory looks empty in another terminal

Compare `installmon status --json` in both terminals. Look at scope and actual
database path. `sudo`, `--system`, `--database`, `HOME`, and `XDG_DATA_HOME` can
select different storage. A failed default open can fall back to `/tmp`.
See [configuration](configuration.md).

## Scanning did not populate Sessions or Events

A scan adds executables to the inventory. It does not observe installation activity
or reconstruct the past. Sessions and events come from monitoring while it runs.
Even then, process/session/file linkage is incomplete.

## The daemon missed a command or file change

Processes can start and finish between the roughly 800 ms polling passes. Only
recognized installer commands create sessions. Watches are nonrecursive and are
added only for roots present at daemon startup. Filesystem event types and actor
identity also have known inaccuracies. See [current limits](../reference/limitations.md).

Use `installmon scan /actual/directory` for direct inventory discovery. A scan does
not fix missing historical observations.

## The terminal looks crowded

Use at least 72 × 20; 80 × 24 is supported. Press `Enter` for details, `Esc` for the
list, and `PgUp` / `PgDn` to scroll details. In Software, `/` searches and `f` filters
missing entries. `?` shows only the relevant keys.

Check that your terminal reports its real type through `TERM`. Do not set a terminal
type your emulator does not support. Resize to force a redraw. The current TUI
restores terminal state on normal exit and returned errors. If a killed process
left your shell in a broken state, run `reset` from that terminal.

## A service fails to start or stops after logout

Use `installmon service status` and inspect the matching journal or standalone log.
A systemctl executable inside a container does not mean a systemd manager is running.
An active system manager also does not guarantee the user manager is reachable.
For logout behavior, check the user manager's lingering policy.
See [background monitoring](services.md).

## Database permissions or locks

Check the actual path before changing permissions. Use your user database without
`sudo`, or an explicit writable database. For system storage, use the intended
system privileges. Do not make the database world-writable.

SQLite waits up to five seconds for contention. Close the specific process holding
a long transaction or stop the matching service; avoid killing every process named
`installmon`. After resolving the problem, run `installmon audit`. If damage is
reported, keep the original file and work from a backup.

## Can I trust a clean audit?

A clean report means the implemented checks found no problems in the checked
snapshot. It does not verify publisher identity, file hashes, complete installation
history, or every historical session. Sensitive information may also exist outside
the sanitizer's recognized patterns. See [privacy](../reference/security.md).
