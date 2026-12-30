# ADR-0015: Separate UI Snapshot and Configuration Revisions

Status: Accepted

## Context

The settings snapshot needs to refresh when runtime, platform state, input diagnostics and the model catalog change. Configuration writes also need compare-and-swap to prevent stale edits in a window from overwriting background configuration. If both share one revision, a diagnostic-only change would wrongly reject a still-valid configuration edit.

## Decision

- `SettingsSnapshot.revision` is a monotonic version of UI-observable content, used only to discard stale asynchronous results and refresh views.
- `SettingsSnapshot.config_revision` is the version of the persisted configuration in the current environment; it is `None` when there is no editable configuration snapshot. After ADR-0054, a damaged configuration falls back to backup/default values, and the recovery path still enters the normal settings window; there is no recovery-only version.
- Every connected configuration/model-selection command (overlay settings, motion audio, model selection) carries `expected_config_revision`, and the settings worker compares it before calling Application to write. Overlay visibility is a runtime-only command and does not write configuration; it still carries the current config revision as a stale-view guard.
- A failed comparison returns an opaque `SnapshotOutdated` without changing runtime, the configuration file or any revision; the UI reads the latest snapshot and keeps an actionable error.

## Follow-up Boundaries

Model selection, startup items and other configuration domains continue to use `config_revision` when they adopt optimistic concurrency; pure platform/diagnostic state must not change that token. `revision` may still advance because of those state changes.
