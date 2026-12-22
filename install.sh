#!/usr/bin/env bash
# Canonical, self-contained installer. Usable from a checkout or curl | bash.
set -euo pipefail

REPOSITORY="https://github.com/ankur3-101106/installmon"
API="https://api.github.com/repos/ankur3-101106/installmon"
action=install
action_seen=""
mode=auto
scope=""
bin_dir=""
version=""
binary=""
with_service=false
launch=false
assume_yes=false
interactive=false
work_dir=""
staging_dir=""
checkout=""
original_argc=$#

info() { printf '[info] %s\n' "$*" >&2; }
die() { printf '[error] %s\n' "$*" >&2; exit 1; }
need() { command -v "$1" >/dev/null 2>&1 || die "Required command not found: $1"; }
value() { [[ $# -ge 2 && -n "$2" && "$2" != --* ]] || die "$1 needs a value"; }
choose_mode() { [[ "$mode" == auto || "$mode" == "$1" ]] || die 'Choose only one of --source, --release, or --binary'; mode="$1"; }
choose_action() { [[ -z "$action_seen" || "$action_seen" == "$1" ]] || die 'Choose one action: install, update, or uninstall'; action="$1"; action_seen="$1"; }
choose_scope() { [[ -z "$scope" || "$scope" == "$1" ]] || die 'Choose either --user or --system'; scope="$1"; }

usage() {
    cat <<'HELP'
InstallMon installer

Usage: bash install.sh [install|update|uninstall] [OPTIONS]

  --source          Build this checkout (default when a checkout is available)
  --release         Download a published release (default outside a checkout)
  --version TAG     Pin a release, for example v0.1.0 (implies --release)
  --binary PATH     Install an existing local binary without rebuilding
  --user            Install to ~/.local/bin (normal-user default)
  --system          Install to /usr/local/bin using sudo when needed
  --bin-dir DIR     Override the binary directory; use an absolute path
  --service         Set up/start monitoring, or restart an existing daemon
  --launch          Open the TUI after installation
  --yes, -y         Use the stated/default choices without prompts
  --help, -h        Show this help without installing anything

Examples:
  ./install.sh --source --user --yes
  ./install.sh --source --system --service --yes
  bash install.sh --release --version v0.1.0 --user --yes
  ./install.sh --binary ./target/release/installmon --user --yes
  ./install.sh uninstall --user --yes

Without source flags, interactive installs offer the available sources. With
--yes, a checkout builds locally; otherwise a release is downloaded.

Install and update use the same flow. Uninstall removes only the selected
installation and service; databases and other binary copies are kept.
HELP
}

as_root() {
    if [[ "$scope" == system && $EUID -ne 0 ]]; then sudo -- "$@"; else "$@"; fi
}
scoped() {
    local executable="$1"; shift
    if [[ "$scope" == system ]]; then as_root "$executable" --system "$@"; else "$executable" "$@"; fi
}
cleanup() {
    local result=$?
    if [[ -n "$staging_dir" ]]; then as_root rm -rf -- "$staging_dir" || true; fi
    if [[ -n "$work_dir" ]]; then rm -rf -- "$work_dir"; fi
    return "$result"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

prompt() {
    local reply
    printf '%s [%s]: ' "$1" "$2" >&3
    read -r reply <&3 || die 'Input closed; use --yes for unattended installation'
    reply="${reply:-$2}"
    printf '%s\n' "${reply,,}"
}

menu() {
    local title="$1" default="$2" reply index
    shift 2
    local options=("$@")
    printf '\n%s\n' "$title" >&3
    for index in "${!options[@]}"; do
        printf '  %s) %s\n' "$((index + 1))" "${options[index]}" >&3
    done
    while true; do
        reply="$(prompt 'Choose a number' "$default")" || return $?
        for index in "${!options[@]}"; do
            if [[ "$reply" == "$((index + 1))" ]]; then printf '%s\n' "$reply"; return 0; fi
        done
        printf 'Enter a number from 1 to %s.\n' "${#options[@]}" >&3
    done
}

yes_no() {
    local reply
    while true; do
        reply="$(prompt "$1 (yes/no)" "$2")" || return $?
        case "$reply" in
            y|yes) printf 'y\n'; return 0 ;;
            n|no) printf 'n\n'; return 0 ;;
            *) printf 'Enter y or n (yes or no).\n' >&3 ;;
        esac
    done
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        install|update|uninstall) choose_action "$1" ;;
        --install|-i) choose_action install ;;
        --uninstall|-u) choose_action uninstall ;;
        --source) choose_mode source ;;
        --release) choose_mode release ;;
        --binary) value "$@"; choose_mode binary; binary="$2"; shift ;;
        --version) value "$@"; choose_mode release; version="$2"; shift ;;
        --user) choose_scope user ;;
        --system) choose_scope system ;;
        --bin-dir) value "$@"; bin_dir="$2"; shift ;;
        --service) with_service=true ;;
        --launch) launch=true ;;
        --yes|-y) assume_yes=true ;;
        --help|-h) usage; exit 0 ;;
        *) die "Unknown option: $1. Use --help." ;;
    esac
    shift
done

[[ "$(uname -s)" == Linux ]] || die 'InstallMon supports Linux only'
if [[ -z "${CI:-}" && "${NON_INTERACTIVE:-false}" != true ]] && { exec 3<>/dev/tty; } 2>/dev/null; then
    interactive=true
fi
if ! "$assume_yes" && ! "$interactive"; then die 'No terminal available. Pass --yes and explicit options for unattended use.'; fi
if [[ $original_argc -eq 0 ]] && ! "$assume_yes"; then
    choice="$(menu 'Choose an action:' 1 Install Update Uninstall Exit)"
    case "$choice" in 1) action=install ;; 2) action=update ;; 3) action=uninstall ;; 4) exit 0 ;; esac
fi
if [[ "$action" != uninstall ]]; then
    # A checkout is recognized by its CLI package, not just a generic Cargo manifest.
    is_checkout() {
        [[ -f "$1/Cargo.toml" && -f "$1/crates/cli/Cargo.toml" ]] &&
            grep -Eq '^name[[:space:]]*=[[:space:]]*"installmon-cli"' "$1/crates/cli/Cargo.toml"
    }
    if is_checkout "$PWD"; then checkout="$PWD"; fi
    if [[ -z "$checkout" ]] && command -v git >/dev/null 2>&1; then
        git_root="$(git rev-parse --show-toplevel 2>/dev/null || true)"
        if [[ -n "$git_root" ]] && is_checkout "$git_root"; then checkout="$git_root"; fi
    fi
    script_file="${BASH_SOURCE[0]:-}"
    if [[ -z "$checkout" && -n "$script_file" && -f "$script_file" ]]; then
        script_dir="$(cd -- "$(dirname -- "$script_file")" && pwd -P)"
        if is_checkout "$script_dir"; then checkout="$script_dir"; fi
    fi
    if [[ "$mode" == auto || "$mode" == release ]]; then
        host_architecture="$(uname -m)"
        architecture=""
        case "$host_architecture" in
            x86_64|amd64) architecture=x86_64 ;;
            aarch64|arm64) architecture=aarch64 ;;
        esac
    fi
    if [[ "$mode" == auto ]]; then
        if [[ -n "$checkout" ]]; then
            mode=source
            info "InstallMon checkout found: $checkout"
            if ! "$assume_yes"; then
                if [[ -n "$architecture" ]]; then
                    choice="$(menu 'Choose installation source:' 1 'Build from checkout (optimized release)' "Download GitHub release ($architecture)" Cancel)"
                    case "$choice" in 2) mode=release ;; 3) info 'Cancelled'; exit 0 ;; esac
                else
                    info "No published release binaries for $host_architecture; a source build is available"
                    choice="$(menu 'Choose installation source:' 1 'Build from checkout (optimized release)' Cancel)"
                    if [[ "$choice" == 2 ]]; then info 'Cancelled'; exit 0; fi
                fi
            fi
        else
            mode=release
            info 'No InstallMon checkout found; use a published GitHub release'
            [[ -n "$architecture" ]] || die "No release binary for $host_architecture; use --source from an InstallMon checkout"
            if ! "$assume_yes"; then
                choice="$(menu 'Choose installation source:' 1 "Download GitHub release ($architecture)" Cancel)"
                if [[ "$choice" == 2 ]]; then info 'Cancelled'; exit 0; fi
            fi
        fi
    fi
    [[ "$mode" != source || -n "$checkout" ]] || die '--source must run from an InstallMon checkout'
    [[ "$mode" != release || -n "$architecture" ]] || die "No release binary for $host_architecture; use --source from an InstallMon checkout"
fi
if [[ -z "$scope" ]]; then
    scope=user
    if [[ $EUID -eq 0 ]]; then scope=system; fi
    if ! "$assume_yes"; then
        scope_default=1
        if [[ "$scope" == system ]]; then scope_default=2; fi
        choice="$(menu 'Choose installation scope:' "$scope_default" 'User (~/.local/bin)' 'System (/usr/local/bin)')"
        case "$choice" in 1) scope=user ;; 2) scope=system ;; esac
    fi
fi
[[ "$scope" == user || "$scope" == system ]] || die 'Scope must be user or system'
[[ "$scope" != user || $EUID -ne 0 ]] || die 'Run --user without sudo; use --system when running as root'
if [[ -z "$bin_dir" ]]; then
    if [[ "$scope" == system ]]; then bin_dir=/usr/local/bin; else bin_dir="${HOME:?HOME is required for user installation}/.local/bin"; fi
fi
[[ "$bin_dir" == /* && "$bin_dir" != / ]] || die '--bin-dir must name an absolute directory other than /'
bin_dir="${bin_dir%/}"
destination="$bin_dir/installmon"
authorize() {
    if [[ "$scope" == system && $EUID -ne 0 ]]; then
        need sudo
        sudo -v || die 'Could not authorize system installation with sudo'
    fi
}
if "$launch" && ! "$interactive"; then die '--launch requires an interactive terminal'; fi
if [[ "$action" == uninstall && ( "$mode" != auto || "$with_service" == true || "$launch" == true ) ]]; then
    die 'Uninstall accepts only scope, --bin-dir, and --yes options'
fi

if [[ "$action" == uninstall ]]; then
    info "Remove $destination; keep databases and other installations"
    if ! "$assume_yes" && [[ "$(yes_no 'Remove this installation?' n)" != y ]]; then info 'Cancelled'; exit 0; fi
    authorize
    # Stop only this scope's systemd unit; never kill every process named installmon.
    unit="${HOME:-}/.config/systemd/user/installmon.service"
    systemctl_args=(--user)
    if [[ "$scope" == system ]]; then unit=/etc/systemd/system/installmon.service; systemctl_args=(); fi
    if [[ -f "$unit" ]]; then
        need systemctl
        as_root systemctl "${systemctl_args[@]}" disable --now installmon || die 'Service removal failed; binary kept'
        as_root rm -f -- "$unit"
        as_root systemctl "${systemctl_args[@]}" daemon-reload
    fi
    if [[ -x "$destination" ]] && "$destination" service --help >/dev/null 2>&1; then
        scoped "$destination" service uninstall || die 'Service removal failed; binary kept'
        if scoped "$destination" service status --json | grep -Eq '"state"[[:space:]]*:[[:space:]]*"Running"'; then
            die 'Monitoring is still reported running; binary kept'
        fi
    fi
    as_root rm -f -- "$destination"
    info 'Uninstalled. Databases and tracking history were preserved.'
    exit 0
fi

info "Mode: $mode | Scope: $scope | Destination: $destination"
if ! "$assume_yes"; then
    if ! "$with_service" && [[ "$(yes_no 'Enable background monitoring?' n)" == y ]]; then with_service=true; fi
    [[ "$(yes_no 'Proceed?' y)" == y ]] || { info 'Cancelled'; exit 0; }
fi
need mktemp
need install
work_dir="$(mktemp -d "${TMPDIR:-/tmp}/installmon-install.XXXXXX")"

fetch() {
    curl --proto '=https' --tlsv1.2 -fsSL --retry 2 --connect-timeout 15 --max-time 120 "$1" -o "$2"
}

if [[ "$mode" == source ]]; then
    need cargo
    need python3
    info "Building locked release binary from $checkout"
    build_result=0
    cargo build --release --locked --bin installmon --manifest-path "$checkout/Cargo.toml" \
        --message-format=json-render-diagnostics >"$work_dir/build.json" || build_result=$?
    # Cargo reports the real artifact path, including custom target directories.
    binary="$(python3 - "$work_dir/build.json" <<'PY'
import json, sys
binary = ''
for line in open(sys.argv[1]):
    try:
        message = json.loads(line)
    except ValueError:
        print(line, end='', file=sys.stderr)
        continue
    if message.get('reason') == 'compiler-message':
        print(message['message'].get('rendered', ''), end='', file=sys.stderr)
    if message.get('reason') == 'compiler-artifact' and message.get('target', {}).get('name') == 'installmon':
        binary = message.get('executable') or binary
print(binary)
PY
)"
    [[ $build_result -eq 0 && -n "$binary" ]] || die 'Cargo build failed; installed binary was not changed'
elif [[ "$mode" == release ]]; then
    need curl; need tar; need sha256sum
    if [[ -z "$version" ]]; then
        fetch "$API/releases/latest" "$work_dir/release.json" || die 'Could not read the latest release; retry or pin --version'
        version="$(sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$work_dir/release.json")"
    fi
    [[ "$version" == v* ]] || version="v$version"
    [[ "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$ ]] || die 'Release version must look like v1.2.3 or v1.2.3-rc.1'
    libc="$(ldd --version 2>&1 || true)"
    candidates=()
    if [[ "$libc" != *musl* ]] && ! compgen -G '/lib/ld-musl-*' >/dev/null; then
        candidates+=("installmon-$version-$architecture-unknown-linux-gnu" "installmon-$version-$architecture-unknown-linux-gnu.tar.gz")
    fi
    candidates+=("installmon-$version-$architecture-unknown-linux-musl" "installmon-$version-$architecture-unknown-linux-musl.tar.gz" "installmon-linux-$architecture")
    base="$REPOSITORY/releases/download/$version"
    fetch "$base/SHA256SUMS" "$work_dir/SHA256SUMS" || die 'Release checksum manifest is required; no binary was installed'
    for asset in "${candidates[@]}"; do
        expected="$(awk -v name="$asset" '$2 == name || $2 == "*" name {print $1}' "$work_dir/SHA256SUMS")"
        [[ -n "$expected" ]] || continue
        [[ "$expected" =~ ^[[:xdigit:]]{64}$ ]] || die "Invalid or duplicate checksum entry for $asset"
        info "Trying $asset"
        fetch "$base/$asset" "$work_dir/$asset" || continue
        actual="$(sha256sum "$work_dir/$asset")"; actual="${actual%% *}"
        [[ "$actual" == "${expected,,}" ]] || die "Checksum mismatch for $asset; installed binary was not changed"
        candidate="$work_dir/candidate"
        if [[ "$asset" == *.tar.gz ]]; then
            # Extract only the executable to stdout, not arbitrary archive paths.
            if ! tar -xOzf "$work_dir/$asset" installmon >"$candidate" 2>/dev/null; then
                tar -xOzf "$work_dir/$asset" ./installmon >"$candidate" || die "No installmon binary in $asset"
            fi
        else cp -- "$work_dir/$asset" "$candidate"; fi
        chmod 0755 "$candidate"
        if "$candidate" --version >/dev/null 2>&1; then binary="$candidate"; break; fi
        info "$asset could not run on this host; trying the next compatible asset"
    done
    [[ -n "$binary" ]] || die 'No checksum-listed release binary could run; check architecture, libc, and executable temporary storage'
fi

[[ "$binary" == /* ]] || binary="$PWD/$binary"
[[ -f "$binary" ]] || die "Binary not found: $binary"
installed_version="$("$binary" --version 2>&1)" || die 'Selected binary cannot run; installed binary was not changed'
running=false
if "$with_service"; then
    "$binary" service --help >/dev/null 2>&1 || die 'This binary has no service command; choose a build with background monitoring support'
fi
authorize
if "$with_service"; then
    service_status="$(scoped "$binary" service status --json)" || die 'Could not inspect monitoring state; installed binary was not changed'
    if grep -Eq '"state"[[:space:]]*:[[:space:]]*"Running"' <<<"$service_status"; then running=true; fi
fi

# Stage on the destination filesystem and rename, so a running executable can be updated.
as_root mkdir -p -- "$bin_dir"
staging_dir="$(as_root mktemp -d "$bin_dir/.installmon.XXXXXX")"
as_root install -m 0755 -- "$binary" "$staging_dir/installmon"
as_root mv -f -- "$staging_dir/installmon" "$destination"
as_root rmdir -- "$staging_dir"
staging_dir=""
info "Installed $installed_version at $destination"
if "$with_service"; then
    if "$running"; then service_action=restart; else service_action=setup; fi
    scoped "$destination" service "$service_action" || die "Binary installed at $destination, but service $service_action failed"
    info 'Background monitoring configured for the selected scope'
fi
resolved="$(command -v installmon || true)"
if [[ -z "$resolved" || ! "$resolved" -ef "$destination" ]]; then
    info "Your PATH does not select this copy. Run $destination directly or add $bin_dir to PATH."
fi
info "Run: $destination tui"
if "$launch"; then cleanup; trap - EXIT; exec "$destination" tui <&3 >&3 2>&3; fi
