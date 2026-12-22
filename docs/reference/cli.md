# CLI reference

[Documentation](../README.md) → CLI reference

This page describes the current source. Use `installmon --help` and
`installmon <command> --help` to check the binary you are actually running.

## Global options

| Option | Meaning |
| --- | --- |
| `--database PATH`, `-d PATH` | Use an explicit SQLite database |
| `--system` | Select system scope; root also selects it automatically |
| `--json` | Request structured output where the command supports it |
| `--tui` | Launch the TUI instead of executing a command |
| `-v`, `-vv` | Debug or trace logs; valid `RUST_LOG` takes priority |
| `--quiet`, `-q` | Disable application log setup |
| `--help`, `-h` | Show help |
| `--version`, `-V` | Show the binary's version string |

Global options can appear before or after subcommands. They do not add service
support to an older binary. See [configuration](../operations/configuration.md)
for scope, actual paths, environment variables, and service/database caveats.

## Commands

| Command | Main use | JSON behavior |
| --- | --- | --- |
| [`tui`](#installmon-tui) | Terminal interface | Interactive screen |
| [`status`](#installmon-status) | Database path, scope, counts, host summary | Structured object |
| [`capabilities`](#installmon-capabilities) | Host capability probes | Structured object |
| [`list`](#installmon-list) | Inventory and live path status | Array of inventory records with `binary_status` |
| [`software`](#installmon-software) | Missing-entry actions | Missing list, preview, or action result |
| [`scan`](#installmon-scan) | Discover executables in selected directories | Scan summary |
| [`inspect`](#installmon-inspect) | One record and any linked installation history | Object with software, status, and installations |
| [`history`](#installmon-history) | Recent installation sessions as a timeline | Session records |
| [`sessions`](#installmon-sessions) | Recent session list | Session records |
| [`events`](#installmon-events) | Observed events and filters | Event records |
| [`audit`](#installmon-audit) | Database and inventory checks | Result, metrics, and warnings |
| [`export`](#installmon-export) | Save selected records | Uses its own `--format` option |
| [`daemon`](#installmon-daemon) | Continuous foreground monitoring | No finite report; `--json` changes log formatting |
| [`service`](#installmon-service) | Background monitoring lifecycle | `status` supports JSON; other actions print text |

When JSON is supported, command data goes to stdout and logs go to stderr. JSON
shapes differ by command: an export of stored software does not add the live status
field used by `list`. See the source and tests before depending on a specific schema.

### `installmon tui`

Run `installmon`, `installmon tui`, or `installmon --tui`. Navigate using `Tab` or
`1`–`6`. See the [TUI guide](../user-guide/tui.md).

### `installmon status`

```bash
installmon status --json
```

Shows actual database path, scope, counts, and host information. The `operational`
status means the command could query its database; it is not proof that a daemon
is running or that monitoring coverage is complete.

### `installmon capabilities`

```bash
installmon capabilities --json
```

Shows OS, kernel, environment, and host capability probes. Selected collectors are
limited to implemented procfs/inotify backends. Probes and a daemon's reported runtime
state are different things. See [compatibility](compatibility.md).

### `installmon list`

```bash
installmon list
installmon list --missing --json
```

Lists stored software and checks each primary path. `binary_status` is `present`,
`missing`, `inaccessible`, or `unknown`. `--missing` selects confirmed missing paths,
including broken symlink targets. It does not delete or change records.

### `installmon software`

```bash
installmon software missing --json
installmon software forget old-tool
installmon software forget old-tool --yes
installmon software relink moved-tool /absolute/path/to/moved-tool
```

- `missing` is equivalent to `list --missing`.
- `forget <SOFTWARE>` previews removal. `--yes` confirms it.
- `relink <SOFTWARE> <PATH>` corrects a missing entry's path to an executable file.

`<SOFTWARE>` is an exact name or UUID. Ambiguous names require a UUID. Forgetting
is refused for entries with linked installations. Both mutations recheck that the
path is still missing; no files are deleted. Keeping an entry requires no action.
See [inventory workflows](../user-guide/inventory.md).

### `installmon scan`

```bash
installmon scan
installmon scan /usr/local/bin /opt/example/bin --json
```

Explicit directories replace the default discovery list. Scans are nonrecursive
and add newly named executable files. They do not reconstruct provenance, delete
missing entries, or update already matched entries' last-seen timestamps. Default
PATH selection is narrower than all of PATH; see [configuration](../operations/configuration.md#scanning-defaults).

### `installmon inspect`

```bash
installmon inspect ripgrep --json
```

Accepts a name, display name, or UUID; name/display matching is case-insensitive.
Shows the stored entry, current path status, and linked installations, artifacts,
and evidence when present. Scanned software commonly has no linked installation.
Unlike management commands, this lookup currently takes the first match.

### `installmon history`

```bash
installmon history --limit 20 --json
```

Shows recent sessions as a timeline. `--limit` / `-l` defaults to 20. Session creation
is implemented; automatic lifecycle completion and complete provenance are not.

### `installmon sessions`

```bash
installmon sessions --limit 20 --json
```

Lists recent sessions. `--limit` / `-l` defaults to 20.

### `installmon events`

```bash
installmon events --limit 50 --offset 0 --json
installmon events --type process_exec --json
```

`--limit` / `-l` defaults to 50. `--offset` defaults to 0. `--type` / `-t` filters
the event type; `--session` / `-s` filters a session UUID. File event names are not
proof of correct attribution; see [current limits](limitations.md).

### `installmon audit`

```bash
installmon audit --json
```

Checks SQLite integrity, recorded path existence, and up to 100 recent sessions.
Missing paths and unverifiable paths are counted separately. It does not compare
binary hashes or establish software authenticity. Findings can still produce a
successful process exit; automation should inspect `audit_passed` and warnings.

### `installmon export`

```bash
installmon export --entity software --format json --out software.json
installmon export --entity events --format jsonl --out events.jsonl
```

`--entity` / `-e` defaults to `all`. `--format` / `-f` defaults to `json`. `--out` / `-o`
writes to a file instead of stdout and overwrites an existing destination.
Record limits, incomplete argument validation, and combined JSON behavior are
listed in [stored data](../operations/data.md#exports-are-reports). An export is not
a full backup.

### `installmon daemon`

```bash
installmon daemon
installmon --database /absolute/path/trial.db daemon
```

Runs until stopped with `Ctrl+C` or a termination signal. It uses fixed procfs/inotify
collection defaults. Starting the TUI or performing a scan does not start this loop.

### `installmon service`

Without an action, shows status. Actions are `status`, `setup` (`install` alias),
`start`, `stop`, `restart`, `enable`, `disable`, and `uninstall`.

```bash
installmon service status --json
installmon service setup
sudo installmon --system service setup
```

Setup modifies service state and may enable automatic startup. Use the scope you
intend to monitor. See [background monitoring](../operations/services.md) before
using custom database paths, standalone mode, or removing a unit.
