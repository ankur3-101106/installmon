# Installation

[Documentation](../README.md) → Installation

Choose one installation method. A user installation is usually enough. A system
installation makes the binary available to everyone but does not start monitoring.

## Build from this checkout

Requirements: Linux, Rust 1.89 or newer, Cargo, and a C compiler. SQLite is built
with the application; the SQLite command-line program is not required to run it.

```bash
cargo build --workspace --release --locked
./target/release/installmon --version
./target/release/installmon software --help
```

Install for your user:

```bash
mkdir -p "$HOME/.local/bin"
install -m 0755 target/release/installmon "$HOME/.local/bin/installmon"
```

Make sure `~/.local/bin` is in your `PATH`. Alternatively, install for all users:

```bash
sudo install -m 0755 target/release/installmon /usr/local/bin/installmon
```

`sudo` may ask for your password. Enter it in your terminal. Check which binary
will run, especially if you have more than one copy:

```bash
command -v installmon
installmon --help
installmon software --help
```

You can also install the CLI through Cargo from the repository root:

```bash
cargo install --locked --path crates/cli
```

That normally installs into `~/.cargo/bin`.

## Interactive release installer

The root installer downloads a published GitHub release. You can inspect the script
before running it:

```bash
curl -fsSL https://raw.githubusercontent.com/ankur3-101106/installmon/main/install.sh -o /tmp/installmon-install.sh
bash /tmp/installmon-install.sh
```

The menu supports installation/update and removal. It detects architecture and libc,
tries a GNU binary on glibc hosts with a musl fallback, and tests binary execution.
It offers user or system installation and optional background service setup.

When a checksum is available and matches an asset entry, the installer checks it.
Missing checksum metadata can be skipped by the current script, so verification is
not guaranteed for every release. See [privacy and security](../reference/security.md).
An older release may not include the daemon, service commands, or current TUI.

Both `install.sh` and `scripts/install.sh` currently contain the same installer.
Automated checks reject differences. The root path is the documented download URL.

## After installation

```bash
installmon status --json
installmon scan
installmon tui
```

Set up a daemon separately using the [service guide](../operations/services.md).

## Remove an installation

Stop and remove the matching service first, if you set one up:

```bash
installmon service uninstall
```

For a system service, use `sudo installmon --system service uninstall`. Check its
status afterward; some stop/uninstall errors are still suppressed by the service
implementation. Then remove the specific installed binary you chose:

```bash
rm "$HOME/.local/bin/installmon"
# Or, for a system installation:
sudo rm /usr/local/bin/installmon
```

Keep the database if you want the historical inventory. Do not delete it as part
of a routine binary update. See [backups and stored data](../operations/data.md).
