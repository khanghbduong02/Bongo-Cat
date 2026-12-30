# ADR-0064: Human-readable bounded application logging

Status: Accepted (2026-09-24)

## Context

BongoCat already provides environment isolation, fixed event fields, file permissions,
UTC-day/file-size rotation, a directory-level capacity cap, a Core callback queue, and
panic redaction through `bongocat-log`, `bongocat-app::ApplicationLogHandle`, and
`bongocat-live2d::CoreLogHandle`. Existing output still uses application/Core JSONL: it is
strict for machine parsing, but hard for ordinary users to read directly, and the existing
event catalog covers only a small set of lifecycle and export failure paths, so it cannot
sufficiently support troubleshooting models, configuration, input, windows, permissions,
updates, and cross-layer interactions.

This decision does not reintroduce a second logging framework. The existing writer already
owns the lifecycle, privacy, capacity, and non-blocking panic boundaries the project needs;
the gaps are the output format, configurable filtering, more bounded events, and
application/Core reuse of the same text format and retention policy.

## Decision

### 1. One human-readable text format

Application and Cubism Core logs both use UTF-8 single-line text and no longer write JSONL.
Each record always contains:

```text
<UTC timestamp> <LEVEL> [<module>] <stable-code> | <message> | <bounded context>
```

The time is a UTC timestamp ending in `Z`; the level is `ERROR`, `WARN`, `INFO`, `DEBUG`,
or `TRACE`; module, stable code, and message are separated to make reading easier for users
and searching easier for developers. File names always use `.log`:

- `application-YYYY-MM-DD.log`
- `cubism-core-YYYY-MM-DD.log`

The application/Core writers share the text formatting, filtering, single-file size,
rotation, file count, total directory capacity, and retention implementation. Core callbacks
still only copy bounded data and enqueue without blocking; file writes happen only in a
dedicated worker.

### 2. Log filtering and retention policy

The current v1 configuration gains:

```json
{
  "logging": {
    "level": "info",
    "retention_days": 7
  }
}
```

- `logging.level` is the write threshold, accepts `error`, `warn`, `info`, `debug`, `trace`,
  and defaults to `info`.
- `logging.retention_days` accepts `1..=30` and defaults to `7`; lowering the configuration
  immediately prunes old files.
- Logs first rotate by UTC day; when a single active file exceeds `1 MiB`, numbered files
  continue to split it, preventing unbounded growth of one file.
- The current `application` and `cubism-core` log directories together hold at most `8 MiB`
  and `32` files; exceeding the limit only deletes the oldest rotated files, and the current
  UTC-day active file is always kept.
- No rotation mode configuration is provided. Day-split files are the stable boundary for
  users to organize logs, and the size cap is protection against abnormal traffic; letting
  users choose one of "by day" or "by size" would create state combinations with no real
  value.

### 3. Events and levels

Events are still produced by the app-owned closed event catalog; free text is not a public
logging protocol. Levels are assigned by these semantics:

- `error`: critical operation failures, panics, shutdown failures, data corruption, or
  unrecoverable resource/parsing errors.
- `warn`: the program continues but is degraded, with fallbacks, retries, rollbacks,
  insufficient permissions, or transient GPU/input service anomalies.
- `info`: startup/exit, user-visible model/configuration/window state changes, update stage
  results, and recovery results.
- `debug`: service start/stop, candidate model prepare, input reset/reconcile state changes,
  window state flush.
- `trace`: bounded, low-frequency development diagnostics that contain no input content or
  resource bodies; not used for per-event input, per-frame rendering, or download progress.

Startup, exit, configuration read/write/recovery, state persistence, model
prepare/switch/import/delete, resource parsing, window creation/show/hide, input services
and permissions, update check/download/signature verification/install, platform file/network
errors, and Rust→GPUI command failures must all enter the log at the app/service boundary.
Once the lower layer returns a stable error code, the nearest app owner logs it once to
avoid duplicating the same error at lower layers, the service, and the UI.

### 4. Privacy and performance boundaries

Logs must not contain user paths, real key sequences, the clipboard, raw configuration,
model bodies, URLs, keys/credentials, signing material, or dynamic OS error text. Allowed
context includes only closed stable codes, anonymous/portable model IDs, origin, stage,
counts, byte counts, revisions, capability/service status, and build version; text is
uniformly escaped for newlines/control characters and length-limited. The panic hook still
does not read the payload and logs without blocking.

The default `info` writes only low-frequency business and error boundaries. Input events,
frame ticks, cursor/axis samples, download progress, polling snapshots, and recoverable
temporary presentation unavailable states are not logged per occurrence. Rotation and
cleanup failures only enter anonymous writer statistics and must not stop the
overlay/runtime from continuing.

### 5. Diagnostics preview

The anonymous diagnostics JSON stays unchanged. The application lifecycle history in the
preview bundle is parsed strictly from the new `.log` files for fixed codes and re-emitted
as a redacted `application-events.log`; each line is fixed as
`<LEVEL padded> [<module>] <code>`, copying no raw log line, message, context, path, or
timestamp. If the input file or any of its records fails the shared text syntax or the
closed code/module/level contract, the whole source file is skipped and only an anonymous
count is incremented. Raw Cubism Core text still does not enter the preview; only anonymous
written/dropped/rotated/pruned/bytes/file statistics are kept.

## Impact

- No new third-party logging dependency is added, and no GPUI/runtime/OS types are added to
  the public logging API.
- application/Core output, file discovery, retention helpers, diagnostics preview, and
  related tests must migrate together; active code no longer keeps a JSONL writer/parser
  branch.
- `.log` is a user-supported format, not a promise of a stable third-party log parsing
  schema; machine processing uses the anonymous `diagnostics.json` or the strictly rewritten
  records in the preview bundle.
- Logging settings are first-release v1 fields and follow the repository rule to update
  schema/default/fixture/implementation directly, without adding migration or old-field
  fallback.
