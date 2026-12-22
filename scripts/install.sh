#!/usr/bin/env bash
# Compatibility entry point; all installation logic lives in ../install.sh.
set -euo pipefail
source_file="${BASH_SOURCE[0]:-}"
if [[ -n "$source_file" && -f "$source_file" ]]; then
    directory="$(cd -- "$(dirname -- "$source_file")" && pwd -P)"
    if [[ -f "$directory/../install.sh" ]]; then exec bash "$directory/../install.sh" "$@"; fi
fi
# Also support this entry point when downloaded alone or piped into bash.
command -v curl >/dev/null 2>&1 || { printf 'curl is required\n' >&2; exit 1; }
installer="$(mktemp "${TMPDIR:-/tmp}/installmon-bootstrap.XXXXXX")"
trap 'rm -f -- "$installer"' EXIT
curl --proto '=https' --tlsv1.2 -fsSL --retry 2 --connect-timeout 15 --max-time 120 \
    https://raw.githubusercontent.com/ankur3-101106/installmon/main/install.sh -o "$installer"
bash "$installer" "$@"
