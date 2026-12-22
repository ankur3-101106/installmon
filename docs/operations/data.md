# Backups and stored data

[Documentation](../README.md) → Backups and stored data

InstallMon stores its records in a SQLite database. Use `installmon status --json`
to find the actual path. User and system databases are separate.

## Back up the database

SQLite uses write-ahead logging (WAL). While writers are active, copying only
`installmon.db` may miss recent changes in `installmon.db-wal`. Use SQLite's backup
operation instead. If the optional `sqlite3` command-line tool is installed:

```bash
sqlite3 /absolute/path/installmon.db ".backup '/absolute/path/installmon-backup.db'"
sqlite3 /absolute/path/installmon-backup.db 'PRAGMA integrity_check;'
```

Use a new backup destination. Stop writers before restoring a backup, preserve the
old database, and restore into the same scope and location. Do not replace a live
SQLite file while a daemon or TUI has it open. The `-wal` and `-shm` files belong to
the database; do not delete them while it is in use.

There is no automatic backup or restore command yet. Keep backups somewhere durable,
with access limited to the people who should see the recorded activity.

## Exports are reports

```bash
installmon export --entity software --format json --out software.json
installmon export --entity events --format jsonl --out events.jsonl
```

`--out` creates or overwrites a file. Exports are not complete database backups:

| Selection | Current limit |
| --- | --- |
| `software` | All inventory entries |
| `events` | Up to 10,000 events |
| `sessions` | Up to 1,000 sessions |
| `all` or an unrecognized entity | Up to 5,000 events, 500 sessions, and all software |

The combined export is JSON even if `--format jsonl` is supplied. Linked tables
such as artifacts and sources are not all included. Output format/entity validation
is incomplete. Use a SQLite backup when you need the full history.

## Growth and retention

The daemon can add records continuously. No automatic retention schedule, size cap,
or cleanup command is implemented. The database crate has an event-pruning helper,
but it is not an end-user retention workflow.

For missing inventory rows, use [inventory actions](../user-guide/inventory.md).
Deleting a missing row is different from deleting the database. Binary updates do
not require removing your records. See [database reference](../reference/database.md).
