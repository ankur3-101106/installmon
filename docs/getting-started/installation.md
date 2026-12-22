# Installation and updates

[Documentation](../README.md) → Installation

Use the root `install.sh` for installation, updates, and removal. It selects your
user directory by default when run normally. Use `--system` for a shared binary.
Run it as your regular user; it asks sudo only when system writes are needed.

## Choose an installation source

Run `./install.sh` for numbered menus: action, installation source, then scope.
These menus describe the current checkout. Installers bundled with earlier releases
may show different prompts; use the current root script for this flow.

The installer checks the current directory, its Git checkout, and the installer's
own directory for an InstallMon checkout. A generic Cargo project does not count.

When a checkout is available, the source menu offers:

```text
1) Build from checkout (optimized release)
2) Download GitHub release (detected architecture)
3) Cancel
```

The build uses the checkout as it is, with locked dependencies. The release option
downloads the latest published binary for the detected x86_64 or ARM64 architecture
and selects a compatible GNU/musl asset. It does not require a local Rust toolchain.

Outside a checkout, the menu offers only the release download and Cancel. If there
is no published binary for the architecture, a checkout can still offer a source
build. Cancellation happens before builds, downloads, or installation changes.

Explicit `--source`, `--release`, `--version`, or `--binary` options skip the source
menu. With `--yes` and no source option, a detected checkout builds locally;
otherwise the installer downloads a release.

## From this checkout

```bash
./install.sh --source --user --yes
```

This builds the current checkout with locked dependencies, checks the executable,
and installs it to `~/.local/bin/installmon`. It does not pull Git changes or use an
older published release. Requirements: Linux, Rust 1.89 or newer, Cargo, Python 3,
and a C compiler for bundled SQLite. SQLite's command-line program is not required.

For all users:

```bash
./install.sh --source --system --yes
```

Without flags, choose an action with `1` Install, `2` Update, `3` Uninstall, or
`4` Exit. Install and Update then show the source menu described above, followed
by scope: `1` User or `2` System. Uninstall skips source selection and asks which
scope to remove. Confirmations accept `y`/`n` or `yes`/`no`, ignoring letter case.
Press Enter to use the displayed default; invalid input asks again. The source
menu defaults to a local build when a checkout is available.

`scripts/install.sh` forwards to this installer; there is no second copy of the
installation logic.

## From a published release

Download the installer so you can inspect it, then run it:

```bash
curl -fsSL https://raw.githubusercontent.com/ankur3-101106/installmon/main/install.sh -o /tmp/installmon-install.sh
bash /tmp/installmon-install.sh
```

For a release download without questions:

```bash
bash /tmp/installmon-install.sh --release --user --yes
```

Outside a checkout, choose `1` to download the release or `2` to cancel. With
`--yes`, release mode is selected automatically. Release installation needs Bash,
`curl`, `tar`, and `sha256sum`; it does not require Rust or Python. The installer
selects the CPU architecture, tries GNU then static musl on a glibc host, and uses
musl on a musl host. It prefers a standalone executable before an archive for each
libc variant. Older standalone asset names are also supported.

The release **must** include `SHA256SUMS` with an exact entry for the selected
asset. Missing, malformed, duplicate, or mismatched checksums cause failure before
the installed binary is replaced. The script then checks that the binary runs.
Checksums provide integrity relative to the manifest, not independent publisher
identity; see [security](../reference/security.md).

Pin a version to avoid querying the latest-release API:

```bash
bash /tmp/installmon-install.sh --release --version v0.2.0 --user --yes
```

Published releases may have fewer commands than the current checkout. In particular,
an old release may lack the current TUI or service support. Use `--source` from a
checkout when you want the code you are developing.

## Standalone binaries: no extraction needed

The `v0.2.0` release also provides executables without `.tar.gz` or `.zip` extensions.
Choose the matching CPU and libc variant:

| Linux target | Standalone executable |
| --- | --- |
| x86_64 GNU | [Download](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-x86_64-unknown-linux-gnu) |
| x86_64 musl (static) | [Download](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-x86_64-unknown-linux-musl) |
| ARM64 GNU | [Download](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-aarch64-unknown-linux-gnu) |
| ARM64 musl (static) | [Download](https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-aarch64-unknown-linux-musl) |

For example, download, verify, and run the x86_64 static binary:

```bash
curl -fL https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/installmon-v0.2.0-x86_64-unknown-linux-musl -o installmon-v0.2.0-x86_64-unknown-linux-musl
curl -fL https://github.com/ankur3-101106/installmon/releases/download/v0.2.0/SHA256SUMS -o SHA256SUMS
sha256sum --ignore-missing --check SHA256SUMS
chmod +x installmon-v0.2.0-x86_64-unknown-linux-musl
./installmon-v0.2.0-x86_64-unknown-linux-musl --version
./installmon-v0.2.0-x86_64-unknown-linux-musl tui
```

`--ignore-missing` checks the file you downloaded while skipping the other release
assets. Stop if verification fails. Downloads need `chmod +x` before execution.
You can run the binary from its current path, or use the current installer to
install it atomically:

```bash
./install.sh --binary ./installmon-v0.2.0-x86_64-unknown-linux-musl --user --yes
```

The release installer prefers the standalone binary for each libc variant, then
tries the corresponding archive. Installers bundled with earlier releases can
still use the archives. Both formats remain covered by `SHA256SUMS`.

## Existing local binary or extracted archive

To install an already built binary without rebuilding or downloading:

```bash
./install.sh --binary ./target/release/installmon --user --yes
```

Release archives include their installer. After verifying and extracting an archive,
run `bash install.sh --binary ./installmon --user --yes` from its directory. An
explicit local binary is trusted as supplied by you; the script checks execution
but does not have a published manifest for that local file.

## Options

| Option | Purpose |
| --- | --- |
| `install` / `update` | Same install flow; update replaces the chosen binary |
| `--source` / `--release` / `--binary PATH` | Select one source |
| `--version TAG` | Pin a release; implies `--release` |
| `--user` | Use `~/.local/bin`; run without sudo |
| `--system` | Use `/usr/local/bin`; elevate only the required operations |
| `--bin-dir /absolute/directory` | Change the binary directory |
| `--service` | Set up/start monitoring, or restart a reported running daemon |
| `--launch` | Open the TUI afterward; requires an interactive terminal |
| `--yes` | Skip questions; required when no terminal is available |
| `--help` | Show usage without installing, building, or querying a release |

Source, release, and local-binary modes are mutually exclusive. Root defaults to
system scope; user installation as root is refused. Interactive questions use the
terminal rather than consuming a piped script. `NON_INTERACTIVE=true` and `CI`
disable prompts but do not substitute for `--yes`.

Updates stage the executable in a private directory on the destination filesystem,
then rename it into place. Build, download, checksum, and execution failures leave
the old binary in place. Temporary work is cleaned up. `TMPDIR` can select another
working directory; it must permit execution for downloaded-binary checks.

## Optional monitoring

Monitoring is off by default during installation:

```bash
./install.sh --source --user --service --yes
```

`--system --service` configures system-scope monitoring. Without `--service`, a
system-wide binary installation does not make your later commands use system scope.
If the selected binary lacks service support, installation with `--service` fails
before replacement. If setup/restart fails after replacement, the installer returns
an error and states that the binary was installed. It does not claim monitoring is
working. See [background monitoring](../operations/services.md).

## Verify the selected copy

```bash
command -v installmon
installmon --help
installmon status --json
```

The installer reports when PATH selects another copy. It prints the exact installed
path and does not edit your shell startup files. Add the chosen directory to PATH,
or run that path directly.

## Update an installation

```bash
./install.sh update
```

Choose the installation source and the same scope used for the existing binary.
Use the same `--bin-dir` for a custom location. A source update builds the files
currently in the checkout; it does not pull Git changes. A release update downloads
the latest published version unless you supply `--version`.

To skip prompts, select the source and scope explicitly:

```bash
./install.sh update --source --user --yes
# Or update from the latest GitHub release:
./install.sh update --release --user --yes
```

Add `--service` if you want monitoring configured or a reported running daemon
restarted after replacement. Without it, replacing the binary does not restart
background monitoring.

## Remove one installation

In the interactive action menu, choose `3` Uninstall, select a scope, then confirm.
Removal defaults to No. For removal without prompts:

```bash
./install.sh uninstall --user --yes
# Or remove the system installation and system-scope service:
./install.sh uninstall --system --yes
```

Supply the same `--bin-dir` when removing a custom installation. Removal addresses
the selected scope's service and chosen binary path. It keeps databases, history,
and other binary copies. It does not use `killall`, delete `/usr/bin/installmon`, or
purge data. There is one built-in service per scope, not one per binary copy.

The service implementation still has [lifecycle limits](../reference/limitations.md).
Inspect status/logs when diagnosing a failed stop; the installer cannot make the
underlying service helper a complete process supervisor.

## Manual Cargo installation

You can still use `cargo install --locked --path crates/cli` from the repository
root. That normally installs into `~/.cargo/bin`; it is a separate binary location
from the shell installer's default. Use Cargo's uninstall command for that copy.
