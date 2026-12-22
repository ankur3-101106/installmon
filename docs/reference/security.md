# Privacy and argument redaction

[Documentation](../README.md) → Privacy and argument redaction

InstallMon observes process arguments and filesystem paths. Those can contain
private information. Treat databases, logs, exports, and backups as sensitive.

## What is filtered

The sanitizer in `crates/core/src/sanitize.rs` recognizes common patterns:

| Example input | Stored argument after filtering |
| --- | --- |
| `--password example-secret` | `--password [REDACTED]` |
| `--token=example-secret` | `--token=[REDACTED]` |
| `curl -u name:example-secret` | `curl -u [REDACTED]` |
| `https://name:example-secret@example.test/file` | Password replaced with `[REDACTED]` |
| `Authorization: Bearer example-secret` | Token replaced with `[REDACTED]` |
| Recognized complete PEM private-key block | `[REDACTED_PRIVATE_KEY]` |

The daemon sanitizes observed command arguments before recording them. Event
builders also sanitize arguments supplied through their argument setter.

## What this does not guarantee

The database API accepts records supplied by callers. Metadata and manually built
records are not all passed through a central redaction boundary. Unknown positional
secrets, custom flag names, token-only URL formats, sensitive paths, or unrecognized
strings can remain. The sanitizer does not protect your shell history, another
program's logs, or data already saved by an older version.

Do not use real secrets in tests or issue reports. Review exports and diagnostic
output before sharing them. User scope does not enforce strict process UID filtering.
Default directory permissions depend on the host's umask; the database is not
application-encrypted. Choose private storage and appropriate filesystem access.

## Local operation and downloads

The monitoring application has no implemented telemetry sender or remote fleet
service. Records are local. Installation and release tooling use the network to
download dependencies or binaries; copying or exporting data is a separate action.

Release SHA-256 checksums detect changes relative to the checksum list you obtained.
They do not independently establish publisher authenticity. The installer requires an exact checksum-manifest entry for downloaded assets and
rejects missing, duplicate, malformed, or mismatched checksums before replacement.
Explicit source builds and `--binary` installs use your local input instead of a
published release manifest.

Related: [configuration](../operations/configuration.md),
[database](database.md), [current limits](limitations.md).
