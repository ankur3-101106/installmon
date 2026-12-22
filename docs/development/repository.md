# Repository source map

[Documentation](../README.md) → Repository source map

Keep source code under the crate that owns the behavior. Keep user instructions
under docs, and repeatable automation under scripts. Do not put generated binaries,
databases, logs, or release archives in source control.

## Where to make a change

| Change | Start here |
| --- | --- |
| CLI flags or subcommands | `crates/cli/src/args.rs` |
| CLI command dispatch | `crates/cli/src/lib.rs` |
| Command output/behavior | `crates/cli/src/commands/` |
| Process/file monitoring loop | `crates/cli/src/daemon.rs` |
| Event models, classifications, redaction | `crates/core/src/` |
| Linux detection or default paths | `crates/platform/src/detector.rs`, `paths.rs` |
| systemd/standalone lifecycle | `crates/platform/src/service.rs` |
| SQL, migrations, records | `crates/database/src/` |
| TUI state and data refresh | `crates/tui/src/app/mod.rs` |
| TUI search, scans, missing-entry actions | `crates/tui/src/app/inventory.rs` |
| TUI keyboard routing and selection | `crates/tui/src/app/navigation.rs` |
| TUI service actions and confirmation | `crates/tui/src/app/service.rs` |
| Dashboard shell | `crates/tui/src/ui/shell.rs` |
| Colors and status styles | `crates/tui/src/ui/theme.rs` |
| Visible shortcuts and help | `crates/tui/src/ui/shortcuts.rs` |
| Screen content and reusable layout helpers | `crates/tui/src/ui/` |
| Installer menus, source detection, and downloads | `install.sh` |
| Installer interaction and packaging tests | `scripts/tests/test_install.py` |
| End-to-end CLI/database tests | `crates/cli/tests/` |
| TUI interaction and rendered-layout tests | `crates/tui/tests/` |

Simple unit tests may stay next to the implementation. Place integration tests in
the owning crate's `tests/` directory. Use temporary fixtures; do not mutate a user's
inventory or start host services to validate a layout change.

## Documentation ownership

| Directory | Audience and content |
| --- | --- |
| `docs/getting-started/` | First run, installation |
| `docs/user-guide/` | Day-to-day inventory and TUI use |
| `docs/operations/` | Settings, service operation, data safety, troubleshooting |
| `docs/reference/` | Commands, schema, platform facts, known limits |
| `docs/development/` | Source layout, architecture, build/review workflow |

`README.md` introduces the project; `docs/README.md` is the documentation index.
`COMMIT.md` owns commit rules. The roadmap owns proposed work and completion gates.
Write instructions in plain language and distinguish an implemented feature from
a model, a capability probe, a planned feature, or a test result.

## Build and automation files

- `Cargo.toml`: shared package metadata/dependencies and workspace members.
- `Cargo.lock`: exact dependency resolution; commit intentional changes.
- `rust-toolchain.toml`: stable development toolchain plus rustfmt/Clippy.
- `.editorconfig`: common whitespace settings.
- `scripts/check.sh`: the common local verification entry point.
- `scripts/check-docs.py`: local Markdown target/anchor checks.
- `scripts/build-release.sh`: build or package a supplied target/version/binary.
- `scripts/tests/`: isolated installer, update, bootstrap, and packaging fixtures.
- `.github/workflows/ci.yml`: formatting, lint, tests, minimum Rust, docs, build/smoke.
- `.github/workflows/release.yml`: four-target builds and release publication.

The root installer is the only installation implementation. `scripts/install.sh`
is a compatibility entry point that delegates locally or downloads the root script
when used alone. Do not duplicate installer logic in it. CI checks argument
forwarding, matching help, and installation behavior with isolated fixtures.
Do not move Cargo crate directories simply to make the tree look different; the
five existing boundaries already separate the main responsibilities.
