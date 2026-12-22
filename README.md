# InstallMon

InstallMon keeps a local inventory of Linux executables and records some software
installation activity. It has a command-line interface and a terminal interface
(TUI). Records are stored in SQLite on your machine.

This is an early project. It can show that an executable was discovered or that an
installer command was observed. It does **not yet reliably prove which command
installed each file**. See [current limits](docs/reference/limitations.md).

## Start here

From this checkout, with Linux and Rust 1.89 or newer:

```bash
cargo run --locked --bin installmon -- scan
cargo run --locked --bin installmon -- tui
```

These commands use your normal inventory database. For an isolated trial:

```bash
cargo run --locked --bin installmon -- --database /tmp/installmon-demo.db scan
cargo run --locked --bin installmon -- --database /tmp/installmon-demo.db tui
```

Scanning adds existing executables to the inventory. Continuous monitoring starts
only when you run the daemon or set up its service.

To build and install this checkout in one step:

```bash
./install.sh --source --user --yes
```

Use `--system` for `/usr/local/bin`, or add `--service` to enable monitoring.
The root installer also supports releases, local binaries, updates, and scoped
removal. See the [installation guide](docs/getting-started/installation.md).

For first use, follow the [quick start](docs/getting-started/quickstart.md).
An older installed binary may have fewer commands than this checkout, even if both
report version `0.1.0`. Check `installmon --help` when a command is missing.

## What works today

| Task | How |
| --- | --- |
| Find existing executables | `installmon scan` or scan specific directories |
| Browse and search inventory | `installmon tui`, then Software (`2`) |
| Review missing paths | `installmon list --missing` |
| Keep, relink, or forget a stale entry | Software → `m`, or `installmon software --help` |
| Inspect recorded activity | Sessions and Events in the TUI, or the CLI |
| Check the database and missing binaries | `installmon audit` |
| Observe installer processes and selected directories | `installmon daemon` |
| Manage background monitoring | Service (`6`) → `Enter`, or `installmon service` |

The daemon uses `/proc` polling and inotify. eBPF, Linux Audit, and fanotify event
collectors are planned. Kernel capability probes do not activate those collectors.
The [roadmap](docs/roadmap.md) gives the implementation order and completion criteria.

## Terminal interface

There are six views: Overview, Software, Sessions, Events, Health, and Service.
The numbered sidebar stays in place, each category has its own color, and the
command panel explains the current actions. [See the preview and key guide](docs/user-guide/tui.md).

- `Tab` or `1`–`6`: choose a view.
- `/`: search inventory from any category. In Software, `f` filters, `s` scans, `m` manages.
- `g` / `G`: jump to the first / last entry or action.
- `Enter`: open details; `Esc`: return. Details scroll with `PgUp` / `PgDn`.
- In Service: select an action and press `Enter` to review it; `v` shows runtime details.
  Changes require confirmation.
- `?`: help for the current view. `q`: quit.

An 80 × 24 terminal is supported. See the [TUI guide](docs/user-guide/tui.md).

## Configuration

There is no configuration file yet. Command flags select the database and scope;
environment variables control standard data locations and logging. Watch roots and
the polling interval are fixed in the daemon.

Start with **user scope**: run without `sudo` or `--system`. Running as root
selects system scope automatically. Always check `installmon status --json` for
the actual database path. See [configuration](docs/operations/configuration.md).

## Repository layout

```text
installmon/
├── crates/
│   ├── core/       Event types, provenance models, argument redaction
│   ├── platform/   Linux detection, paths, background service management
│   ├── database/   SQLite schema and data access
│   ├── cli/        Command options, command handlers, monitoring daemon
│   └── tui/        Application state, input handling, screen rendering
├── docs/
│   ├── getting-started/  First run and installation
│   ├── user-guide/       Inventory and terminal workflows
│   ├── operations/       Settings, services, backups, troubleshooting
│   ├── reference/        Commands, storage, compatibility, limits
│   └── development/      Source map, architecture, contribution workflow
├── scripts/        Checks and release packaging
├── install.sh      Interactive release installer
├── Cargo.toml      Workspace settings
├── Cargo.lock      Exact dependency versions
├── COMMIT.md       Commit rules
└── CONTRIBUTING.md Contributor entry point
```

## Development

```bash
./scripts/check.sh
```

This checks local documentation links, shell syntax, installer consistency, Rust
formatting, Clippy, tests, the release build, and basic CLI behavior against a
temporary database. See the [development guide](docs/development/contributing.md)
and [source map](docs/development/repository.md).

[Documentation index](docs/README.md) · [Roadmap](docs/roadmap.md) · [Commit rules](COMMIT.md)

Licensed under [GPL-3.0-only](LICENSE).
