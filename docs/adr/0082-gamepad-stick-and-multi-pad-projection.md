# ADR-0082: Gamepad stick display parameters and multi-pad axis projection

Status: Accepted (2026-10-04)

## Context

The maintainer reported that gamepad mode still had several incorrect behaviors and asked for a review against the pre-refactor Tauri version and BongoCat-Mver covering key images, sticks, triggers, and overall behavior. The review found three product-side gaps plus one third-party backend gap.

**1. `CatParamStickShowLeftHand` / `CatParamStickShowRightHand` are never written.**
`bongocat-live2d::ProductParameter` declares these two parameters, and the preset `gamepad` model as well as gamepad models converted from Mver carry them (the former's `demomodel3.cdi3.json` names them "Show stick left hand" / "Show stick right hand" in Chinese), but `apply_model_input`'s parameter table does not contain them. The pre-refactor `useGamepad.ts` wrote these two parameters explicitly:

```ts
watch(sticks.left, ({ x, y, moved, pressed }) => {
  sticks.left.moved = x !== 0 || y !== 0
  live2d.setParameterValue('CatParamStickShowLeftHand', moved || pressed)
}, { deep: true })
```

Result: the artwork for the two analog sticks never appears in gamepad mode. `CatParamStickLX/LY/RX/RY` are written, so the stick **position** parameters are correct; only the visibility parameters had no writer — the classic "the parameter exists, the effect does not" shape.

**2. The paw does not go down while a stick moves.** The same old code also fed `stickActive` into the paw decision:

```ts
handleKeyChange(true, stickActive.left || hasLeft)
handleKeyChange(false, stickActive.right || hasRight)
```

`stickActive` is `moved || pressed`. That is, in the old version pushing the left stick or pressing L3 lowered the left paw. The current implementation lets only key/button hand ownership lower the paw; sticks do not participate at all.

**3. With multiple gamepads, the second gamepad does nothing.** `GamepadAxisValues::project` first picks **one** connection with `.keys().filter(connected).map(connection).min()`, then projects only its six axis values. Before the refactor there was no device concept: same-named axes from every gamepad were written into one state, and the newest write won. With two gamepads connected, the one connected first had been holding all six axes even while completely idle, so a gamepad plugged in later produced no change when pushing a stick or pulling a trigger.

**4. Windows WGI's default mapping swaps the trigger and right-stick Y axis (third-party backend, see ADR-0066).**
This one is not fixed in this repository; it is recorded separately under "Known blockers" in ADR-0066.

## Decision

- **`CatParamStickShowLeftHand` / `CatParamStickShowRightHand` are written by the runtime when `displaced || pressed`.** Both values are computed on the fly from `stick_*_down` and `stick_*_x`/`stick_*_y`, which `ModelInputSnapshot` already carries; no new snapshot field is added, because another copy is another place that can disagree with the axis values. The condition reads the **post-deadzone** axis values, matching the pre-refactor behavior (the old version read the values after `gilrs`'s own jitter/deadzone filtering, while the current version applies the deadzone during runtime projection — the same semantic position), so a resting stick does not flash from hardware noise.
- **Paws follow sticks, but only where the model itself declares a stick.** The gate is whether `StickShowLeftHand`/`StickShowRightHand` exist in the model's parameter table — the same answer `set_normalized_parameter` reports as `Unsupported`. This generalizes ADR-0042's "no image, no paw" from key images to stick artwork: on a model with no sticks, pushing a stick does not lower the paw for something that never appears. The preset `standard`/`keyboard` models have neither parameter, so the result matches the pre-refactor behavior of listening to the gamepad only in gamepad mode.
- **The three stick facts remain independent of one another.** `StickLeftDown`/`StickRightDown` only mean the stick button is pressed; `Stick*L*`/`Stick*R*` only mean position; the visibility parameter only means "this side's stick is being used". The old `CatParamStickLeftDown = value !== 0` also followed only the stick button.
- **Each axis is won by the newest sample, not by one connection.** Projection walks the samples of every connection still accepted by the runtime, takes the one with the greatest `at` per axis, and then applies the deadzone to it. This matches the pre-refactor "newest write to a same-named axis wins" word for word, and also makes "stick returned to center" read 0 instead of sticking at the last non-zero value. The old "pick a connection first, then read values" approach is unchanged for a single gamepad (only one connection can win).
- **This repository does not compensate for WGI's default mapping.** That mapping table belongs to `ayangweb/gilrs`; compensating here would duplicate a third-party position table in the adapter and silently become a double correction once upstream is fixed. ADR-0066 records the evidence and the needed fix.

## Consequences

- In gamepad mode, pushing either stick or pressing L3/R3 makes that side's stick artwork appear and lowers that side's paw; releasing or re-centering removes it and raises the paw in the same frame. The preset `gamepad` model and gamepad models converted from Mver are now visibly correct.
- Keyboard/mouse models are unaffected: they have no stick parameters, so sticks neither draw nor move a paw.
- When alternating between two gamepads, the stick and trigger of the gamepad used later take effect immediately; the gamepad that moved last on a given axis wins, matching pre-refactor behavior of merging all gamepads. Multiple gamepads still have only one pair of paws; that is a limitation of the model.
- `ModelInputSnapshot` keeps its shape, `schema_version` remains 1, and there is no configuration or persistence format change.
- Unchanged behavior: buttons without artwork stay inert; `model.ignore_gamepad` projects all six axes to zero and clears the stick and gamepad paw contributions; triggers still produce a button edge at `>= 0.5`, and their continuous value is still carried only as an axis.
- **Still an open gap, not closed by this ADR**: the preset `gamepad` model has no `Select.png`, `Start.png`, or images for the two stick buttons, so those four buttons draw nothing and lower no paw (L3/R3 still drive `*Stick*Down`). This is missing artwork rather than a missing mapping — ADR-0042 makes buttons without artwork inert, and inventing artwork would overstep the model author's contract. Gamepad models converted from Mver are not limited by this: the legacy config's XInput index table covers 0–15, and conversion generates images for all sixteen buttons and writes them under `lefthand`/`righthand`. Filling in the preset model's artwork is a separate resource task.

## Verification

- `bongocat-runtime`: `every_gamepad_axis_reaches_its_own_model_input_field` goes through the real transport (`GamepadAxisProducer` samples + `InputProducer` edges) and asserts per axis that each of the six `ModelInputSnapshot` fields carries its own sample and that **that publication changed none of the other five** — latest-value slots retain the previous value, so the assertion is "only its own field moved", not "the rest are zero".
- `bongocat-runtime`: `every_stick_control_reaches_its_own_parameter_and_nothing_else` drives each control (six axes + two stick buttons + both sticks together + both triggers) on the real preset `gamepad` model and asserts **all ten** stick and paw parameters, allowing only one (that side's XY / `*Down` / `StickShow*` / paw) to change per step. The both-triggers case asserts that no stick parameter is touched.
- `bongocat-runtime`: `a_displaced_stick_shows_and_presses_its_paw_only_where_the_model_has_a_stick` checks the visibility parameter, paw parameter and `StickLeftDown` item by item on the real preset `gamepad` and `keyboard` models, and asserts that re-centering restores them in the same frame; `the_stick_axes_and_the_stick_button_are_projected_independently` asserts that the three do not leak into one another.
- `bongocat-runtime`: the three `worker::axes` tests pin multi-gamepad semantics — newest sample wins, re-centering reads zero, a released connection contributes nothing even if its sample is newest, and the deadzone applies only to the winning sample.
- `bongocat-app`: `every_gamepad_button_matches_the_live_model_artwork` walks all sixteen product buttons, with **expected values derived from the model's own `KeyImageInventory`** rather than hard-coded: for each button it asserts the hand assignment, the key layer count and side, the file name the renderer actually resolves, and which paw goes down; buttons without artwork are asserted fully inert (unbound, undrawn, no paw). The preset `gamepad` model has twelve buttons with artwork today; the four without artwork are `Select`, `Start`, `LeftStick`, and `RightStick` — the only count allowed to change with the artwork, so a model that lost an image turns red here instead of silently failing.
- `bongocat-platform`: `the_shoulder_and_the_analog_trigger_keep_their_own_buttons_and_artwork` and `only_the_analog_trigger_reports_a_continuous_axis` pin the shoulder and analog-trigger button, artwork name, and axis one by one, preventing a silent regression of the kind ADR-0070 fixed.
- Mutation checks: wiring `CatParamStickLX` to `stick_right_x` and `CatParamStickRY` to `stick_left_y` makes `every_stick_control_reaches_its_own_parameter_and_nothing_else` report `left stick X must move CatParamStickLX`; pinning `gamepad_hands_for_model` hands to the left hand makes `every_gamepad_button_matches_the_live_model_artwork` report `South hand must come from the directory its image lives in`; removing the write to `CatParamStickShowLeftHand` or removing the paw's model-parameter gate each turns `a_displaced_stick_shows_and_presses_its_paw_only_where_the_model_has_a_stick` red; restoring the old "pick one connection first" projection turns `the_newest_sample_of_an_axis_wins_across_every_connected_pad` red.
- Existing gates are unchanged: `cargo fmt --all -- --check`, workspace clippy (`bongocat-app` grouped by feature), `cargo test --locked --workspace`, `cargo check --locked --workspace --release`.
- **Not done**: real physical gamepads. Final on-screen confirmation of stick artwork and paw movement still needs a physical gamepad on both Windows and macOS; ADR-0066's physical device matrix remains the release gate.
