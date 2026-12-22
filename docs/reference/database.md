# Database reference

[Documentation](../README.md) → Database

InstallMon uses a local SQLite database. The current schema version is **1**.
Opening a database creates it if necessary and applies pending migrations. The
complete column definitions are in [schema.rs](../../crates/database/src/schema.rs);
Rust record types are in [models.rs](../../crates/database/src/models.rs).

## Tables

| Table | What it stores | Key relationships |
| --- | --- | --- |
| `monitoring_capabilities` | A host capability snapshot and its JSON representation | Independent snapshot |
| `software` | Name, primary path, scope, discovery/last-seen timestamps, metadata | One software row can have installations |
| `sessions` | An observed workflow, status, command, classification, confidence | Groups observations and installation records |
| `processes` | PID/parent, user IDs, arguments, working directory, lifecycle fields | Optional session |
| `events` | Timestamp, type, process/path data, backend, confidence, metadata | Optional session |
| `installations` | A software installation, optional version, destination, installer | Required software and session |
| `artifacts` | A recorded file path, optional hash, permissions, size | Required session, optional installation |
| `sources` | Source type, URL, Git identifiers, checksum, recording time | Required session |
| `evidence` | Timestamp, category, description, raw JSON, confidence | Required session |
| `schema_migrations` | Applied schema versions and descriptions | Migration bookkeeping |

```mermaid
flowchart LR
    Software --> Installations
    Sessions --> Installations
    Sessions --> Events
    Sessions --> Processes
    Sessions --> Artifacts
    Sessions --> Sources
    Sessions --> Evidence
    Installations --> Artifacts
```

The presence of a table does not mean the daemon fills it. Current collection
writes software discoveries, sessions, and events, but does not build a complete
linked installation history. Hash columns are not automatically populated.

## Stored values

- IDs are UUID strings. Timestamps use RFC 3339 text in normal record writes.
- Scope values include `user`, `system`, and `hybrid`.
- Workflow classifications are `known_workflow`, `inferred_workflow`, and
  `unknown_workflow`; categories such as `source_build` are separate metadata.
- Arguments are JSON arrays. Metadata and evidence payloads are JSON objects or
  values. Database insertion does not centrally sanitize every caller-supplied field.
- Live `binary_status` is computed from the filesystem; it is not a schema column.
  Relinking records previous paths in `software.metadata_json`.

## SQLite settings

| Setting | Value | Purpose |
| --- | --- | --- |
| `journal_mode` | `WAL` | Concurrent readers with a writer |
| `synchronous` | `NORMAL` | Performance/durability tradeoff; not a promise against every power-loss case |
| `foreign_keys` | `ON` | Enforce declared relationships |
| `busy_timeout` | `5000` ms | Wait briefly for locks; contention can still fail |
| `temp_store` | `MEMORY` | Use memory for temporary SQLite storage |

Indexes cover event time/session/type/path, process PID/session, artifact path,
software name, and session status. The repository serializes each connection with
a mutex and supports transactional event batches; the daemon generally inserts
individual events today.

## Deletion and migrations

Several relationships use cascading deletes. The inventory-forget API refuses
software with linked installations to avoid erasing that history. It is not an
uninstall operation. Do not modify relational records directly without a backup.

Add a new migration for an existing schema change. Do not rewrite the version-1
migration and assume users' existing databases will change. Test fresh creation,
upgrade from the prior version, and preservation of existing records.

Use a SQLite backup rather than copying only the live main file. See
[backups and exports](../operations/data.md).
