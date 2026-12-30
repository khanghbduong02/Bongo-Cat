# ADR-0052: Shortcut gates follow their own group, and a new window-shortcut switch

Status: Accepted (2026-09-21)
Depends on: ADR-0002 (GPUI settings UI), ADR-0044 (global hotkey registration backend)

## Context

Maintainer feedback (2026-09-21): the model-behavior shortcut switch lives on the "Interaction"
page, while the binding list it controls lives on the "Shortcuts" page — a whole page apart, so users
may not realize "why do these chords do nothing when pressed?". The request is to move shortcut
switches into the "Shortcuts" page and let the two scopes each manage their own.

Facts that determine the shape of this ADR:

1. **The switch and the content it controls are not on the same page.**
   `shortcuts.model_behaviors_enabled` renders as the first item of the "Model" group on the
   "Interaction" page, while the rows of `shortcuts.model_behavior_bindings` render in the "Model
   behavior shortcuts" group on the "Shortcuts" page. Models default to off (`false`) and automatic
   assignment fills all bindings, so the normal state of a fresh install is "a column of chords on
   the page that do nothing when pressed", while the switch explaining this is on another page.
   Item 91 recorded this at the time as an "open observation" and noted that "if the maintainer
   decides the Shortcuts page needs a hint row, that is a separate UI change" — this ADR is that
   decision.
2. **The two scopes were already parallel.** The Shortcuts page consists of two titled groups
   (Window / Model), each of which is also a second-level sidebar entry. The first row of each
   group is the natural place for "the switch for this half", with no need for a third group (which
   would add another second-level entry).
3. **Application shortcuts had no gate before.** The Technical Design required that the model
   switch "must not disable application shortcuts such as `open_settings`, overlay show/hide,
   mirror, click-through or always-on-top". The maintainer asks that "the two modules each manage
   themselves", so application shortcuts need their own switch rather than being tied to the model
   switch — the original constraint is therefore kept only for the model switch.
4. **The existing gate semantics are "filter only, never rewrite".** When
   `shortcuts.model_behaviors_enabled` is off, bindings are not deleted, only excluded from the
   platform match table, so re-enabling needs no re-recording. The new gate uses the same semantics,
   which is also the premise for users accepting "off does not mean cleared".
5. **`ShortcutConfig`'s derived `Default` would be a trap.** If the new field is named with
   disable polarity (`disable_commands`), the derived `Default` happens to give the right result but
   diverges from the positive naming of `shortcuts.model_behaviors_enabled`; if it is named with
   enable polarity, the derived `Default` would classify a fresh config as "window shortcuts turned
   off". Both must be handled explicitly.

## Decision

### 1. The first row of each scope is its own "enable" switch

`shortcuts_page::ShortcutScope` gains two methods that pull all the switch knowledge into the scope
itself:

- `gate_label(language) -> &'static str`: the scope's switch title. The visible switch and the
  accessibility node read the same return value, so no second wording appears on the page.
- `is_enabled(snapshot) -> bool`: the scope's truth value in config, taken directly from
  `commands_enabled` / `shortcuts.model_behaviors_enabled`, with no negation.

`group()` puts `gate_item()` as the group's first item; the row list remains the existing custom
element. The switch titles are `Enable window shortcuts` / `Enable model behavior shortcuts`, **title
only, no description**: item 97 already made "a setting whose title says it clearly does not repeat
a description" a rule, and "Enable X" belongs to that class (maintainer's words: the title already
says enough).

### 2. Config gains the positive field `shortcuts.commands_enabled`, default `true`

- The field lives in the same section as `shortcuts.command_bindings`, and its name aligns with the
  array; `ShortcutConfig` switches to a hand-written `Default` so a fresh v1 config means "window
  shortcuts active, model behavior shortcuts inactive" — field-for-field identical to before the
  change.
- `canonicalized()` passes the field through unchanged: submitting the binding table from the
  settings page must not quietly reset it to the default.
- `shortcut_config_from_settings` in the app layer takes an extra `commands_enabled` parameter,
  supplied by the caller (`set_shortcuts`, `suspend_shortcut_capture`) from the current config.
  Recording or clearing a shortcut never turns window shortcuts back on behind the user's back.

### 3. The single implementation point for the gate is `ShortcutConfig::active_bindings`

`active_bindings` is the single projection of "bindings in effect right now" (the model side's
active-model filtering is at the same place too); the command-side gate is added there, and
neither the app layer nor the platform layer checks a second time. When off, the `commands`
projection is empty and `model_behaviors` and the bindings in config remain untouched.

### 4. Switches show the config truth value directly; no layer negates

Config, `SettingsSnapshot`, settings command, `SettingValue` and `PendingOperation` are all
positive fields (`commands_enabled` / `command_shortcuts_enabled` / `SetCommandShortcutsEnabled`),
and switches render in the "enable" direction too, so the visible switch, the accessibility node's
`toggled`, and the command the switch emits read the same boolean — there is no "did some layer
negate it" class of question. The first draft rendered switches in the "disable" direction (with
negation tucked into `is_disabled` in one place); it was replaced: both switches carry only a
title, and a direct positive value is shorter and easier to read.

### 5. Node order follows the page

The two gate nodes move from the "Interaction" page's node block to the "Shortcuts" page's node
block, inserted before each scope's rows in page order: window gate, window rows, model gate, model
rows. The row split point uses `window_shortcut_rows(...).len()`, the same row order as the page's
`row_index_offset`, tab indices and accessibility node numbering.

## Explicitly not doing

- **Not merging into one master switch.** The maintainer wants the two modules to manage
  themselves; one master switch would turn "only turn off model behavior shortcuts" into "the
  show/hide window shortcut is gone too".
- **No default values change.** Window shortcuts are on by default (turning them off would leave
  the product with no quick entry point), model behavior shortcuts are off by default (the
  deliberate narrowing recorded in item 91; this ADR does not reverse it). The two switches
  therefore have different default states (window on, model off), which is intentional and is where
  the "enable" direction is more intuitive than the "disable" direction.
- **No description rows for the two switches.** Item 97's rule: a setting whose title says it
  clearly does not repeat it.
- **Not clearing or deleting bindings when switched off.** Same as the model side: the gate only
  decides whether bindings enter the platform match table.
- ~~**No disabled-state styling for the row list.**~~ **Superseded by ADR-0053 (2026-09-21 decision
  change)**: rows are now greyed out and non-interactive when the gate is off, following the unified
  "switch gate" disabled-binding rule (see ADR-0053); the original reason ("set up chords first,
  then turn the switch on") is no longer the product direction.
- **No extra hint for "switch state and row state disagree".** The switch now sits above the rows;
  it is the hint.

## Consequences

- The first row of each group on the Shortcuts page is a switch (title-only row), followed by that
  scope's rows; the "Interaction" page no longer has any shortcut switch.
- Users can turn window shortcuts off as a whole without losing bindings. **This is new capability**:
  previously application shortcuts could only be made inactive by clearing bindings one by one
  (irreversible, and on the model side they were filled back in on the next activation).
- `shortcuts.commands_enabled: false` persists in config across restarts; restarting, switching
  models, or re-recording bindings never changes it back to `true`.
- The accessibility tree loses one Switch on "Interaction" and gains one on "Shortcuts"; the two
  gate nodes' titles share their source with the visible switches, and the nodes have no value (the
  rows have no description, so a screen reader does not read a description as a value either).
- The config copy in `spikes/config-store` needs this field synced, or its test comparing against
  the shared fixture fails (the spike is an independent workspace, outside `just check`).

## Residual risks and items to verify (must not be treated as confirmed)

1. **No assertion that "the sidebar still renders two second-level items and the body group order is
   unchanged"** — this repository's smoke does not assert layout (same limit as item 95); the group
   count and order are unchanged and rely on the component's existing mechanism and manual review.
2. **No visual confirmation**: the spacing between the switch under the group heading and the row
   list, and the wrapping of longer English titles such as `Enable window shortcuts` at narrow
   window widths, have no screenshot evidence; same for 125/150/200% DPI.
3. **Not verified on Windows on device.** The change lands in config, the app layer and the UI
   layer with no platform code changes; the `cfg(windows)` accessibility and settings-window paths
   cannot run on this machine.
4. **Recording a binding while the gate is off** is covered only indirectly by
   `the_command_gate_keeps_the_recorded_bindings_and_only_leaves_the_table` (off → table empty →
   on → restored). The combined path "recording a new chord while off" has no dedicated case.

## Verification

`the_command_gate_keeps_the_recorded_bindings_and_only_leaves_the_table`.
