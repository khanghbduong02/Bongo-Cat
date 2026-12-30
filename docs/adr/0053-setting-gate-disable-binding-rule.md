# ADR-0053: Unified disabled-binding rule for "switch gates" and the settings they control

Status: Accepted (2026-09-21; the project AccessKit tree part is superseded by ADR-0054)
Depends on: ADR-0052 (shortcut gates follow their own group), ADR-0054 (visual-first UI)

## Context

Maintainer request (2026-09-21): when either of the Shortcuts page's two gate switches
(`Enable window shortcuts` / `Enable model behavior shortcuts`) is off, all settings in its scope
should automatically be disabled (greyed out and non-interactive), following the existing behavior
where the "Hide on mouse hover delay" switch disables the delay row; and this class of "switch
controls settings under it" scenario should converge on one unified standard, so future switches do
not each hand-write the disable logic again.

Facts that determine the shape of this ADR:

1. **The reference implementation is itself scattered logic in three layers.** The hover-hide-delay
   disable rule is expressed in three places: `.disabled(!hover_hide_delay_available)` in the
   rendering layer, `disabled || !hover_hide_delay_available` in the accessibility layer, and the
   guard in the mutator `adjust_overlay_hover_hide_delay`. All three judge the same thing, yet none
   of them names it — when a third gate shows up, each would write it again and start drifting.
2. **ADR-0052 explicitly decided the opposite direction.** Its "Explicitly not doing" section said
   "no disabled-state styling for the row list", because users may want to lay out chords first and
   then turn the switch on. The maintainer's current request directly overrides that; per the
   working agreement, this ADR explicitly supersedes that entry rather than leaving two contradictory
   documents. The rest of ADR-0052 (one positive switch per group, project-only without clearing,
   `active_bindings` as the single implementation point, no negation along the whole chain) all
   stays unchanged.
3. **Custom rendered rows must assemble "disabled" themselves.** Packaged fields
   (`SettingField::switch` etc.) get greying and non-interactivity handled together by
   `SettingItem::disabled`; shortcut rows are custom elements in `SettingItem::render`, where
   `opacity(0.5)` only greys them out while `on_click` / `on_key_down` handlers are still
   registered and hit-testing still works (gpui-kit's disabled projection does not swallow events).
   "Non-interactive" must be implemented by no longer registering handlers — exactly the half that
   is easiest to miss.
4. **Two sources of "disabled" are orthogonal.** Structural edit blocking (no snapshot, config
   unavailable, model import in progress) and the gate being off are two independent booleans; the
   rendering layer and the guard layer must combine them into the same value. If each layer judges
   once, missing a source in either produces "looks grey but can still be changed" or "clickable but
   the request is rejected" inconsistency.
5. **`pending` must not enter the gate.** The in-flight flag flips on every save round trip; wired
   in, the whole page would brighten and dim on each control change and read as the page refreshing
   (an earlier iteration of ADR-0052 already hit this: d4f0155f).

## Decision

### 1. Unified mechanism: `window::setting_gate::SettingGate` in `bongocat-ui`

Each "switch gate" scenario constructs a `SettingGate::new(editing_blocked, enabled)`, where
`enabled` is the switch's config truth value (positive, not negated) and `editing_blocked` is true
only when structural editing is impossible (not including `pending`). The rules are fixed by two
methods:

- `disables_switch()` = `editing_blocked` — **a switch is never disabled by its own state**,
  otherwise a gate that is off could never be turned back on;
- `disables_controls()` = `editing_blocked || !enabled` — the disable condition for gated controls.

Three inherent properties are written into the module docs and apply to every scenario:

- **A gate only projects availability; it never rewrites the gated value**: re-enabling the switch
  restores the user's original value with no re-recording (consistent with ADR-0052's "filter only,
  never rewrite").
- **`pending` does not enter the gate**: the header status bar is the save indicator.
- **All three layers read the same gate value**: the visible row, the accessibility tree (disabled
  and not clickable/focusable), and the mutator guard must share one source, so that "operating on a
  tree rendered before the switch flipped" also has no effect.

### 2. How new scenarios plug in (standard flow)

1. Define a positive predicate that reads the switch truth value from the snapshot (such as
   `ShortcutScope::is_enabled`, `hover_hide_delay_applies`), reused along the whole chain without
   negation;
2. Construct a `SettingGate` per gated group when rendering;
3. Switch rows use `disables_switch()`, controlled rows use `disables_controls()`: packaged fields
   use `SettingItem::disabled(...)`; custom rows **grey out the entire row (label together with
   controls, matching `SettingItem::disabled`'s whole-row greying for packaged fields — what is
   disabled is "this setting", not only the control)** and stop registering interaction handlers;
4. Accessibility nodes report disabled for controlled rows and do not add `clickable().focusable()`;
5. Mutators guard with the same predicate.

### 3. Landing on the Shortcuts page

- `ShortcutScope::for_target(target)` is the single mapping "target → the scope that gates it"
  (Command → Window, ModelBehavior → Model); the rendering layer, accessibility layer and mutators
  all get the predicate through it instead of matching the target type themselves.
- Each group constructs its own `SettingGate` when rendering (`editing_blocked` shared, `enabled`
  from its own `is_enabled(snapshot)`); rows **grey out the entire row (label together with
  controls)**, and the capture and clear buttons no longer register `on_click` / `on_key_down`.
  Whole-row greying matches `SettingItem::disabled`'s handling of packaged fields (title,
  description and controls all at 0.5 opacity), so the two kinds of rows are indistinguishable
  visually.
- `sync_shortcut_row_focus` decides tab stops by the same predicate, and cancels a capture still
  attached to that scope's target after the gate flips (same mechanism as "target leaves the row
  order cancels capture"); `finish_shortcut_capture_if_valid` guards again, so a gate that closes
  mid-capture ends the capture rather than writing a binding invisible in the UI.
- `begin_shortcut_capture`, `begin_shortcut_capture_from_accessibility` and `clear_shortcut` add
  the same guard: besides the structural check (`shortcut_commands_available`), also judge the
  target scope's gate truth value.
- The hide-on-hover-delay row reads the same rule: `SettingGate::new(editing_blocked,
  hover_hide_delay_applies(..)).disables_controls()`, sharing its source with the mutator guard and
  accessibility node. **Behavior difference**: during structural edit blocking (import in progress
  etc.) that row is now greyed out too — previously it only followed the switch; this is a direct
  result of the unified rule and aligns with the existing early return of its mutator
  `set_overlay_hover_hide_delay_value`.

### 4. Corresponding revision to ADR-0052

The "no disabled-state styling for the row list" entry in ADR-0052's "Explicitly not doing" is
superseded by this ADR (maintainer decision change on 2026-09-21); the reason noted in that entry
("set up chords first, then turn the switch on") is no longer the product direction. The rest of
that ADR's decisions are unaffected.

## Explicitly not doing

- **No change to runtime projection semantics.** The single implementation point for the gate is
  still `ShortcutConfig::active_bindings`; this ADR only aligns the UI layer's availability
  projection with the same switch truth value. Config, command channel and platform table are
  unchanged.
- **Not clearing or rewriting bindings when the gate is off.** Greying out is only a UI projection;
  the persisted config is untouched.
- **Not counting `pending` in the gate.** Prevents whole-page brighten/dim refreshes; the save
  indicator lives in the header status bar.
- **Not rewriting disabled styling for packaged fields.** `SettingItem::disabled` already handles
  greying and non-interactivity for fields together; the unified mechanism reuses it rather than
  drawing its own.
- **No hint row when a switch is off.** The switch sits right above the controlled rows; greying is
  the hint (continuing ADR-0052's position).

## Consequences

- When the Shortcuts page's two gates are off, the rows of their scopes **grey out entirely** (label
  together with controls) and are non-interactive; accessibility nodes report disabled and
  non-focusable; keyboard Tab skips these rows; capture/clear requests triggered through assistive
  technology are rejected by the guard.
- While a gate is off, bindings in that scope can no longer be recorded or cleared through the UI
  (ADR-0052 deliberately kept that path; this ADR narrows it). Paths bypassing the UI (editing the
  config file directly) are unaffected; the config layer never filters or rewrites bindings.
- The hover-hide-delay row and the two shortcut groups share one rule and one implementation; new
  gate scenarios plug in by the flow in section 2.
- Flipping the gate mid-capture cancels the capture and restores the platform table
  (`resume_shortcut_capture`), leaving no dangling recording session.

## Residual risks and items to verify (must not be treated as confirmed)

1. **Not verified on Windows on device.** All changes are in `bongocat-ui`, with no platform code,
   but the `cfg(windows)` accessibility and settings-window paths cannot run on this machine.
2. **No layout/visual assertions.** The greying effect (`opacity(0.5)`, matching the existing
   `editing_blocked` disabled state) depends on the component mechanism and manual review; no
   screenshot evidence at 125/150/200% DPI.
3. **Accessibility-tree gate behavior is covered only by node attribute assertions**; actual screen
   reader behavior (VoiceOver/Narrator announcing disabled buttons) was not tested.
4. **Narrowing "recording while off"** means users who like to "lay out keys first, then open the
   gate" lose that path; if feedback needs it back, capture rows can be loosened separately outside
   `disables_controls()` — that is a separate decision and is not pre-implemented.

## Verification

See the cases around `disables_controls()` and the verification status recorded in ADR-0052.
