# ADR-0083: Triggering the same expression again can turn it off

Status: Accepted (2026-10-06)
Supplements: ADR-0079 (optional-read convention for new configuration fields), ADR-0030 (implementation decision ladder)
Requirement: Issue #1109

## Background

Issue #1109 reports: after triggering an expression, triggering the same expression again has no effect — the expression stays until another expression is triggered or the model is switched. In the Mver version, clicking the same expression again turns it off and returns to the model's default expression; the current version lacks this ability.

This is not a missing "clear expression" action, but **the default expression has no entry point**. `RuntimeRenderer::evaluate` runs
`restore_parameter_defaults()` and then `apply_expression_layers()` every frame, so "return to the default expression" in the renderer is
"no expression layer is active"; but the only product events that can clear the layers are switching models or shutdown, and neither is a choice
a user can make casually. So a user who wants to remove the expression just shown can only switch to another model and back.

Mver's behavior is "click a second time = turn off", but the issue also explicitly says not to copy it directly: current users are already used to a repeated trigger simply re-applying the same expression, and reusing the old behavior would make the two semantics incomparable. So this is a **configuration option, not default behavior**.

## Decision

### 1. `model.toggle_repeated_expression` is the only switch, off by default

Placed in `ModelConfig`, as a `bool`, default `false`, positive semantics; the settings page presents it as "Turn off an expression when triggered again",
right next to "Remember the last expression used per model".

The default `false` is to avoid changing any existing user's screen: this is an observable behavior difference introduced only by an explicit choice.

The field carries `#[serde(default)]`, for the same reason as `model.show_all_pressed_keys` (ADR-0079 §1): the v1 parsing entry point is
strict, and a required new field would make every `config.json` written before that field existed fail to parse, go through the "newest valid backup →
default configuration" recovery flow and lose the user's settings. An old document missing the field reads `false`, which is the behavior before the upgrade.

It is an **independent switch**, not a value or second field of `remember_last_expression`: the two answer different questions — one
is where the model starts (remembering the last face), the other is what a repeated trigger does. Combining them into one enum would make the combinations "remember but do not
toggle" and "toggle but do not remember" both inexpressible.

### 2. The decision is in the runtime, because that is where the active expression is known

Both trigger sources converge on the same `RuntimeCommand::SetExpression`: the play button on each expression row in the settings window goes through
`Application::set_expression`, and shortcuts go through `trigger_shortcut` after `ShortcutAction::SetExpression`.
Only the runtime holds both `active_expression` and `renderer`. Putting it in Application would require copying "the currently active expression"
into Application session state, which duplicates a runtime fact outside it.

`ModelSettings` gains `toggle_repeated_expression`, projected from configuration by `config_projection::model_settings_from_config`,
so this field takes the same `SetModelSettings` path as other model settings. The settings page's
`SettingsCommand::SetModelSettings` branch includes this value from configuration when building runtime settings, so it is not reset when the user changes another
model setting.

Command semantics: when the requested expression equals the current `active_expression`, the command becomes "turn off" — `renderer.clear_expression`
starts fading out all layers without pushing a new layer, and `active_expression` is cleared. When they differ it is the ordinary path, unchanged down to the letter.

### 3. The turn-off action does not write "remember the last expression used"

`user_expression_memory` is written only in the "apply" branch. The user is undoing a choice; remembering the expression just turned off would make it
come back on the next start, or when switching back to that model, in the name of "the user selected it". So after turning off, `last_expressions` stays unchanged,
and what is remembered is still the face the user last chose to put on.

This is another reason it is an independent switch: the meaning of memory ("what the user chose") and the behavior of the switch ("what a repeated trigger does")
must be decoupled on this turn-off path.

### 4. Random playback does not participate

The random selector plays directly through `renderer.set_expression` and does not go through the command queue — this is the same existing boundary as "automatic selection cannot enter
the memory set" (`SetExpression` is the sole criterion for "user-initiated"). With the switch decision in the
command branch, random playback is naturally excluded and needs no extra gate.

### 5. "Restore the last expression" is not read as a repeated trigger

`restore_remembered_expression` sends `SetExpression` after `prepare_model` / `select_model`. While
`pending_model` is non-empty, the worker defers all commands except `Shutdown` and `ApplyInput`
(`crates/bongocat-runtime/src/worker/mod.rs`), and `active_expression` is cleared when the model commits, so
when the restore command runs, `active_expression` is definitely `None` and cannot equal the requested expression.

This is not a newly added guarantee but **an invariant that must be pinned**: if someone stops clearing `active_expression` on model switch,
or stops deferring commands, users with the switch on would see "the expression just restored turns itself off immediately".

## Consequences

- With the switch on, triggering the currently active expression again fades back to the model's default expression; with it off, behavior matches pre-upgrade down to the letter.
- The renderer adds no model state: `clear_expression` reuses the same fade-out path already used by "replace", just without pushing a new
  layer; remaining layers are dropped by the existing `evaluate` retain according to the fade-out duration each clip declares.
- The settings page gains one switch row, one revision-checked command, one client method and one snapshot field;
  `SettingsModelSettings` is unchanged, so this switch is not overwritten by other model settings.
- All automated contracts land on the real implementation:
  - `bongocat-runtime` render layer (`clearing_the_expression_stack_returns_the_model_to_its_default_face`,
    `clearing_twice_is_the_same_as_clearing_once`,
    `clearing_without_an_active_model_reports_nothing_to_close`) reads model parameters rather than the render snapshot
    — breathing and blinking move most of the model every frame; only parameters written exclusively by the expression can tell whether the expression is still active;
  - `bongocat-runtime` worker (`a_repeated_expression_is_applied_again_while_the_toggle_is_off`,
    `a_repeated_expression_turns_itself_off_while_the_toggle_is_on`,
    `the_toggle_does_not_reach_the_automatic_expression_picker`,
    `a_restored_expression_is_never_read_as_a_repeat`) pins both states, that turning off does not write memory, that random playback is unaffected,
    and that restoration is not read as a repeat;
  - `bongocat-app` (`the_expression_toggle_is_one_switch_that_reaches_the_runtime_and_the_document`)
    runs the full "switch → configuration + runtime settings → expression trigger" path and confirms the memory set is unchanged;
  - `bongocat-ui` (`the_expression_toggle_switch_sends_its_own_command`) pins that it is its own row, its own
    command, and does not move the adjacent memory switch along with it;
  - `bongocat-config` (`a_configuration_written_before_the_expression_toggle_still_loads`,
    `the_expression_toggle_defaults_to_off_and_is_independent_of_the_memory_switch`) deletes the field from the serialized
    current default to simulate the bytes of an old document.
- The shared fixture update touches only `shared/config/fixtures/default.json`: the new field is optional, and the other 48 fixtures
  keep having no such key, which is exactly the "old documents still load" they exist to verify.
- No real-machine verification was run: only `just check` and validation scripts under `tools/` were run on this machine (macOS); no macOS or
  Windows real-machine smoke was done. The look of fading back to the default expression needs real-machine confirmation.
