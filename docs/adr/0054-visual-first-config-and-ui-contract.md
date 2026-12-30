# ADR-0054: Corrupt-config recovery collapses to back-to-back fallback; settings UI adopts a visual-first contract

Status: Accepted (2026-09-22)
Depends on: ADR-0005 (atomic config commit and backup), ADR-0053 (switch gate rules; this ADR replaces its project AccessKit tree part)

## Background

The maintainer asked (2026-09-22) to converge the current application on "a function that can be seen is a function": stop maintaining recovery windows, recovery prompts, restore buttons or restart gates for corrupt configuration, and stop treating screen readers and a project-owned assistive-technology tree as product features:

1. When the current `config.json` is usable, use it directly.
2. When the current configuration is corrupt, restore from the newest usable backup.
3. When the current configuration is corrupt and no usable backup exists, write and use the default configuration.
4. The settings windows of Development, Production and smoke must use the same visible composition; a window with "Reset preferences" in smoke but not in normal operation must no longer exist.
5. Only text and controls meant for the user define the interface; delete hidden copy, AccessKit nodes, actions, native bridges and direct dependencies that exist only for assistive technology.

"Visual-first" here describes only the current scope of the settings UI implementation. The project defines and draws only content that is visible and operable by the user; in future it does not add a project-owned accessibility tree, native bridge, hidden copy or action. Themes, localization, keyboard operation and default semantics provided by GPUI Kit itself can remain.

## Decision

### 1. Configuration fallback

`ConfigStore::load_or_default` is the single entry point for loading configuration, with fixed behavior:

- When the current v1 configuration passes full typed validation, load it as is.
- When parsing or validation of the current file fails, read this environment's own `config-*.json` from newest to oldest and use the first fully valid current v1 backup; the restored current file must be re-read and verified to match.
- When the current configuration is corrupt and no valid backup exists, atomically write the current v1 default configuration and return it.
- When the current configuration is missing, write and return the default configuration directly.
- Each stage reuses the existing writer lock, atomic replacement and corrupt-file quarantine; there is no longer an intermediate "wait for the user to click restore defaults" state.

A non-v1 current file still goes through the current v1 strict version entry point and is not an automatic downgrade or migration. This product adds no converter, alias, fallback UI or compatibility branch for old Tauri/Pinia, intermediate development versions or unknown future versions.

### 2. The settings window has no configuration recovery UI

- Do not create a recovery-only settings window, a restricted runtime or an application operational gate.
- Do not show window-level, page-level or group-level configuration recovery prompts.
- Do not provide a `RestoreDefaultConfiguration` button, command, snapshot field or "restart required after restore" flow.
- `ExportDiagnostics` and the backup-directory open ability can remain as troubleshooting entry points, but must not grow a configuration recovery page again.
- Successful loading, backup restoration and default fallback all return to the normal startup path; normal shutdown and restart semantics are unchanged.

### 3. The visible composition of the settings window must be the same

- Development, Production and smoke use the same settings window view and the same pages, groups and buttons.
- Smoke triggers navigation, theme and window checks through test seams, and must not create differences by hiding or additionally rendering user controls.
- If the update entry point is injected by the application, smoke must also inject an equivalent callback so its visible composition matches the product; whether smoke actually starts a network update is not part of the visible-composition condition.
- When a visible button or group is added later, the product window, development smoke and release smoke must all receive it at the same time; when visible content is removed later, all three must stay consistent as well.

### 4. Assistive-technology scope of the settings UI

- The settings UI is visual-first: the project only defines and draws content visible and operable by the user.
- `bongocat-ui` and `bongocat-platform` do not maintain a project-owned AccessKit tree, accessibility adapter, native view bridge, assistive-technology action channel, hidden labels or only-for-assistive-technologies copy.
- Apart from `gpui-kit`'s transitive implementation, the workspace does not directly depend on `accesskit`, `accesskit_macos` or `accesskit_windows`.
- Keyboard behaviors that remain include tab order, visible focus, Enter/Space activation and Escape cancellation; visible controls and `gpui-kit` default capabilities carry these, without duplicating a separate assistive-semantics state.
- Tooltips serve visible interaction such as mouse and touch; if copy exists only so a screen reader can read it, do not write it.
- ADR-0053's "visible row, AccessKit tree and mutator are three layers from one source" narrows to "visible row and mutator are from one source `SettingGate`"; if GPUI carries its own semantics, its components decide them and the project establishes no contract for them.

### 5. Documentation contract

When implementing or reviewing the settings UI in future:

- First ask "can the user see it and can the user operate it"; implementations that cannot be seen are deleted by default.
- Do not treat screen reader, VoiceOver, Narrator, UIA, AX tree or Accessibility permission as a feature-completion condition.
- Do not add `*_accessibility`/`*_a11y` modules, hidden `Status` nodes, `supports_click` contracts or screen-reader smoke to project code.
- Do not treat semantics that `gpui-kit` may carry internally as BongoCat's business contract.
- For a new visible feature, keep only the minimum state and tests needed to implement the feature; do not pre-build recovery UI, assistive bridges or cross-layer protocols.

### 6. macOS foreground windows and the background Dock preference

- While the settings or update window is open (including minimized), always use `Regular` and show the Dock icon; the cat window is managed by an independent overlay and is not counted in GPUI's ordinary window list.
- `system.show_dock_icon` keeps its current field and default value, and decides only the Dock visibility state after all ordinary windows are closed. The UI copy is "Always show Dock icon"; turning the switch off inside the settings window does not switch to `Accessory` and does not affect window content.
- Reuse the ordinary-window open entry point and close callback to compute the mode, instead of remedying mode-switching side effects by enumerating native windows, re-showing windows or restoring focus. A failed open restores background mode; a failed config commit restores the old preference.

## Consequences

- The ordinary path for corrupt configuration converges to "backup first, otherwise defaults", with no extra window or user action.
- The visible windows of production, development and smoke are identical; button differences no longer come from the run mode.
- Project-owned accessibility code, hidden copy and direct AccessKit dependencies are deleted; `gpui-kit` may still use its internal default semantics transparently.
- Automated tests continue to cover visible features, input, configuration and smoke; they no longer prove UI completion with assistive-tree assertions.

## Explicitly not doing

- Do not delete operating-system or GPUI assistive capabilities; only do not list them as BongoCat's own UI contract.
- Do not delete themes, localization, keyboard navigation, visible focus or tooltips.
- Do not keep recovery windows, recovery state, assistive bridges, feature flags or empty modules ahead of time because "they might be needed later".
- In future, do not add accessibility trees, native bridges, hidden copy or actions to project code in the settings UI.

## Verification

- `bongocat-config`: valid current configuration, valid backup priority, fallback to defaults when no valid backup exists.
- `bongocat-app` / `bongocat-ui`: no recovery-only window, no configuration recovery command or snapshot field.
- The Settings window of Development, Production and smoke shows the same pages and update-entry composition.
- Neither the workspace nor `spikes/` contains project-owned `accessibility` or `accesskit` modules, nodes or direct dependencies any more. The AccessKit bridge, action channel and hidden `Status` nodes that `spikes/gpui-settings` built itself were deleted with this ADR; its CI smoke became a pure lifecycle check, and the Windows side no longer drives the probe with UI Automation.
