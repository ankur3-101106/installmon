# Commit Guidelines

These rules apply to human and automated contributors to
[InstallMon](https://github.com/ankur3-101106/installmon). Use them with the
[development guide](docs/development/contributing.md) and the checks defined in
[CI](.github/workflows/ci.yml).

## Commit scope

- Make each commit a coherent change that can be reviewed and reverted on its own.
- Keep the code, meaningful regression tests, and documentation needed to explain
  one behavior change together. Split independent fixes, refactors, and cleanup.
- Keep every commit buildable. Do not split a change across commits if doing so
  leaves unresolved imports, incompatible interfaces, or failing tests.
- Review existing working tree changes before editing or staging. Preserve work
  outside the task; never discard it to obtain a clean status.
- Stage explicit paths or use `git add -p`. Review the staged diff before committing.
- Do not mix generated artifacts, unrelated formatting, or dependency upgrades
  into a functional change.

## Message format

```text
type(scope): imperative summary

Explain the problem and the resulting behavior when the title is insufficient.
Describe relevant compatibility effects and why this approach was chosen.

Validation: checks actually run and their results, or why checks were skipped.
Refs: #123
```

- Use a lowercase type and an optional lowercase scope.
- Use an imperative summary: `preserve user service scope`, not `fixed scope`.
- Aim for a title of 72 characters or fewer, without a trailing period.
- Separate the title, body, and trailers with blank lines. Wrap prose near
  80 characters; keep commands and URLs intact.
- Explain intent and observable behavior rather than listing changed filenames.
- A title alone is sufficient for a small, self-explanatory change. Include a body
  for nontrivial behavior changes, migrations, compatibility changes, or tradeoffs.
- Record validation in the body or associated PR. Report failures and skipped
  checks honestly; do not claim unrun checks passed.
- Use `Refs: #123` for related issues. Use `Closes: #123` only when the change fully
  resolves that issue and it should close on merge.

### Types

| Type | Use |
| --- | --- |
| `feat` | New user-visible functionality or capability |
| `fix` | Correction to existing behavior |
| `docs` | Documentation changes |
| `refactor` | Code restructuring without intended behavior changes |
| `perf` | Performance improvements |
| `test` | Tests or test infrastructure |
| `style` | Formatting without semantic changes |
| `build` | Cargo configuration, dependencies, or packaging tooling |
| `ci` | GitHub Actions workflows and CI configuration |
| `chore` | Repository maintenance that does not fit another type |
| `revert` | Reversal of an earlier commit; identify its hash and the reason |

### Scopes

Choose the subsystem affected, not the file extension. Omit the scope when a
change necessarily spans several subsystems. These are preferred scopes; a new,
specific scope is acceptable when needed.

| Scope | Area |
| --- | --- |
| `core` | Event and provenance models, classification, sanitization |
| `platform` | Linux detection, capabilities, paths, service management |
| `database` | SQLite persistence, queries, schema migrations |
| `cli` | Command parsing, output, inspection and export commands |
| `daemon` | Continuous process and filesystem monitoring |
| `tui` | Terminal views, navigation, application state |
| `install` | `install.sh` and `scripts/install.sh` |
| `release` | Release packaging and publication workflows |
| `deps` | Dependency maintenance |

Examples:

```text
fix(tui): preserve selected scope when restarting the service
fix(install): fall back to musl when the GNU binary cannot run
feat(cli): filter events by installation session
test(database): cover session evidence persistence
ci: validate release binary help and version output
docs: align schema reference with persisted evidence fields
```

### Breaking changes

Mark incompatible CLI syntax, JSON contracts, persisted data formats, or public
crate interfaces with `!` after the type or scope. Include a `BREAKING CHANGE:`
footer describing the affected users and the required migration. Do not treat a
version bump alone as migration documentation.

```text
feat(cli)!: require an explicit export entity

BREAKING CHANGE: export now requires --entity. Update scripts that relied on
the previous default to pass --entity all.
```

## Validation before committing

Always review `git diff --check` and `git diff --cached --check`. For Rust changes,
run the workspace checks on Linux with stable Rust, matching CI:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked --verbose
cargo build --workspace --release --locked
```

Exercise the release binary for CLI or runtime changes. Match the CI smoke checks
using a disposable database:

```bash
smoke_dir=$(mktemp -d /tmp/installmon-smoke.XXXXXX)
./target/release/installmon --version
./target/release/installmon --help
./target/release/installmon --database "$smoke_dir/smoke.db" status
./target/release/installmon --database "$smoke_dir/smoke.db" status --json
./target/release/installmon --database "$smoke_dir/smoke.db" capabilities
./target/release/installmon --database "$smoke_dir/smoke.db" audit
```

- For installer changes, syntax-check each shell script and run
  `python3 -m unittest discover -s scripts/tests -p 'test_*.py'`. The root
  `install.sh` owns installation logic; `scripts/install.sh` delegates to it.
  Keep their `--help` output consistent and exercise failures with fixtures.
  Never weaken checksum enforcement to make a download test pass.
- Add regression coverage for meaningful behavior changes, especially redaction,
  database persistence, scope selection, and monitoring. Avoid tests that only
  repeat implementation details.
- For documentation-only changes, check links, commands, and claims against the
  implementation; a full Rust rebuild is unnecessary.
- For schema changes, include the migration and verify existing data remains
  usable. Update the schema documentation with the implementation.
- For service changes, state which systemd or standalone paths were exercised.
  Avoid modifying host services just to run a smoke check.
- Never commit credentials, captured secrets, local databases, logs, `target/`, or
  release archives. Use synthetic data in sanitizer tests.
- Commit `Cargo.lock` with intentional dependency updates. CI and release builds
  use `--locked`; do not hand-edit checksums or regenerate the lockfile for an
  unrelated change.
- If a required check cannot run, document the reason and remaining uncertainty.
  Fix failures caused by the change before presenting it as ready to merge.

## Git and GitHub workflow

Use `git` for local history and `gh` for GitHub PRs and check results. The default
branch is `main`. Prefer a topic branch and a PR unless the task calls for a direct
commit or push. CI runs on branch pushes and PRs targeting `main`; prefer
`feature/<topic>` or `docs/<topic>` for topic branches.

```bash
git status --short --branch
git diff --stat
git diff
# On a new task, create an appropriate topic branch before editing.
git switch -c feature/describe-change
# Make and validate the change, then stage only the intended paths.
git add path/to/file
git diff --cached --check
git diff --cached
git commit -m "fix(scope): describe the behavior corrected"
git status --short --branch
```

- For longer messages, use `git commit` with an editor or `git commit -F` with a
  message file. Preserve real newlines; do not embed literal `\n` in `-m` strings.
- Before pushing, fetch the remote and review divergence. Integrate upstream work
  without overwriting another contributor's commits.
- Push the intended branch explicitly. For a topic branch, use
  `git push -u origin HEAD`, then `gh pr create --base main`. Describe the behavior
  change, validation, and any material limitations in the PR.
- Use `gh pr checks` for PR checks, or `gh run list --branch <branch>` and
  `gh run view <run-id>` for workflow results. A successful push does not establish
  that CI passed.
- Do not amend or force-push shared history without agreement from the affected
  contributors. If an agreed rewrite is needed, use `--force-with-lease`.
- Release tags matching `v*` trigger the release workflow. Create tags and publish
  releases only as part of an explicitly requested release task.
- After committing or pushing, report the commit hashes, destination branch,
  validation results, and any remaining working tree changes.

## Enforcement

This file is contributor guidance. It does not install hooks or add automated
message validation. CI enforces the checks in its workflow; commit message linting
would require a separate tooling change. Keep this guide and the contributing
guide aligned when the workflow changes.
