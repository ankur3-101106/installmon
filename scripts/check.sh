#!/usr/bin/env bash
# Run from any directory. Checks never operate on the user's normal inventory.
set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${repo_dir}"

python3 scripts/check-docs.py
for script in install.sh scripts/*.sh; do
    bash -n "${script}"
done
cmp <(./install.sh --help) <(./scripts/install.sh --help)
python3 -m unittest discover -s scripts/tests -p 'test_*.py'
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked

smoke_dir="$(mktemp -d "${TMPDIR:-/tmp}/installmon-check.XXXXXX")"
trap 'rm -rf -- "${smoke_dir:?}"' EXIT
binary="${repo_dir}/target/release/installmon"
"${binary}" --version
"${binary}" --help >/dev/null
"${binary}" software --help >/dev/null
"${binary}" service --help >/dev/null
"${binary}" --database "${smoke_dir}/check.db" status --json >/dev/null
"${binary}" --database "${smoke_dir}/check.db" list --missing --json >/dev/null
"${binary}" --database "${smoke_dir}/check.db" capabilities --json >/dev/null
"${binary}" --database "${smoke_dir}/check.db" audit --json >/dev/null
printf 'All local checks passed.\n'
