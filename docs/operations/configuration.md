# Configuration

[Documentation](../README.md) → Configuration

InstallMon does not read a TOML, YAML, or JSON settings file yet. Creating a file
under `/etc/installmon` or `~/.config/installmon` will not change its behavior.
Settings currently come from command flags, environment variables, and fixed code
defaults.

## Database and scope

| Setting | Current behavior |
| --- | --- |
| No scope flag, normal user | User scope |
| `--system` | System scope; writing system locations usually needs root |
| Running as root | System scope automatically, including without `--system` |
| `--database /path/file.db` | Overrides the database path for the command being run; does not change scope |
| User data directory | `$XDG_DATA_HOME/installmon`, otherwise `$HOME/.local/share/installmon` |
| System data directory | `/var/lib/installmon` |
| Default database filename | `installmon.db` |

An explicit `--database` takes priority over the default data directory. Relative
paths are relative to the current directory. Parent directories are created when
possible. If an explicit path cannot be opened, the command returns an error.

When opening a **default** path fails, the current implementation tries
`/tmp/installmon/installmon.db` and logs a warning. That fallback is temporary and
is not a separate private directory for each user. Check the actual path:

```bash
installmon status --json
```

For persistent data, choose a writable path in your own directory. Example:

```bash
installmon --database "$HOME/.local/share/installmon/work.db" scan
installmon --database "$HOME/.local/share/installmon/work.db" tui
```

User and system databases are separate. A system-wide binary can still run in user
scope. Scope chooses storage and default watch roots; it is not a strict UID filter
or a security boundary for readable `/proc` information.

## Service files and logs

| File | User scope | System scope |
| --- | --- | --- |
| Service unit | `$HOME/.config/systemd/user/installmon.service` | `/etc/systemd/system/installmon.service` |
| Heartbeat | `<data directory>/daemon.json` | `<data directory>/daemon.json` |
| Standalone log | `<data directory>/daemon.log` | `<data directory>/daemon.log` |

The user unit path currently uses `HOME`, not `XDG_CONFIG_HOME`. The standalone
daemon writes stdout and stderr to `daemon.log`; systemd output goes to the journal.
Service commands use scope-based heartbeat/log paths even with `--database`.

**Important:** generated service units and detached daemon launches do not inherit
an explicit `--database` argument. To monitor with a custom database, run
`installmon --database /absolute/path/file.db daemon` in the foreground or configure
a service unit explicitly. The built-in setup uses the scope's default database.
Environment variables in your shell may also differ from those in a user service.

## Logging

| Setting | Effect |
| --- | --- |
| Default | Informational logs on stderr |
| `-v` | Debug logs |
| `-vv` | Trace logs |
| `RUST_LOG` | Overrides the default verbosity filter when valid |
| `--quiet` | Disables application log setup |
| `--json` | Structured command output on stdout; structured logs on stderr |
| `NO_COLOR` | When set, disables TUI colors while retaining text labels and selection markers |

Example: `RUST_LOG=debug installmon status`. Treat debug output as potentially
sensitive. See [privacy](../reference/security.md).

## Scanning defaults

A default scan selects PATH entries under `/usr/local` or containing `.local` or
`.cargo`. If none qualify, it tries `/usr/local/bin`, `~/.local/bin`, and
`~/.cargo/bin`. It does not scan every directory in PATH.

Use explicit directories when needed:

```bash
installmon scan /usr/bin /opt/example/bin
```

Scans are nonrecursive. They add newly named executable files; they do not remove
old entries or reconstruct installation history. Name-based matching currently
means two executables with the same basename can be treated as one entry.

## Monitoring defaults

The daemon polls `/proc` roughly every **800 ms** and updates its heartbeat roughly
every **2 seconds**. Both intervals are fixed. It watches only roots that exist at
startup, without recursion:

| Scope | Candidate watch roots |
| --- | --- |
| User | `~/.local/bin`, `~/.cargo/bin`, `~/.local/share`, `~/.config`, `/usr/local/bin` |
| System | `/usr/local/bin`, `/usr/bin`, `/opt`, `/etc`, `/usr/local/lib` |

Watch exclusions, recursive watching, polling intervals, collector selection, and
automatic retention are not configurable yet. See the [roadmap](../roadmap.md).
Configuration/runtime/socket path helpers exist in the platform crate, but no
configuration loader or IPC server is implemented.
