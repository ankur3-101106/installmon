# Development workflow

[Documentation](../README.md) → Development workflow

Use Linux with Rust **1.89.0 or newer**, Cargo, Python 3.9 or newer, and a C compiler. The
repository's toolchain file selects stable Rust with rustfmt and Clippy. SQLite is
bundled; you do not need the SQLite CLI for ordinary builds or tests.

## Build and run

```bash
cargo build --workspace --locked
cargo run --locked --bin installmon -- --database /tmp/installmon-dev.db tui
```

Use a temporary or explicit development database when trying changes. Without
`--database`, commands can read and modify your normal inventory.

## Run checks

```bash
./scripts/check.sh
```

The script checks documentation targets, shell syntax, installer fixtures and wrapper help,
formatting, strict Clippy, tests, release compilation, and simple CLI commands on a
temporary database. It does not install binaries, change services, publish releases,
or alter your normal database.

Individual checks:

```bash
python3 scripts/check-docs.py
python3 -m unittest discover -s scripts/tests -p 'test_*.py'
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo +1.89.0 check --workspace --locked
```

The last command needs that toolchain installed. The minimum version reflects the
locked dependencies as well as this project's syntax. Stable and minimum-version
checks are separate jobs in CI. Updating dependencies may require revisiting both.
Do not claim a platform is runtime-tested simply because a cross-build succeeds.

## Tests worth adding

Use regression cases that exercise observable behavior. CLI/database integration
tests cover inventory preview/confirmation, broken links, relinking, and preserved
history. TUI tests cover filtered selection, responsive rendering, scrolling,
contextual keys, and cancelled service actions. Service tests must avoid operating
on the real host unless explicitly run as a manual operational check.

Run a single group with `cargo test -p installmon-tui` or
`cargo test -p installmon-cli --test inventory_management_test`.

## Dependencies and formatting

Keep `Cargo.lock` in source control and use `--locked` in repeatable builds. Make
intentional dependency updates separately from unrelated code changes. Run
`cargo fmt --all` to apply Rust formatting. Keep installer logic in root `install.sh`;
the compatibility entry point in `scripts/` delegates to it.

Installer fixtures cover numbered prompts through a pseudo-terminal, checkout
detection, source and release selection, architecture/libc matching, checksum
failures, cancellation, and unattended flags. Their writes stay in temporary
directories; fake binaries handle service calls. The atomic-update fixture compiles
a small temporary executable, so the fixture suite also needs a C compiler.

For documentation-only work, run the documentation checker and review claims
against the implementation; a full Rust rebuild is unnecessary.

## Review and commits

Read [the source map](repository.md) and [commit rules](../../COMMIT.md). Keep commits
coherent, preserve other working tree changes, and explain behavior and validation.
Use `git` for local history and `gh` for pull requests and CI results. CI runs on
branch pushes and pull requests targeting `main`.

## Local release packaging

```bash
./scripts/build-release.sh
# Or select an installed target and an archive version:
./scripts/build-release.sh x86_64-unknown-linux-musl v0.1.0
```

The script uses Cargo and an already configured target/linker. It does not install
cross-compilation tools. In ignored `dist/`, it creates a standalone executable
named `installmon-VERSION-TARGET`, an archive with the same name plus `.tar.gz`,
and a `.sha256` file for each. The archive also contains the installer, license,
README, contributor guides, and documentation. `INSTALLMON_DIST_DIR` changes the
output directory.

Pass an existing binary as the third argument to package without rebuilding:

```bash
./scripts/build-release.sh x86_64-unknown-linux-gnu v0.1.0 target/release/installmon
```

Only the staged package copy is stripped. The supplied binary is kept unchanged.
CI calls the same script after its target build, so local and CI archive layouts
match.
The GitHub release workflow separately uses `cross` for selected targets and
publishes both formats with a combined `SHA256SUMS` file. Host smoke tests do not cover all architectures.

Release tags matching `v*` trigger publication. Creating tags or publishing a release
is a separate task; ordinary development checks do not do either.
