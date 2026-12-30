# ADR-0016: Anonymous Diagnostics Export Contract

Status: Accepted (2026-09-01)

## Context

The Diagnostics page already aggregates runtime, input, configuration and model catalog state, but users and maintainers need a previewable file to reproduce problems. Packaging raw logs, model catalogs or input events directly would leak user paths, model identities and key contents, and would also make the export format depend on Rust `Debug` text and therefore be impossible to parse stably.

## Decision

- Generate format version 1 JSON through the settings service's strongly typed `ExportDiagnostics` command.
- The export target is fixed to `logs/diagnostics.json` in the current immutable build environment, using an atomic write in the same directory; the UI executor performs no file I/O.
- The document contains only stable runtime/input/configuration codes, anonymous counters, model source counts and the settings/config revision. Model IDs, paths, raw keys or event streams, raw configuration, timestamps and dynamic I/O text never enter the export.
- The export success state returns only the format version and byte count as a non-configuration revision in the UI snapshot; failure returns the fixed `diagnostics_export_failed` without exposing operating-system text.
- The Diagnostics page provides an export action accessible from the keyboard and via AccessKit; "no report" and the success byte count are display state and do not affect the configuration revision.
- Update diagnostics join the export as an optional `update` section, allowing only anonymous stable error codes and phase counts (started/succeeded/failed for check/download/install); when the update worker is not connected this section is `null`. Provider error codes must come from the shared `bongocat-update` catalog; unknown values are dropped at the Application boundary while the counts are still kept. Endpoints, URLs, HTTP status bodies, artifact paths, versions and signing material are not exported.
- The export additionally includes anonymous aggregate statistics for the two log owners, app-owned and Cubism Core (written, dropped, rotated, pruned, bytes and retained_files), but never reads or copies any log text, paths or Core messages.
- Format version 1 is the current complete anonymous structure; consumers must reject non-v1 and must not guess at or ignore an incompatible export format. Before the first release the fields are changed directly in the current v1, with this ADR, tests and documentation updated together, and no compatibility branch is kept for intermediate formats. Only after the first release are a new version, schema, tests and ADR established for incompatible evolution.

## Follow-up boundaries

The implementation and bounded cleanup of the application-level log writer are recorded in ADR-0017; cross-domain historical log merging, a previewer and the update system's diagnostic manifest still need separate designs.
The implementation must not relax log privacy, environment isolation or atomic-write constraints for the sake of the export.
