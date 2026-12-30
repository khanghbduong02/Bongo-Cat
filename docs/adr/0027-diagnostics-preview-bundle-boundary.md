# ADR-0027: Diagnostics Preview Bundle Boundary

Status: Accepted (2026-09-06); revised 2026-09-24 by ADR-0064 for the application event
input and output format

> Later revision (2026-09-23): after ADR-0054 the settings UI no longer uses AccessKit
> semantics as the current contract; the "AccessKit semantics" acceptance in this
> document should be understood as historical evidence from that time, and the current
> standard is visible copy and typed results.

## Context

`diagnostics.json`, defined by ADR-0016, is an anonymized summary written atomically in
the current environment. It is enough to show aggregated state for runtime, input,
configuration and log owners, but it does not let maintainers view bounded history of
application lifecycle codes. Copying all of `logs/` directly is not acceptable: Cubism
Core messages cannot be treated as stable records free of user content, and file names,
paths and future log owners must not enter the export implicitly.

## Decision

- The preview bundle is the fixed `diagnostics-preview.zip` inside the current immutable
  environment's `logs/`. It is a format version 1 ZIP container with fixed content paths
  `manifest.json`, `diagnostics.json` and `application-events.log`; archive entries carry
  no host absolute paths, environment roots, timestamps, model IDs or arbitrary
  user-provided names.
- The package writer enumerates only strict `application-YYYY-MM-DD.log` and
  `application-YYYY-MM-DD.<generation>.log` regular files, and validates fixed-width UTC
  timestamps, level, module, stable code, message and bounded context syntax using the
  shared strict text parser in `bongocat-log`. Legacy JSONL and `cubism-core-*.log` are not
  application event sources and do not trigger a compatibility reader.
- Every code must come from the app-owned closed catalog, the module must equal the
  code's fixed component, and the level must equal the code's fixed severity. If any
  record is unknown, corrupt, or fails UTF-8/size/regular-file checks, the entire source
  file is skipped and the anonymous `skipped_source_files` counter is increased; records
  are not copied from a partial file. If the directory itself cannot be enumerated, the
  entire export fails closed instead of pretending to be an empty preview.
- Each rewritten event is fixed as `<LEVEL padded> [<module>] <code>\n`. The output
  contains no source timestamp, fixed or dynamic message, context, raw line, source path
  or model identity; therefore `application-events.log` keeps the readability of the old
  component/level/code while not copying log bodies or nearby user data into the support
  bundle.
- Cubism Core raw `.log` files and Core messages never enter the preview bundle. Core's
  retained-file/byte and written/dropped/rotated/pruned aggregate values continue to be
  represented only by ADR-0016's `diagnostics.json`. If Core historical content is to be
  exported in the future, a provable fixed structure and a new ADR must be defined first;
  path-keyword scrubbing cannot be reused as authorization.
- The ZIP is created under the current environment's `logs/` as a private same-directory
  staging file; after all entry size, count and structure validation completes, `flush`/
  `sync_all` and atomically replace the target. Cancellation, parsing, writing, syncing or
  replacement failure must delete this staging file and keep the previous valid preview;
  Unix restores `0700`/`0600` for directories/files respectively, Windows uses the current
  profile ACL.
- The package format remains first-version v1; before the first release, fields can be
  adjusted directly across manifest, writer, fixture and tests without adding any
  compatibility reader or migration. Only after the first release are new versioned
  formats and ADRs established for incompatible evolution.
- The UI executor calls only the typed export command. The UI shows stable result code,
  format version, entry count and bytes; it does not enumerate logs or extract archives
  directly. Failures must not show OS text, paths, archive entries or log bodies.

## Verification

- Unit tests cover active/rotated fixed file names, fixed entry names, strict text record
  reserialization, all catalog codes, unknown/mismatched module/level/code, malformed
  timestamp/delimiter, whole-file skipping, legacy JSONL/Core exclusion, and that
  paths/context/messages/timestamps do not enter the output.
- Transaction tests cover successful atomic replacement, parse/write/sync/replace failure
  cleanup, preservation of an existing preview, symlink/non-regular source rejection,
  directory enumeration failure, and Development/Production directory isolation.
- Settings/UI contract tests cover typed result, pending/error/retry, and do not show
  dynamic paths or archive content. Windows/macOS release smoke verifies owner-only
  storage, real application event rewriting and that the preview bundle can be opened by
  system tools, but does not need to upload raw logs or read them back into the product
  runtime.

## Later Boundaries

This ADR does not implement remote upload, Core history export or a support endpoint. The
concrete archive writer lifetime must be recorded in the implementation commit; before
complete verification, the Phase 7 log export gate remains unchecked.

The first writer uses `zip = 9.0.2` (MIT, `zip-rs/zip2`, Rust 1.88+), exactly pinned with
default features disabled, writing only standard `Stored` entries; it provides no
encryption, compression or archive extraction. The replacement boundary is a maintained
Rust crate that can likewise write and verify this fixed v1 ZIP entry set on both
platforms, without changing this ADR's privacy/atomicity constraints.
