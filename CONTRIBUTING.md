# Contributing to InstallMon

Start with the [development guide](docs/development/contributing.md). It explains
setup, checks, tests, and release packaging.

- [Where code belongs](docs/development/repository.md)
- [Architecture and current data flow](docs/development/architecture.md)
- [Commit rules](COMMIT.md)
- [Roadmap and priorities](docs/roadmap.md)

Use Linux and Rust 1.89 or newer. Run `./scripts/check.sh` before submitting code.
Include `Cargo.lock` when intentionally changing dependencies. Keep unrelated work
out of your commit and describe the checks you actually ran.
