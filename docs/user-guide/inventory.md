# Working with the inventory

[Documentation](../README.md) → Inventory

An inventory entry records an executable found at a path. It remains in the
database when that file disappears. This preserves history but means the list is
not a list of currently installed applications.

## Discover executables

```bash
installmon scan
installmon scan /opt/my-app/bin
installmon list
```

A scan checks files directly inside the chosen directories. It includes executable
scripts and executable backup files, not just packaged applications. It does not
run the discovered executables. Default directory selection is described in
[configuration](../operations/configuration.md#scanning-defaults).

## Understand the status

| Status | Meaning |
| --- | --- |
| `present` | The recorded path resolves on disk; this does not prove the program runs |
| `missing` | The path or a parent is absent, or a symlink target is missing |
| `inaccessible` | The filesystem check failed for another reason; absence is not established |
| `unknown` | No primary binary path is recorded |

```bash
installmon list --missing
installmon inspect <name-or-UUID> --json
installmon audit --json
```

`last_seen_at` is stored metadata, not the time of the latest live existence check.
Scans currently do not update it for an entry already matched by name. A relink
updates it because the replacement path has just been checked.

## Choose what to do with a missing entry

| Choice | Use it when | Effect |
| --- | --- | --- |
| Keep | You want the historical record | Take no action |
| Relink | You know the executable moved | Correct the path and keep the same record and linked history |
| Forget | You no longer need an unlinked stale record | Remove the inventory row after confirmation |

```bash
# Preview only; does not change records:
installmon software forget old-tool
# Remove that missing inventory record:
installmon software forget old-tool --yes
# Correct a moved executable's location:
installmon software relink moved-tool /absolute/path/to/moved-tool
```

Names are matched exactly for these actions. If more than one entry matches, use
the UUID from `list`. Forgetting is refused for present, inaccessible, unknown,
or historically linked entries. Relinking requires an executable file and rejects
an exact path already tracked by another entry. These commands never delete files.
A relink is your assertion that the replacement is the same software; InstallMon
does not verify that identity.

In the TUI: open Software (`2`), press `f` for missing entries, select one, then
press `m`. The menu offers keep, recheck, relink, and forget. See [TUI keys](tui.md).

## Inspect origins carefully

`inspect` shows installation records, artifacts, and evidence if they were stored.
The daemon does not yet build a complete linked history. A scanned executable
usually has no linked installation. That means its origin is unknown; it does not
mean an installation failed or that the file is unsafe.
