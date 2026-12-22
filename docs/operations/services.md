# Background monitoring

[Documentation](../README.md) → Background monitoring

Opening the TUI and scanning directories do not start a monitoring daemon. Use a
foreground daemon for a trial, or install a binary and set up a service for regular use.

## Foreground trial

```bash
installmon daemon
```

Leave this terminal open. Stop with `Ctrl+C`. To use a separate database:

```bash
installmon --database /absolute/path/trial.db daemon
```

Existing processes at startup are skipped. New installer-related processes may
produce sessions and events. Collection has [known gaps](../reference/limitations.md).

## User service

Install the binary at a path you plan to keep before creating the unit. Setup
records the path of the executable that runs the command. Avoid pointing a long-term
service at a disposable build directory.

```bash
installmon service setup
installmon service status
```

With active systemd, setup writes the user unit, reloads systemd, enables the unit,
and starts it. To keep a user service running after logout, your system may require
lingering. Check with `loginctl show-user "$USER" --property=Linger`; enable it only
if that matches your intended session policy.

## System service

```bash
sudo installmon --system service setup
sudo installmon --system service status
```

This uses system storage and system watch roots. It is separate from the user
service. Avoid running multiple daemons on the same scope/database: general duplicate
prevention is not complete. The TUI blocks setup and standalone launch when the
reported service is already running, but that is not a process-wide lock.

## Service actions

| Command | Effect |
| --- | --- |
| `service status [--json]` | Show reported state, PID, unit information, and heartbeat |
| `service setup` / `service install` | Create, enable, and start a systemd unit; launch standalone when systemd is inactive |
| `service start` | Start an installed unit, otherwise attempt a standalone daemon |
| `service stop` | Attempt to stop the unit and any heartbeat-identified daemon |
| `service restart` | Stop, then start |
| `service enable` / `service disable` | Change systemd automatic startup |
| `service uninstall` | Attempt to stop monitoring and remove the unit; keep the database |

Without active systemd, standalone mode runs detached and writes `daemon.log`.
Automatic startup is not configured for OpenRC, runit, or other init systems.
Stop/uninstall can suppress some errors; verify state and logs afterward.

In the TUI, open Service (`6`), select an action with arrows or `j` / `k`, then
press `Enter` to review it and `y` to confirm. `Esc` cancels. Press `v` for runtime
details. Service actions are not global keyboard shortcuts.

## Diagnose service state

```bash
installmon service status --json
systemctl --user status installmon
journalctl --user -u installmon --since today
```

The last two commands apply to systemd user units. For system units, omit `--user`
and use permissions appropriate to your host. Standalone output is in the scope's
`daemon.log`. See [configuration](configuration.md#service-files-and-logs) for paths.

A capability report describes the host and collectors this build can select. A
heartbeat reports a daemon's last claimed activity; it can be stale. Neither report
alone proves complete coverage. Custom database arguments are not passed through
by built-in service setup or detached launches; see [configuration](configuration.md).
