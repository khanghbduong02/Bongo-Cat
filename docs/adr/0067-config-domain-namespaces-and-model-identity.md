# ADR-0067: Configuration domain namespaces and full model identity

- Status: Accepted
- Date: 2026-09-25
- Scope: `config.json` v1, settings protocol, Application/runtime shortcut boundary, schema/fixtures

## Background

The initial BongoCat configuration put state from different domains into the overly broad `application` and `model` sections: system integration and update policy had no clear home, input and overlay performance fields sat in the model section, model sources used `preset`/`installed`, and the selected model was represented by two fields that could each be missing independently. This caused these problems:

- `model.maximum_fps` looked like a model property, but the overlay and runtime frame scheduler actually consume it;
- `model.release_fallback_timeout_ms` looked like model behavior, but it belongs only to keyboard input reliability;
- `application.show_*` and `application.check_for_updates_*` belong to different domains;
- `installed` describes a storage implementation and cannot express the model source the user sees;
- a standalone `model_id` cannot distinguish a built-in model and an imported model with the same id, so shortcuts could target the wrong model;
- `overlay.visible` is session state and must not be treated as a user preference that survives restarts.

## Decision

The current v1 adopts the following domain structure directly, with no legacy field aliases, migrations or compatibility conversions:

```text
schema_version
appearance
overlay
input { gamepad }
logging
model
shortcuts
system
updates
```

The specific rules are:

1. System entry visibility lives in `system.show_taskbar_icon` / `system.show_status_icon`; automatic update policy lives in `updates.check_automatically` / `updates.check_interval_hours`.
2. `overlay.maximum_fps` belongs to the overlay/runtime; gamepad dead zones belong to `input.gamepad.stick_dead_zone` / `input.gamepad.trigger_dead_zone`. `input` has no `keyboard` namespace: the release of captured keyboard keys is determined by reliable `KeyUp`, state reconciliation and lifecycle `Reset`, and there is no configurable timeout to assign (ADR-0004).
3. Model sources are unified as `imported` / `built_in`. The configuration fields are `model.imported_models` and `model.built_in_models`; model-store internals such as `InstalledModel`, `ModelOrigin::Installed` and `ModelOrigin::Preset` remain technical-layer vocabulary and are not serialized directly to configuration.
4. The selected model is one nullable complete object: `model.selected_model: null` or `{ "id": "...", "source": "imported" | "built_in" }`. The `model` of a model behavior shortcut must also store the same complete identity, not just the id.
5. Shortcut configuration fields are `shortcuts.command_bindings` and `shortcuts.model_behavior_bindings`, with two independent gates `shortcuts.commands_enabled` and `shortcuts.model_behaviors_enabled`. Active model projection and conflict detection are scoped by full model identity.
6. `overlay.visible` is removed from `config.json`. Visibility is session state in the runtime snapshot: every new process starts visible, and hiding lasts only until the process exits; the runtime/settings snapshot still carries `overlay_visible`.
7. Random behavior uses `model.random_behavior.mode` and `model.random_behavior.interval_seconds`, keeping the existing ranges and defaults; the gate field was changed by ADR-0072 to the `off` value of the mode enum.
8. Model response source gates use `model.ignore_keyboard` and `model.ignore_gamepad`; they belong to model interaction presentation, not to `input` capture/dead-zone configuration. The gates apply only to model input projection and must not disable reliable input, pressed-state recovery, diagnostics or independent shortcuts. The three model input ignore switches can each be toggled by the application shortcut targets `toggle_ignore_mouse_input`, `toggle_ignore_keyboard_input` and `toggle_ignore_gamepad_input`; these targets still go through the settings service's typed handoff and revision-checked persistence.

## Consequences and boundaries

- Rust types, JSON Schema, defaults, fixtures, Application mapping, settings snapshot, platform shortcut targets and runtime origin projection must use the same names.
- Full model identity must flow through configuration compilation, platform registration and the Application dispatcher; the runtime snapshot exposes the current model's storage origin, and the dispatcher compares both id and origin before triggering behavior.
- Corrupted configuration still follows the existing "latest valid backup → default configuration" rule. Old development configurations are not converted automatically; structurally incomplete files follow the existing strict v1 parsing/recovery boundary.
- Technical types such as `InstalledModel` do not get renamed because of this user-facing naming change; only configuration and settings-facing source vocabulary use `imported` / `built_in`.

## Verification

- `shared/config/config.schema.json` and 31 config fixtures pass Draft 2020-12 validation.
- `cargo test -p bongocat-config` covers default round-trip, unknown field rejection, full model identity, nested ranges and the fixture manifest.
- `cargo test -p bongocat-app --lib` covers configuration-to-runtime, shortcut identity propagation, visibility session semantics and restart boundaries.
- The standalone `spikes/config-store` contract and workspace tests confirm the Rust implementation matches the shared fixtures.
