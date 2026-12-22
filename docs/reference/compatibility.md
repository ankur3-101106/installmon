# Compatibility

[Documentation](../README.md) → Compatibility

InstallMon is Linux-specific. It uses `/proc`, Linux inotify, Unix permissions,
and optionally systemd. It does not currently support Windows or macOS as hosts.

## Build targets

The release workflow builds these four targets:

| Target | Notes |
| --- | --- |
| `x86_64-unknown-linux-gnu` | GNU libc; the release workflow executes a host help/version smoke test |
| `x86_64-unknown-linux-musl` | Intended static build; linkage is checked |
| `aarch64-unknown-linux-gnu` | Cross-built; no ARM runtime smoke test in the workflow yet |
| `aarch64-unknown-linux-musl` | Cross-built static target; no ARM runtime smoke test yet |

The normal CI runs on Ubuntu with stable Rust. A separate job checks the declared
minimum Rust version, **1.89.0**. SQLite is bundled. A C compiler is needed when
building it from source.

GNU binaries require a sufficiently recent host libc for the libraries used by the
build. The project does not currently verify a universal minimum glibc or kernel
version. The installer tests execution and can fall back to a musl asset when one
is published. Do not infer runtime support from an archive filename alone.

## Installer selection

The installation source menu detects the CPU using `uname -m`:

| Reported CPU | Release architecture |
| --- | --- |
| `x86_64` or `amd64` | `x86_64` |
| `aarch64` or `arm64` | `aarch64` |

On a glibc host, it tries GNU assets, then musl assets. On a musl host, it skips
GNU. For each libc, it prefers a standalone executable, then its archive. Each
candidate must be listed in `SHA256SUMS`, match its checksum, and
run successfully before installation. Older standalone release asset names are
also supported.

On other architectures, the interactive menu offers a source build when an
InstallMon checkout is available. Without one, release selection fails before
downloading or replacing a binary. A successful source build still depends on the
host toolchain and dependencies; it is not a claim of tested runtime support.
See [installation choices](../getting-started/installation.md#choose-an-installation-source).

## Runtime environments

| Environment | Considerations |
| --- | --- |
| Normal Linux desktop/server | procfs/inotify are the implemented collectors; permissions still apply |
| Linux without systemd | Foreground or standalone monitoring; no native OpenRC/runit service integration |
| WSL2 | Requires working Linux kernel interfaces; systemd availability depends on the environment |
| Containers | Process visibility, mounted filesystems, capabilities, and readable paths limit coverage |
| Unprivileged user | Uses user storage and roots; some process information may be unreadable |
| Root/system scope | Uses system storage and roots; still does not activate unimplemented collectors |

These are operating considerations, not a claim that every combination has been
runtime-tested. See the release/CI workflows for the checks actually performed.

## Capability reports

`installmon capabilities` probes the host. BTF presence is not an eBPF collector;
`/proc/net/netlink` is only a coarse audit-related indicator. A successful fanotify
probe does not start filesystem collection.

The selected backend fields are limited to implemented procfs/inotify collectors
when their prerequisites are visible, or `none` otherwise. This is selection based
on a probe, not proof a daemon is running. Use Service status and the last daemon
report for its reported runtime state, and account for stale heartbeat limitations.

Related: [configuration](../operations/configuration.md),
[services](../operations/services.md), [limits](limitations.md).
