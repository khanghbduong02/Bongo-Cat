# ADR-0017: Bounded Application Logging

Status: Accepted (2026-09-01); text format, filtering and unified retention revised by ADR-0064 on 2026-09-24

## Background

BongoCat needs diagnosable application lifecycle records, but must not write keys, paths, clipboard contents, configuration/model bodies, URLs, keys/credentials or user file content into logs. Cubism Core callbacks only cover the vendor boundary and cannot replace application-level logging; unbounded file growth would also break environment isolation and stability acceptance. The early implementation used JSONL and two separate writers; ADR-0064 changed the output to plain text and made the application and Core share one writer policy.

## Decision

- `bongocat-app` owns the app-owned `ApplicationLogHandle`; business calls can only submit a module, stable code, fixed message and bounded safe context from a closed event catalog. Paths, raw keys, clipboard, configuration/model bodies, dynamic OS error text and keys do not enter the logging protocol.
- The application and Cubism Core use the same `bongocat-log` UTF-8 single-line text writer, level filtering, UTC-day rollover, single-file size guard, directory total/file-count budget and retention; the two streams remain separate so support staff can tell product events from vendor callback messages.
- File names are fixed as `application-YYYY-MM-DD.log` / `cubism-core-YYYY-MM-DD.log`; rotated segments use `.<generation>.log`. A single file splits after reaching 1 MiB; both log types together hold at most 8 MiB/32 files, the current UTC day's active file is always kept, and the oldest rotated files that are expired or over budget are deleted first.
- The current v1 `logging.level` accepts `error`, `warn`, `info`, `debug`, `trace`, defaulting to `info`; `logging.retention_days` accepts `1..=30`, defaulting to `7`. Settings are persisted atomically first, then the shared controller updates immediately and prunes old files allowed for deletion; no rotation mode, file size or directory capacity setting is provided.
- Cubism Core callbacks copy at most 512 bytes into a non-blocking queue with capacity 128; only the dedicated Rust worker calls the shared writer. Callbacks do no formatting or file I/O; callback-slot contention, queue full and late records after stop only increment anonymous dropped counts. Shutdown unregisters the callback first, then rejects new records, drains the queue and joins the worker. Core callbacks have no trusted severity, so raw messages are always filtered as `debug`; actual Core/renderer failures are recorded by the app owner as stable `error`/`warn` events.
- Application startup creates `application-running.marker` inside the environment's log directory.
  The v1 marker contains only a schema version and one fixed phase: `running`, `shutting_down`, or
  `panicked`; it is flushed before services start and is removed only after runtime/audio shutdown
  and the `shutdown_completed` event. The next startup classifies a leftover marker anonymously as
  forced/unknown, shutdown interrupted, or panic, then immediately overwrites it with a new
  `running` marker. This preserves diagnosis without recording payloads or paths and prevents a
  stale marker from causing a repeated recovery loop.
- Diagnostics export includes aggregate counts for the fixed application event codes and a saturated
  application-plus-Core retained-byte/file summary, alongside separate anonymous source counters, as
  part of its current format version 1. Consumers must reject non-v1 data rather than guessing. The
  export never embeds raw log records, panic payloads, paths, key values, or user file content.
- Diagnostics preview is also constrained by ADR-0027/0064: it only rewrites closed codes from strictly named, parseable application `.log` sources and does not copy original log lines; raw Core messages never enter the preview.

## Verification

`bongocat-log` unit tests cover level ordering, the shared controller, UTC-day rollover, 1 MiB rotation, configured retention, the directory-level 8 MiB/32 file budget, unknown-file/symlink isolation, the strict text parser and owner-only permissions. `bongocat-app` covers the fixed event catalog, panic sanitization, running marker classification, shared filtering/retention and sanitized preview; `bongocat-live2d` covers Core callback contention, queue saturation, shutdown drain, text writing and cross-writer prune statistics. macOS Development release smoke has verified diagnostics-export fixed entries, panic=abort recovery and the settings-window lifecycle; a separate bounded normal run timed out on its latest local attempt and left an unclean marker, which still needs review. Windows release smoke and complete dual-platform evidence are still pending release gates.

## Later Boundaries

Remote upload, Core message export and a third-party stable log schema are outside this ADR. `.log` is for users and support staff; when machine processing is needed, use the anonymous `diagnostics.json` or a strictly rewritten preview entry.
