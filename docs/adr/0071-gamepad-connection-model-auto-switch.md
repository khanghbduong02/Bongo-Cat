# ADR-0071: Gamepad-Connection Model Auto Switch

Status: Accepted (2026-09-26)

## Context

The model library is divided by input mode into three kinds: `standard`, `keyboard`, and `gamepad`. When the user switches between a gamepad and keyboard/mouse, they have to go back to the model library and pick a model by hand; the legacy version had no such capability, and this is new product behaviour added by maintainer decision.

Three constraints mean it cannot be a UI-only behaviour:

- Model loading is blocking file and GPU work that the UI executor does not perform; model switching must also go through the prepare → validate → commit two-stage commit, which only the Application owner can start.
- The source of truth for gamepad connection state is the runtime's `InputState`: it handles reliable `GamepadConnected`/`GamepadDisconnected` by connection generation and clears them on Reset. The layer above can only read its `connected_gamepad_count`; there is no second decision chain.
- Config writes belong exclusively to the settings service worker; the platform layer must not change overlay or settings state directly.

So a complete path is needed: "who observes, who decides, who writes", rather than polling on the settings page.

## Decision

- The config is `model.gamepad_auto_switch`: `enabled` (default `false`), `connected_model`, and `disconnected_model`. Both targets are either a complete `ModelIdentity` or `null`; `null` is the default, meaning "the model last used in that input family".
- The page position is the end of the Gamepad group under Input & interaction: the gate switch sits immediately above the two dropdowns it controls, and the group's existing ignore-gamepad-input and stick/trigger dead-zone controls keep their original order.
- The first option of both dropdowns is always "last used gamepad model / last used non-gamepad model"; the remaining options include only models truly available for that state: the connected direction lists only `gamepad` models, the disconnected direction lists only other modes, and both list only `Ready` entries. A configured target that is no longer selectable (the model was deleted or is invalid) is appended at the end under the model's own display name, so the control is not blank and the user can see what the setting points at.
- "Last used" is Application session state, not configuration: after every successful model activation, the model is recorded into the family matching its input mode. Manual selection and automatic-switch activations are treated the same, because this memory describes "what was once on screen", not "who asked for it". If the user has never used a family, that direction has no target and no switch happens.
- The observer is the product frame source: it already reads the runtime snapshot every frame, so when `connected_gamepad_count` changes across frames from "0 ↔ >0" it sends one `GamepadConnectionChanged` to the settings client. The first frame only establishes a baseline; a connection already reported by the system forms a real transition after that. If sending fails (queue full), the pending state is kept and retried on the next frame.
- `GamepadConnectionChanged` carries no state. When the settings service handles it, it re-reads the runtime's `connected_gamepad_count`, so duplicate, late, and re-sent notices all land on the same result; there is no path that switches based on a stale observation.
- The decider is the settings service worker: when the gate is off, the direction has no target, or the target is already the current model, it does nothing; otherwise it reuses the existing `Application::select_model`, so config commit, behaviour shortcut assignment, failure rollback, `selected_model` persistence, and two-stage commit semantics match manual user selection exactly. There is no second switching path.
- An automatic switch is an ordinary model selection, so its result goes into `model.selected_model` and the model the user last saw is restored after a restart. When an imported model is deleted, the session memory for that model's family and both configured targets are cleared together in the same commit, leaving no references to a deleted file.
- The settings page uses the shared gate rule (ADR-0053): the switch itself is disabled only by structural blocking, and the two dropdowns are greyed out when the switch is off while keeping their selected values.

## Verification

- `bongocat-config` fixtures cover default-off with two `null` targets, and acceptance and rejection of portable ids; the JSON Schema and Draft 2020-12 fixture validator are in sync.
- `bongocat-app` covers both chains: `the_gamepad_auto_switch_follows_the_last_used_model_of_each_family` verifies that the gate does nothing when off, memory per family after enabling, explicit target precedence, and that switching is persisted; `a_gamepad_connection_notice_switches_the_model_the_settings_service_owns` runs the full "frame source notice → settings service reads the runtime answer → model settles" path and asserts `selected_model` and diagnostic counters.
- `bongocat-app` unit tests pin the frame source's transition detection and retries, and that deleting a model clears both config targets while a built-in model with the same id is unaffected.
- `bongocat-ui` covers mode filtering of both dropdowns, listing only `Ready`, `null` always first, dangling targets visible without duplicates, and an empty library still offering the default option; settings smoke asserts the new bilingual keys are non-empty.
- Mutation verification: changing `connected_gamepad_count > 0` to `>= 0`, reading the `enabled` gate backwards, or letting the dropdowns list all modes all turn the tests above red.
- Not run: the real-hardware gamepad hot-plug matrix on Windows 10 1903+ and macOS 12+, long repeated plug/unplug cycles, connection changes while locked or asleep, and visual inspection at high DPI/Retina on both platforms. These remain ADR-0066's completion gates, and this ADR's automated evidence does not replace them.

## Consequences

A gamepad connection becomes an explicit "switch to another model" action, without the user having to look up the current mode in the model library. The default config stays off with no preset model, so a fresh install does not suddenly change models when a gamepad is plugged in; once the user turns the switch on, the first connection does not switch if that family has no usage record yet, until the user has used a model of that family or picks one explicitly in the dropdown. The settings file therefore still has only one source of truth for model selection: automatic switching and manual selection write to the same place.
