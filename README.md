<div align="center">

# InstallMon

**Your Linux software inventory, in one terminal.**

[![CI](https://github.com/ankur3-101106/installmon/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ankur3-101106/installmon/actions/workflows/ci.yml)
[![Linux](https://img.shields.io/badge/platform-Linux-1793D1?logo=linux&logoColor=white)](docs/reference/compatibility.md)
[![Rust](https://img.shields.io/badge/Rust-1.89%2B-DEA584?logo=rust&logoColor=white)](docs/development/contributing.md)
[![License](https://img.shields.io/badge/license-GPL--3.0--only-blue)](LICENSE)

[Install](#installation) · [Download binaries](#standalone-binaries) · [Documentation](docs/README.md) · [Roadmap](docs/roadmap.md)

</div>

InstallMon discovers Linux executables, keeps their inventory in a local SQLite
database, and records software activity through a CLI and terminal interface.
Browse what is present, investigate missing files, and review recorded events.

![InstallMon terminal interface showing software inventory](docs/user-guide/images/tui-software.png)

*Software view with sample records. [Explore the TUI and shortcuts →](docs/user-guide/tui.md)*

> [!NOTE]
> InstallMon is an early project. Discovery and activity records do not yet reliably
> prove which command installed each file. [See current limits.](docs/reference/limitations.md)

## What you can do

| Task | Start here |
| --- | --- |
| Discover executables | `installmon scan` |
| Browse and search inventory | `installmon tui` → Software (`2`) |
| Find missing files | `installmon list --missing` |
| Keep, relink, or forget a stale entry | Software → `m`, or `installmon software --help` |
| Review activity | Sessions (`3`) and Events (`4`) |
| Check inventory health | `installmon audit` |
| Run continuous monitoring | `installmon daemon`, or Service (`6`) |

The daemon uses `/proc` polling and inotify. eBPF, Linux Audit, and fanotify collectors
are planned; capability probes do not activate them. Follow the [roadmap](docs/roadmap.md)
for proposed work and completion criteria.

## Installation

### Use the numbered installer

Download the script to inspect it, then run:

```bash
curl -fsSL https://raw.githubusercontent.com/ankur3-101106/installmon/main/install.sh -o /tmp/installmon-install.sh
bash /tmp/installmon-install.sh
```

Already in this checkout? Run `./install.sh` instead.

1. **Action:** install, update, uninstall, or exit.
2. **Source:** build the detected checkout or download a GitHub release for your CPU.
3. **Scope:** your user (`~/.local/bin`) or system (`/usr/local/bin`).
4. **Confirm:** answer `y`/`n` or `yes`/`no`; Enter accepts the displayed default.

The build choice appears when an InstallMon checkout is available. Otherwise,
the installer offers a release download. Uninstall skips source selection.
Background monitoring is opt-in and defaults to off.

For installation without questions, run from a checkout:

```bash
./install.sh --source --user --yes   # Build the current checkout
./install.sh --release --user --yes  # Download a published executable
```

Source builds need Linux, Rust **1.89+**, Cargo, Python 3, and a C compiler.
Release downloads need Bash, `curl`, `tar`, and `sha256sum`, with no Rust toolchain.
Use `--system` for a shared binary; add `--service` to configure or restart monitoring.

[Installation, updates, and removal →](docs/getting-started/installation.md)

### Standalone binaries

Download an executable directly from **v0.2.0**. No archive extraction is needed.

| Architecture | GNU / glibc | Static musl |
| --- | --- | --- |
| **x86_64** | [Download binary](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-x86_64-unknown-linux-gnu) | [Download binary](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-x86_64-unknown-linux-musl) |
| **ARM64** | [Download binary](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-aarch64-unknown-linux-gnu) | [Download binary](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-aarch64-unknown-linux-musl) |

Verify the download against [SHA256SUMS](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/SHA256SUMS),
then run `chmod +x <filename>`. GNU builds need a compatible glibc; musl builds are
static. [Download, verify, and run step by step →](docs/getting-started/installation.md#standalone-binaries-no-extraction-needed)

The current installer has newer menus than the script bundled with `v0.2.0`.
Published executables may have fewer commands than the checkout; check
`installmon --version` and `installmon --help`.

## First run

```bash
installmon scan
installmon tui
```

These commands use your normal inventory. A scan records that an executable was
found; it does not reconstruct past installations or start background monitoring.

<details>
<summary><strong>Try the checkout without installing</strong></summary>

Use a separate database for an isolated trial:

```bash
cargo run --locked --bin installmon -- --database /tmp/installmon-demo.db scan
cargo run --locked --bin installmon -- --database /tmp/installmon-demo.db tui
```

Keep the same database path across commands. `/tmp` is temporary; use a path in your
home directory for records you want to keep.

</details>

## Terminal shortcuts

Six views keep inventory, activity, health, and service actions together:
**Overview · Software · Sessions · Events · Health · Service**.

| Key | Action |
| --- | --- |
| `1`–`6` / `Tab` | Choose a view |
| `/` | Search inventory from any view |
| `Enter` / `Esc` | Open details or review an action / return |
| `g` / `G` | Jump to the first / last entry |
| `PgUp` / `PgDn` | Scroll details |
| `?` / `q` | Help / quit |

In Software, use `f` to filter missing entries, `s` to scan, and `m` to manage the
selected entry. In Service, select an action and press `Enter` to review it;
changes require confirmation. An **80 × 24** terminal is supported.

[Full TUI guide →](docs/user-guide/tui.md)

## Configuration

Start in **user scope**, without `sudo` or `--system`. Running as root selects system
scope. Use `installmon status --json` to check the actual database path.

There is no configuration file yet. Flags select the database and scope; environment
variables control standard data locations and logging. Watch roots and polling
intervals are fixed in the daemon.

[Configuration and paths →](docs/operations/configuration.md)

## Documentation

| Guide | What it covers |
| --- | --- |
| [Quick start](docs/getting-started/quickstart.md) | Installation and a first inventory scan |
| [Inventory](docs/user-guide/inventory.md) | Missing files, relinking, and preserved history |
| [Background monitoring](docs/operations/services.md) | Foreground, user, system, and standalone daemons |
| [CLI reference](docs/reference/cli.md) | Commands, flags, and examples |
| [Troubleshooting](docs/operations/troubleshooting.md) | Installation, scope, service, and database problems |
| [Limits and privacy](docs/reference/limitations.md) | Incomplete behavior; see also [redaction](docs/reference/security.md) |
| [Roadmap](docs/roadmap.md) | Priorities and completion criteria |

[Browse all documentation →](docs/README.md)

## Development

```bash
./scripts/check.sh
```

Checks cover documentation, shell syntax, installer fixtures, formatting, Clippy,
Rust tests, release compilation, and CLI smoke tests using a temporary database.
See the [development guide](docs/development/contributing.md) and [commit rules](COMMIT.md).

<details>
<summary><strong>Repository layout</strong></summary>

```text
installmon/
├── crates/
│   ├── core/       Event types, provenance models, argument redaction
│   ├── platform/   Linux detection, paths, service management
│   ├── database/   SQLite schema and data access
│   ├── cli/        Commands and monitoring daemon
│   └── tui/        Application state, input, screen rendering
├── docs/           Guides, references, and roadmap
├── scripts/        Checks, installer fixtures, and release packaging
├── install.sh      Source/release installer with numbered menus
├── Cargo.toml      Workspace settings
├── Cargo.lock      Exact dependency versions
├── COMMIT.md       Commit rules
└── CONTRIBUTING.md Contributor entry point
```

[Source map and repository rules →](docs/development/repository.md)

</details>

---

Licensed under [GPL-3.0-only](LICENSE).
