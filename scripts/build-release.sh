#!/usr/bin/env bash
# Build/package once locally, or package an existing CI binary without rebuilding.
# Usage: scripts/build-release.sh [TARGET] [VERSION] [BINARY]
set -euo pipefail
invocation_dir="$PWD"
repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
cd "$repo_dir"
if [[ "${1:-}" == --help || "${1:-}" == -h ]]; then
    printf 'Usage: %s [TARGET] [VERSION] [BINARY]\n' "$0"
    printf 'Omit BINARY to build with Cargo. Set INSTALLMON_DIST_DIR to change the output directory.\n'
    exit 0
fi
[[ $# -le 3 ]] || { printf 'Too many arguments; use --help\n' >&2; exit 1; }
target="${1:-}"
version="${2:-}"
binary="${3:-}"
if [[ -n "$binary" && "$binary" != /* ]]; then binary="$invocation_dir/$binary"; fi
if [[ -z "$target" ]]; then target="$(rustc -vV | sed -n 's/^host: //p')"; fi
[[ "$target" =~ ^[a-zA-Z0-9_]+(-[a-zA-Z0-9_]+)+$ ]] || { printf 'Invalid target triple\n' >&2; exit 1; }
if [[ -z "$version" ]]; then
    version="$(cargo metadata --locked --no-deps --format-version 1 | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="installmon-cli"))')"
fi
[[ "$version" == v* ]] || version="v$version"
[[ "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$ ]] || { printf 'Invalid release version\n' >&2; exit 1; }

dist_dir="${INSTALLMON_DIST_DIR:-$repo_dir/dist}"
if [[ "$dist_dir" != /* ]]; then dist_dir="$invocation_dir/$dist_dir"; fi
mkdir -p -- "$dist_dir"
staging="$(mktemp -d "$dist_dir/.staging.XXXXXX")"
trap 'rm -rf -- "$staging"' EXIT
if [[ -z "$binary" ]]; then
    # Explicit targets avoid mislabeling builds when Cargo has a configured default.
    cargo build --release --locked --target "$target" --bin installmon
    cargo metadata --locked --no-deps --format-version 1 >"$staging/metadata.json"
    target_dir="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["target_directory"])' "$staging/metadata.json")"
    binary="$target_dir/$target/release/installmon"
fi
[[ -f "$binary" ]] || { printf 'Binary not found: %s\n' "$binary" >&2; exit 1; }
mkdir "$staging/package"
install -m 0755 -- "$binary" "$staging/package/installmon"
# Strip the package copy only; never modify Cargo's output or a supplied binary.
if command -v strip >/dev/null 2>&1; then strip "$staging/package/installmon" 2>/dev/null || true; fi
cp README.md LICENSE CONTRIBUTING.md COMMIT.md install.sh "$staging/package/"
cp -R docs "$staging/package/docs"
asset="installmon-$version-$target"
install -m 0755 -- "$staging/package/installmon" "$staging/$asset"
archive="$asset.tar.gz"
tar -czf "$staging/$archive" -C "$staging/package" installmon README.md LICENSE CONTRIBUTING.md COMMIT.md install.sh docs
(cd "$staging" && sha256sum "$asset" >"$asset.sha256" && sha256sum "$archive" >"$archive.sha256")
mv -f -- "$staging/$asset" "$dist_dir/$asset"
mv -f -- "$staging/$asset.sha256" "$dist_dir/$asset.sha256"
mv -f -- "$staging/$archive" "$dist_dir/$archive"
mv -f -- "$staging/$archive.sha256" "$dist_dir/$archive.sha256"
printf 'Binary: %s\nArchive: %s\nChecksums: %s, %s\n' "$dist_dir/$asset" "$dist_dir/$archive" "$dist_dir/$asset.sha256" "$dist_dir/$archive.sha256"
