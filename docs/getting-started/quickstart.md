# Quick start

[Documentation](../README.md) → Quick start

You need Linux. Choose a published binary if you do not want to install Rust.
To build this checkout, use Rust 1.89 or newer and a C compiler for bundled SQLite.
The Rust toolchain file selects stable Rust; the source installer also needs Python 3.

## Install with numbered menus

From a checkout, run:

```bash
./install.sh
```

Choose Install (`1`), then build this checkout (`1`) or download a GitHub release
(`2`). Choose user scope (`1`) for `~/.local/bin`. Answer the monitoring and
confirmation questions with `y`/`n`; press Enter for the displayed defaults.
Monitoring defaults to off.

Without a checkout, [download the installer](installation.md#from-a-published-release).
It offers a release for your architecture instead of a local build. Follow the
installed path or PATH instructions printed at the end, then try:

```bash
installmon --database /tmp/installmon-demo.db scan
installmon --database /tmp/installmon-demo.db tui
```

You can also try the checkout without installing it, as shown below.

## 1. Try a local build

From the repository root:

```bash
cargo run --locked --bin installmon -- --database /tmp/installmon-demo.db status
cargo run --locked --bin installmon -- --database /tmp/installmon-demo.db scan
cargo run --locked --bin installmon -- --database /tmp/installmon-demo.db tui
```

This creates a trial database at `/tmp/installmon-demo.db`. Keep the same
`--database` value across commands to see the same records. `/tmp` is temporary;
use a path in your home directory for data you want to keep.

## 2. Use the terminal interface

Press `2` for Software. Use arrows or `j` / `k` to select a row. Press `Enter` for
details and `Esc` to return. `/` searches names and paths; `f` shows missing entries.
`m` opens actions for the selected entry. Press `?` for help and `q` to quit.

A scan means “this executable was found at this path.” It does not establish when
it was installed or what installed it. Sessions and Events may remain empty after
a scan; that is expected.

## 3. Use your normal inventory

Omit `--database` to use the default database for your scope:

```bash
cargo run --locked --bin installmon -- scan
cargo run --locked --bin installmon -- tui
```

Run as your normal user first. `sudo` selects a separate system database. Use
`status --json` to check the actual path if entries seem to disappear.

## 4. Run continuous monitoring when needed

Building or opening the TUI does not start background monitoring automatically.
For a temporary foreground run:

```bash
cargo run --locked --bin installmon -- daemon
```

Stop it with `Ctrl+C`. To keep it running in the background, first install a stable
binary path and follow [background monitoring](../operations/services.md).

Next: [install the binary](installation.md), read the [TUI guide](../user-guide/tui.md),
or review [what is incomplete](../reference/limitations.md).
