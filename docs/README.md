# InstallMon documentation

These guides describe the current checkout. A published release or an older
installed binary may not include every command. Start with `installmon --help`.

## First use

1. [Quick start](getting-started/quickstart.md): run a local build and see your inventory.
2. [Installation](getting-started/installation.md): choose a checkout build or release download, then user or system scope.
3. [TUI guide](user-guide/tui.md): navigate screens, search, and use action menus.
4. [Inventory guide](user-guide/inventory.md): understand scans and handle missing files.

## Running InstallMon

| Guide | What it explains |
| --- | --- |
| [Configuration](operations/configuration.md) | Scope, paths, environment variables, fixed defaults |
| [Background monitoring](operations/services.md) | Foreground daemon, systemd, standalone mode |
| [Backups and stored data](operations/data.md) | Database backup, exports, retention limits |
| [Troubleshooting](operations/troubleshooting.md) | Missing commands, missing files, service and display problems |

## Reference

| Guide | What it explains |
| --- | --- |
| [CLI commands](reference/cli.md) | Flags, subcommands, and examples |
| [Current limits](reference/limitations.md) | Incomplete behavior and how to interpret the results |
| [Compatibility](reference/compatibility.md) | Build targets, runtime requirements, tested coverage |
| [Database](reference/database.md) | Tables, relationships, migrations, and SQLite settings |
| [Privacy and redaction](reference/security.md) | What is filtered and what can still be sensitive |

## Development

- [Development workflow](development/contributing.md)
- [Source map and repository rules](development/repository.md)
- [Architecture](development/architecture.md)
- [Commit rules](../COMMIT.md)
- [Roadmap](roadmap.md)
- [v0.2.0 release notes](releases/v0.2.0.md)

Documentation is grouped by the task, rather than by an internal component name.
Use one guide as the main reference for each subject and link to it from others.
Run `python3 scripts/check-docs.py` after moving or renaming pages.
