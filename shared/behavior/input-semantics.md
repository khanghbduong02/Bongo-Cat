# Input Semantics

Status: Accepted
Version: 1

## Time

All input events use monotonic time when they enter the runtime. Fixtures use integer milliseconds `atMs` counted from the start of the sequence; events with the same time are processed in array order.

## Edges and states

- `key_down`/`key_up` and `mouse_down`/`mouse_up` are reliable edges.
- A repeated `key_down` must not increase the pressed count, and must not retrigger an action that accepts only the first edge.
- `key_up` may come from normal capture or from system state correction; both are equivalent for business state.
- `reset` clears all pressed keys/buttons and transient input state.
- Every pressed key must eventually be cleared by `key_up` or `reset`.

## Reliable event sequence

The platform collector assigns an in-process monotonic `sequence` to key/button edges and device lifecycle events. The state layer must detect duplicates, out-of-order events and sequence gaps: duplicate or out-of-order events are counted and ignored; a gap means an unknown edge may have been lost, so run a safe `reset` first, then apply the current event. Sequence diagnostics record only the anomaly category and count, not specific key values; latest-value updates for mouse movement and gamepad axes are not required to enter this sequence.

## High-frequency values

`cursor_moved` and `gamepad_axis` may be coalesced to the latest value before entering the runtime. Coalescing must not change the order of key/button edges or delay release events.

Reliable edges, device lifecycle events and commands use a fixed-capacity FIFO; a full queue must return the original event and trigger safe recovery, not silently drop it. High-frequency cursor/axis use a separate latest-value slot and must not occupy reliable-edge capacity.

Cursor samples use global logical coordinates, the logical viewport of the display where the cursor currently sits, and in-process monotonic time. When the input service starts, it must actively query and publish the current cursor position; it must not wait for the first movement event. Across displays, use the viewport of the display containing the new position, not the primary display or the display containing the overlay.

The runtime normalizes the cursor to model coordinates using the current display:

```text
x_ratio = (position.x - viewport.origin.x) / viewport.width
y_ratio = (position.y - viewport.origin.y) / viewport.height
pointer_x = clamp(1 - 2 * x_ratio, -1, 1)
pointer_y = clamp(1 - 2 * y_ratio, -1, 1)
pointer_z = clamp(-pointer_x * pointer_y, -1, 1)
```

This direction matches existing model semantics: the display's top-left corner is `(1, 1)` and the bottom-right corner is `(-1, -1)`. The viewport must be finite with a positive width and height; invalid geometry and monotonic time regressions must be rejected and counted, and `NaN` or infinite values must never propagate to the model.

The runtime smooths the latest target in logical coordinates with an injectable monotonic clock. Smoothing follows the old version's semantics of retaining `0.75` of the remaining distance per frame at 60 FPS, scaled by the actual time step:

```text
alpha = 1 - 0.75 ^ (elapsed_seconds * 60)
current = current + (target - current) * alpha
```

When the logical distance to the target after interpolation is less than `0.5`, snap directly. The first valid sample is not interpolated from the screen center; when the viewport changes, align directly to the new target to avoid carrying the old display's coordinate system into the new display. With no new cursor sample, the runtime still advances the existing target on each periodic tick, and the renderer and model parameters consume only the smoothed position; the raw latest sample remains for transport accounting and diagnostics.

Every accepted sample of the single-slot cursor transport must eventually satisfy this conservation relation:

```text
published = coalesced + consumed + pending
```

`pending` can only be `0` or `1`. A new sample after the runtime stops must return its original value and increment `rejected_after_stop`; shutdown must consume the accepted pending sample so the final `pending = 0`.

Gamepad axis slots use `{device_id, connection_generation, axis}` as the key and bound the total number of active keys. A reliable `device_connected` assigns a monotonic generation to that connection; `device_disconnected` clears that generation's runtime axis/pressed state and any unconsumed axis samples. A reconnect must get a new generation even when the platform device id is reused, and late samples from old callbacks can only be counted and ignored. Every accepted sample is eventually explained by one of coalesced, consumed, disconnect discard, or pending; adding a key beyond capacity must fail explicitly and must not grow into an unbounded map.

An axis sample may enter model input only after its connection has been accepted by the runtime; samples that reach the latest-value slot before the connection event are discarded and must not be replayed on a later connection. The projection stage must still filter by active connection again, so a worker observing a stale generation at a connect/disconnect boundary cannot leak it.

## Physical keys

The runtime uses layout-independent stable physical key names. Left and right modifier keys must be distinguished, for example `ControlLeft` and `ControlRight`. Characters and UI display names come from a separate mapping layer.

### Canonical names

Platform adapters must map raw system codes to the following protocol names; names do not change with keyboard layout, localization, or device vendor:

- `PhysicalKey`: a layout-independent stable physical-key identity (carrying a `u16` HID usage). **The same physical key has two non-interchangeable sets of names**; before changing either, confirm which set you are changing:

  - **Key image names**: the stem of the model artwork file name; the source of truth is `bongocat-live2d::key_name_candidates`. Model authors place images at `resources/<side>-keys/<name>.png` using these names. Examples: `KeyA`, `Num1`, `Enter`, `Escape`, `Space`, `Tab`, `Backspace`, `ShiftLeft`/`ShiftRight`, `ControlLeft`/`ControlRight`, `AltLeft`/`AltRight`, `MetaLeft`/`MetaRight`, `UpArrow`/`DownArrow`/`LeftArrow`/`RightArrow`, `LeftBracket`, `RightBracket`, `BackQuote`, `SemiColon`, `BackSlash`, `Dot`, `PrintScreen`, `Pause`. The key image name of the Apple Globe key is `Globe` (see the next bullet).
  - **Shortcut names**: hotkey text in the settings page; the source of truth is `bongocat-config::NAMED_SHORTCUT_KEYS`, following the DOM `KeyboardEvent.code` style. Examples: `ArrowUp`/`ArrowDown`/`ArrowLeft`/`ArrowRight`, `BracketLeft`, `BracketRight`, `Backquote`, `Semicolon`, `Backslash`, `Period`; the canonical form of digits is `1`, and `Digit1` is only an accepted alias.

  ⚠️ **Only key image names resolve to images**. A `Digit1.png` or `ArrowUp.png` made from shortcut names will not be drawn for any key: the spelling of the same physical key under the two name sets may differ only by case (`BackQuote` vs `Backquote`) or word order (`UpArrow` vs `ArrowUp`). Unrecognized platform codes keep the diagnostic value `Unknown(<platform-code>)` and must not map to characters.
- The only physical key not on the HID Keyboard/Keypad page (`0x07`) is the Apple Globe key (Fn key): it is vendor page `0xFF` usage `0x03` (`KeyboardFn`) folded into `0xff00 | usage` = `0xff03`, with protocol name `Globe`. **Its key image name is `Globe`, not `Fn`**: `Fn` is a shared fallback image name that a model may provide for F1–F24, and one image name can have only one meaning (ADR-0049). The key's old name `Function` remains only as a last candidate alias, for packages that were not normalized on import. On Windows the Fn key is handled by keyboard firmware and Raw Input never reports it, so there is no Windows mapping.
- `MouseButton`: `left`, `right`, `middle`, `back`, `forward`.
- `GamepadButton`: only standard position names are produced: `south`, `east`, `west`, `north`, `left_shoulder`, `right_shoulder`, `left_trigger`, `right_trigger`, `select`, `start`, `left_stick`, `right_stick`, `dpad_up`, `dpad_down`, `dpad_left`, `dpad_right`; extra or unknown backend positions do not fabricate an identity and only go to anonymous diagnostics.
- `GamepadAxis`: uses `left_stick_x`, `left_stick_y`, `right_stick_x`, `right_stick_y`, `left_trigger`, `right_trigger`; stick values are normalized to `[-1, 1]` and trigger values to `[0, 1]`; non-finite or out-of-range values are rejected and counted.

Numeric gamepad buttons report pressed at `value >= 0.5` and released below the threshold; repeated edges do not increase the pressed count. Axes and cursor keep only the latest value and must not block reliable edges. Dead zones are determined by product configuration; the adapter must not silently write a device's default dead zone into the shared protocol.

Gamepad adapters on both platforms use `ayangweb/gilrs`: WGI on Windows and IOHID on macOS. The adapter disables gilrs's default jitter/dead-zone filter, force feedback and environment mapping, keeps the fork's built-in SDL mapping, and uses gilrs's own D-pad axis-to-button conversion. gilrs's `LeftTrigger`/`RightTrigger` positions map to the project's shoulder buttons; continuous values from `LeftTrigger2`/`RightTrigger2` produce both the project's trigger button edge and trigger axis; the latter uses the product rule `>= 0.5`, not gilrs's default threshold. Non-finite or out-of-range trigger values are rejected and counted before changing pressed state. Backend device ids do not enter the project protocol; the adapter allocates up to four `device_id`s, and each connect/reconnect obtains a new generation through the axis producer. After a successful global Reset, the adapter replays the connection, the currently held buttons cached by gilrs and the six axes with the same generation, without reallocating the connection; authoritative initial state on process start/reconnect must still be provided by the gilrs backend.

The six axes each take the **latest sample** per `{device_id, connection_generation, axis}`, rather than first picking one connection and projecting only its six values. When multiple gamepads are connected, the one that most recently moved takes effect immediately on the axes it moved, and the gamepad that moved last on a given axis wins, matching pre-refactor behavior that merged all gamepads into one state with the same names (ADR-0082). A stick returning to center reads `0`, not the previous non-zero value.

## Key image vocabulary

Keyboard keys and gamepad buttons share the same key layer: the `KeyPress` written into the render snapshot carries a tagged identity (`Keyboard(hid_usage)` or `Gamepad(GamepadButton)`), not a bare usage. Gamepad buttons have no HID usage; the two families are not folded into one numeric space.

- Keyboard key image names are resolved from HID usage (`bongocat-live2d-render::key_name_candidates`); old keyboard names (`AltGr`, `Return`, `Function`, `Backslash`) are last candidate aliases.
- A gamepad button's image name is the `GamepadButton` variant name itself (`GamepadButton::key_image_name`): `South`, `East`, `West`, `North`, `LeftShoulder`, `RightShoulder`, `LeftTrigger`, `RightTrigger`, `Select`, `Start`, `LeftStick`, `RightStick`, `DpadUp`, `DpadDown`, `DpadLeft`, `DpadRight` — 16 names, all distinct. **The gamepad vocabulary has no old-name candidates**: in the old backend vocabulary `LeftTrigger` was already the shoulder button's name (`LeftTrigger2` was the analog trigger), so any alias table would resolve one button to another button's image; old names are rewritten by import normalization.
- Which side (left or right hand) owns a button is determined by the directory where the model itself supplies the image: `left-keys` is the left paw and `right-keys` is the right paw. When the model has no image for a button, the button stays inert: it produces no paw motion and no key layer.
- `left_stick`/`right_stick` additionally drive stick parameters, independent of key-layer ownership: `CatParamStickLeftDown`/`CatParamStickRightDown` mean only that the stick button is pressed, while `CatParamStickLX/LY/RX/RY` mean only position.
- Stick visibility is determined by the model's own parameters: `CatParamStickShowLeftHand`/`CatParamStickShowRightHand` are 1 when that side's stick is **off-center or its stick button is pressed**, and 0 otherwise; the condition uses axis values after the dead zone, so a resting stick does not flicker from hardware noise. The same condition also drives that side's paw: `CatParamLeftHandDown` / `CatParamRightHandDown` go down when that side's stick is in use, but **only when the model declares the matching `CatParamStickShow*`** — a model without stick artwork does not drop its paw for something that never appears (ADR-0082, the same rule as ADR-0042).
- When `model.ignore_gamepad` is on, the six axes project to zero, stick buttons do not contribute `*Stick*Down`, and sticks do not contribute visibility or paws.


The macOS listen-only tap must be created at the HID-level head position (`kCGHIDEventTap` + `kCGHeadInsertEventTap`, matching rdev's listen); measurements on macOS 26 show the session tail position does not receive the right Shift release `FlagsChanged`, while the HID head position receives complete event pairs for all modifier keys.

macOS `FlagsChanged` must fix down/up direction in the event-tap callback, decided in priority order:

1. When the event flags change in the device bits relative to the previous `FlagsChanged` event (the low 8 bits of flags, one independent bit per physical modifier key), use the device-bit direction. Device bits are private state of the physical key, naturally distinguish left/right modifiers, and can still identify a single edge when a sibling key on the same side is held so the family flag does not clear.
2. Otherwise, use the direction of the change in the family flag bit.
3. Otherwise, alternate from the callback-recorded previous edge for that key. Under the HID head tap, right Shift press/release event pairs are complete and device bits transition normally; CapsLock's `AlphaShift` bit reflects latch state rather than a physical edge, so it must rely on the alternation fallback (which also covers missing-event sequences observed in abnormal environments such as the session tail).

Decoder state only resolves platform packet ambiguity; it is not runtime pressed state, and it is cleared on any `reset`. When periodic correction force-releases a candidate key, it must also clear that key's record in the decoder so the alternation fallback realigns. Consumers must not query current global state during a later drain to infer an old edge, because the same batch may already contain a later release. A modifier event whose direction cannot be determined triggers a counted safe `reset`; `CGEventSourceKeyState` is used only for periodic correction of the candidate pressed set, and for right modifier key codes (54/60/61/62, which return false even while held in measurements) it must also query the family primary key code (55/56/58/59).

## Model input gating

`model.ignore_keyboard` and `model.ignore_gamepad` are source gates for model input projection, not platform capture switches. `InputState` still fully owns and reconciles all pressed keys/buttons, and device disconnect, Reset, release fallback and diagnostics continue to run. The gates are applied only when generating `ModelInputSnapshot`:

- When keyboard is ignored, keyboard keys are not added to `key_presses`, and keyboard bindings do not contribute `left_hand_down` or `right_hand_down`.
- When gamepad is ignored, gamepad buttons are not added to `key_presses`, gamepad buttons do not contribute hand or stick pressed state, the six stick/trigger axes project to zero, and sticks do not contribute `CatParamStickShow*` or paws — axes are zero so sticks are already inactive, and the merged hand state from both sources cannot see them either.
- Hand state is computed separately per source and then merged: `allowed_keyboard_hand || allowed_gamepad_hand`. So ignoring the keyboard does not erroneously clear a simultaneous gamepad contribution, and vice versa.
- Lifting a gate only re-reads existing pressed state and does not manufacture edges; subsequent normal releases are still handled by the reliable input queue.

Global shortcuts and behavior shortcuts are an independent OS registration and typed command path; they do not pass through these two model gates.

## Hand state

Model resources can map multiple keys to the same hand. Any pressed key mapped to that hand makes the corresponding hand-down parameter true; this does not vary with the key layer's display mode. A gamepad stick is the model-parameter counterpart of this rule: when the model declares `CatParamStickShowLeftHand`/`CatParamStickShowRightHand`, that side's stick being off-center or its stick button pressed also makes the same side's hand-down parameter true (ADR-0082).

How many images the key layer draws is determined by `model.show_all_pressed_keys`; both modes share the same pressed state and the same hand ownership:

- Compatibility mode (default, `show_all_pressed_keys: false`): each hand shows only the most recently pressed key resource that is still valid. "Most recently pressed" is decided by `pressed_at` together with the reliable input queue's `sequence` — the monotonic clock has millisecond precision, so two presses in the same millisecond can only be separated by sequence. A key with no hand ownership or no key image still draws nothing and produces no paw motion (ADR-0042), so "what is drawn" is always "the most recently pressed one among those that can be drawn".
- Stacked mode (`show_all_pressed_keys: true`): every still-held key with a key image keeps its own picture, ordered from oldest to newest by `pressed_at` + `sequence`. The renderer draws in `RenderSnapshot::active_keys` order with no depth buffer, so **the last pressed key appears on top**. Releasing a key removes only its own image; it does not replace it with another image and does not affect other images of the same hand still held.

Hand parameters are identical in both modes, so stacked mode only makes rapid consecutive presses distinguishable; it does not change the paw's response to a single key. Key layer capacity is fixed at `bongocat_render::KeyPressSet::CAPACITY`; when devices report more keys than that, the earliest pressed ones are dropped (the bottom of the stack is history), and the release path is unchanged. The full path is in ADR-0079.

## Reset reasons

Supported reasons include at least:

- `session_lock`
- `sleep`
- `device_removed`
- `service_restart`
- `queue_overflow`
- `permission_changed`
- `test`

Reset must record a diagnostic count and reason, but must not record user key contents.
