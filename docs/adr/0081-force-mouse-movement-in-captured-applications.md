# ADR-0081: Accumulate cursor position from relative motion when the pointer is captured

Status: Accepted (2026-10-04); on 2026-10-13 samples were changed to also carry the pointer's own position, and the hover hit test now reads it, see "Decision 8"
Related: ADR-0011 (module contracts), ADR-0054 (recovery from configuration read failure)
Implementation: Issue #785; pointer-position separation see Issue #1140

## Context

Issue #785 reports: after opening the desktop pet and entering a fullscreen game, keyboard and mouse **buttons** still follow,
but mouse **movement** stops following. The reporter names the "force mouse movement" feature in additional context,
and mentions the "Force mouse movement" switch in the reference implementation Bongo-Cat-Mver.

The root cause is not capture; it is the position source. The current Windows platform adapter receives
`WM_INPUT` through Raw Input (`RIDEV_INPUTSINK`), so it still gets keyboard and mouse events when a foreground application
holds input exclusively — that is why buttons still work. Cursor position is read by
`forward_cursor` calling `GetCursorPos` after receiving a mouse-move packet. Most fullscreen games capture the pointer: they call
`ClipCursor` to lock the cursor inside the window, hide it, and consume only relative motion reported by the device. Then `GetCursorPos` returns a coordinate
that no longer changes, so "a move event arrives → read absolute position → position did not change → the model does not move".

The reference implementation confirms this: Bongo-Cat-Mver reads relative motion through DirectInput's `DIMOUSESTATE.lX/lY`,
accumulates it into a self-maintained position (`point.x += mouse_state_d7.lX`), instead of reading the absolute cursor. Its
`mouse_force_move` is a global switch under `decoration`, off by default.

One thing in scope must be decided now and determines the shape of the solution: **which layer does the accumulation**.

## Decision

### 1. Accumulation happens inside the platform adapter, not in runtime

`CursorProducer` is a latest-value channel (`CursorSlot`) that keeps only the last sample waiting to be consumed. If relative motion is
passed from the platform side to runtime only as a boolean "moved this frame" and runtime accumulates it, samples merged between two publishes
lose their displacement along with them — fast movement would cover less distance than the device actually moved. Therefore displacement must be merged **before publishing**, which means inside the
platform thread.

As a result, runtime, renderer, and `ModelSettings` do not know this switch exists: the platform still publishes the same
`CursorSample`, only the position source differs; smoothing, normalization, and model projection are completely unchanged.

### 2. `CursorForceMoveState` is a platform-independent state machine in `bongocat-input`

`bongocat_input::CursorForceMoveState` holds three things: the mode itself, a `CursorMotionAccumulator`, and the absolute position of the previous sample.
It exposes only three operations:

- `sync(enabled) -> bool`: read the mode; when the mode changes, discard the accumulated position (the old position describes a different reading mode and must not keep advancing),
  and return whether accumulation is currently active.
- `reset()`: discard only the accumulated position, not the mode. Called on input reset and when the platform recognizes a "device reporting position rather than motion".
- `advance(absolute, delta, viewport) -> CursorPosition`: advance one sample and return the position to publish.

It lives in `bongocat-input` rather than in each platform because this policy is the same thing on both platforms, while platform files do not
even compile on the other platform. Sharing the crate gives it unit tests and avoids two implementations drifting apart.

`CursorMotionAccumulator` is split out separately because "seed from an absolute position, advance by motion, clamp inside the viewport" is geometry,
while "mode and previous position" is a separate thing; the geometry can be tested without the latter.

### 3. The first sample and viewport changes re-align, without adding that sample's delta

The accumulator's first sample and any viewport change start directly from the absolute position and do **not** add this `delta`: that displacement
is already reflected in the absolute position, and adding it again would overshoot by one sample. This is the same rule `CursorSmoother` uses for the first sample and cross-display samples
(align directly to the target), so switching `force_move` on and off produces no position jump between them.

Cross-viewport re-alignment has the same reason as the smoother: the two displays have different coordinate origins, and adding the old display's motion to the new
display gives a meaningless position.

### 4. Accumulated position clamps inside the current viewport, saturating rather than banking

`advance` clamps the position inside `viewport`. After reaching an edge, continuing in the same direction **saturates** the position at the edge instead of banking
extra displacement — banking would make the user "pay back" reverse motion before seeing the pointer move back. When the viewport has no usable area (width or height
is 0, or non-finite), it neither clamps nor panics: a degenerate reading must not crash the input worker.

### 5. Position-reporting devices are recognized and re-aligned rather than frozen

Not all devices report relative motion. Windows' `RAWMOUSE::usFlags` has the `MOUSE_MOVE_ABSOLUTE` bit (set by remote desktop and
absolute-positioning devices); in such packets `lLastX/lLastY` are coordinates, not motion. macOS has no corresponding flag bit.

- Windows: when an absolute packet arrives, call `reset()`, so the next sample re-aligns from the absolute cursor. Skipping absolute packets without resetting would leave
  the accumulated position pinned at the same point, even though the absolute device's cursor is actually moving normally.
- macOS: there is no flag bit, so infer from facts — **position moved but delta was zero** means a position-reporting device; a captured
  pointer is the opposite (position still, motion keeps arriving). This inference only causes re-alignment, and re-alignment always lands on "where the pointer really is",
  so at worst it has no benefit and never introduces a wrong position. Conversely, when position moves **and** delta is non-zero, do not re-align
  (some games recenter the cursor; accumulating by motion is correct there, while aligning by position would jump the model to the center of the screen).

### 6. `input.mouse.force_move` is an independent namespace under `InputConfig`, and runtime only forwards it

Configuration lives at `input.mouse.force_move`, alongside `input.gamepad`: both describe "how input is read before the model sees it".
On the runtime side it is `CursorSettings { force_move: bool }`, entering
`RuntimeSnapshot::cursor_settings` through the `SetCursorSettings` command.

Runtime **does not consume** this value. The consumer is the overlay session — it owns the platform input service, and the input service is the only component that can see device
motion. Each frame the session reads the value from the snapshot and writes it to the service's `Arc<AtomicBool>` (one
`set_force_move` per platform). An atomic is used instead of a command channel because this is idempotent state replayed every frame: losing one frame loses only one sample,
and the next frame recovers it; adding a command channel would give the input service another message source that must be ordered.

It is not placed in `OverlaySettings`: that type's documentation defines it as "properties of a single overlay window", while this field is
an input-capture policy independent of the window. It is not placed in `ModelSettings`: that type is passed to the renderer, and this field has nothing to do with rendering.
`CursorSettings` has the same shape as `GamepadAxisSettings` — strongly typed input settings owned by runtime — so both
live in the same crate and use the same revision-checked settings command.

The field carries `#[serde(default)]` (both the namespace and the inner field), so older configurations missing `input.mouse` read as off
and do not enter ADR-0054's "latest valid backup → default configuration" recovery flow.

### 7. The settings row goes last under Input & interaction → Mouse

The page's existing three rows are "Ignore mouse input", "Flip mouse tracking horizontally", and "Flip mouse tracking vertically",
all describing **how the model uses the pointer after it gets it**. This row describes **where the pointer position comes from**, and placing it after the three reads as a note on them:
if the pointer does not move at all, the three items above have nothing to act on. Putting it first would read as "a prerequisite for the items below",
which it is not — when this is off, the three rows above work as usual.

### 8. Samples also carry the pointer's own position, and the hover hit test reads only that

`force_move` changes the position the model follows to the accumulated position, but the accumulated position **is not the pointer position**. It is accumulated from the device's relative motion
(Windows' `RAWMOUSE::lLastX/lLastY`, macOS event deltas), and device motion and cursor motion
are not the same quantity: Windows applies the "pointer speed" and "enhance pointer precision" curves when converting mouse counts to cursor pixels.
Therefore the accumulated value is an **estimate** of pointer position, and depends on the path the mouse **took** to the current position: the same endpoint reached at different speeds
gives different accumulated values.

The original implementation gave `CursorSample` only one `position`, so the overlay hover hit test
(`overlay.hide_on_pointer_hover`) also used the accumulated position to decide "is the pointer inside the window rectangle". The window is only a few hundred pixels wide,
and path-dependent error is enough to make the same gesture hit sometimes and miss sometimes. This is Issue #1140: after enabling the setting the model window
"sometimes hides, sometimes does not"; turning `input.mouse.force_move` off and on again (re-aligning the accumulator to the absolute cursor)
briefly restores normal behavior, and it recurs after restart.

Decision: `CursorSample` carries two positions — `pointer` (the pointer's own position, the absolute cursor read directly by the platform) and
`position` (the position the model follows; the accumulated value when `force_move` is on). Both platforms publish both values in the same sample.
Runtime smoothing, normalization, and model projection continue to read only `position`, so this decision does not change decision 1's boundary: runtime still
does not know the switch exists. The hover hit test now reads `pointer` — it asks "is the pointer over the window", while the accumulated value answers
"where should the model look".

The hit test must compare in the same coordinate space, so macOS still converts the pointer position from CoreGraphics space to AppKit
space first (the conversion target narrows from "the whole sample" to "the sample's `pointer`"); on Windows both values are already virtual-screen pixels
and need no conversion.

Alternatives not adopted:

- **Re-align the accumulated position whenever the absolute cursor moves** (changing decision 5's rule to "re-align whenever position moves"). This would also remove
  accumulated drift on the desktop, but would misread "the game recenters the cursor every frame" as ordinary movement and jump the model to the center of the screen — exactly what decision 5
  avoids; and it changes model-following behavior, unrelated to Issue #1140.
- **Let the overlay call `GetCursorPos` / `NSEvent::mouseLocation` itself.** This would bypass the "a missing sample or an input service
  not in `Running` counts as not over the window" degradation rule (see Technical Design), and would create a second implementation of platform cursor reading.
- **Publish `pointer` only when `force_move` is on** (using `Option` otherwise). Pointer position exists in both modes, and `Option`
  would force every reader to handle a branch that cannot occur.

## Explicit non-goals

- **Not on by default.** While on, a pointer moved by means other than the device (programmatic warp, absolute-positioning device, touchpad gestures) will not
  be followed; that is the mode's cost, so the user opts in explicitly. The default matches the reference implementation: off.
- **No low-level mouse hook.** `WH_MOUSE_LL` provides the same pinned coordinate, does not solve the problem, and would introduce a hook that must
  stay resident.
- **No DirectInput.** The reference implementation reads motion through DirectInput; this project's Windows input path is already Raw Input,
  and the same `RAWMOUSE` already carries `lLastX/lLastY`, so there is no reason to add a second device API (AGENTS.md §2.1).
- **No accumulation on the runtime side.** See decision 1.
- **No change to smoothing, normalization, or model projection.** This switch only changes the position source.
- **No per-process detection.** Whether the pointer is captured is the foreground application's behavior; per-process probing is neither necessary nor reliable.

## Consequences

- In a fullscreen game that captures the pointer, the model keeps following mouse movement; button following is unaffected because it already goes through another path.
- Normal desktop use is unaffected: motion and the absolute cursor move together, and the accumulated position follows. **(Corrected 2026-10-13)** "Follows" does not mean "pixel-identical": when the system converts device motion to
  cursor motion it applies pointer-speed and acceleration curves, so the accumulated position is an estimate of pointer position whose error accumulates along the mouse path.
  Model following uses that estimate (unchanged by this decision), but any judgment that must answer "where is the pointer" must read the sample's
  `pointer`, see decision 8.
- Configuration, runtime snapshot, settings protocol, and overlay options share one spelling; `CursorSettings` and
  `GamepadAxisSettings` share the same command and snapshot channel.
- The switch works on both Windows and macOS, and both platforms share the same accumulation policy and the same set of unit tests.
- The sample type (`CursorSample`) gains one position field; runtime's consumption surface is unchanged and still reads only the position the model follows.

## Residual risks and open verification items (must not be treated as confirmed)

1. **Not tested in a real fullscreen game.** This machine cannot run a game affected by pointer capture; the logic is pinned by unit tests and decode tests,
   but "the cat really follows the mouse in a game" has no real-machine evidence.
2. **macOS real-machine verification is missing.** The change covers macOS's `forward_latest_cursor`, but this machine is Windows, and cross-checking is blocked by
   `permission-flow`'s Swift build script, so the macOS side has only manual review, with no compile or run evidence.
3. **Whether Windows really receives move packets from a captured pointer has only indirect evidence.** The reporter's "buttons follow, mouse does not" shows
   `WM_INPUT` reaches this process; move packets and button packets use the same delivery path, but this was not checked on this machine.
4. **The macOS "position moved and delta was zero" inference is not verified on real hardware.** Its failure direction is safe (at worst re-alignment),
   but whether absolute-positioning devices on macOS really produce zero-delta events has not been measured.
5. **The `RAWMOUSE` byte layout is only pinned by decode tests.** The `usFlags` offset (`header_size + 0`) and the
   `MOUSE_MOVE_ABSOLUTE` value come from the `RAWMOUSE` definition, and were not checked on real remote desktop or drawing tablets.
6. **The error magnitude between accumulated position and cursor position has not been measured (added 2026-10-13).** Decision 8 only depends on the fact that "the accumulated value is not equal to
   pointer position" (pointer speed and acceleration conversion sit between device motion and cursor motion), not on how large the error is; but the error's
   actual magnitude on the desktop, and whether it makes model following look noticeably laggy, are reasoned only, not measured. This machine is macOS;
   the Windows tests (see "Verification") only did cross-compiled type checks.
7. **Windows and macOS hover-hide regression tests did not run on this machine (added 2026-10-13).** The hit-test line is code in the platform
   adapter, and this machine cannot run the Windows target; the two new Windows tests only passed `cargo check
   --target x86_64-pc-windows-msvc` type checking and need the Windows CI to actually run and confirm them.

## Verification

- `bongocat-input`: `accumulator_seeds_from_the_absolute_cursor_then_follows_relative_motion`,
  `accumulator_clamps_inside_the_viewport_and_saturates_at_the_edge`,
  `accumulator_reseeds_when_the_viewport_changes_or_is_reset`,
  `accumulator_tolerates_a_degenerate_viewport`,
  `force_move_state_discards_the_accumulated_position_on_a_mode_change`,
  `force_move_state_reseeds_for_a_device_that_reports_a_position`,
  `force_move_state_keeps_accumulating_when_a_moving_location_also_reports_motion`.
- `bongocat-config`: `the_force_move_switch_round_trips_and_defaults_off_for_older_data`, plus
  three fixtures in `shared/config/fixtures`: `force-move-mouse` / `input-without-mouse` / `force-move-mouse-not-a-boolean`.
- `bongocat-ui-protocol`: `cursor_settings_command_preserves_typed_values`,
  `cursor_settings_default_to_the_absolute_cursor`.
- `bongocat-platform` (Windows): `raw_mouse_decoder_reads_relative_motion_and_marks_absolute_devices`,
  `force_move_sums_relative_motion_and_ignores_absolute_packets`; macOS side:
  `cursor_callback_slot_sums_motion_across_coalesced_samples` (see residual risk 2).
- `bongocat-ui`: `settings.input_interaction.mouse.force_move.label` is named in the seven language resources and in the settings-window smoke
  checklist.
- Decision 8 (2026-10-13):
  - `bongocat-input`: `a_reading_without_accumulation_reports_the_pointer_as_the_model_position`,
    `a_reading_keeps_the_pointer_position_when_the_model_follows_another`, plus the new "non-finite model position" case in
    `invalid_geometry_non_monotonic_time_and_stop_are_explicit`.
  - `bongocat-platform` (Windows): `a_forced_sample_publishes_the_pointer_position_apart_from_the_model_position`.
  - `bongocat-overlay` (Windows): `hover_hide_hit_tests_the_pointer_position_rather_than_the_model_position`
    — places the two positions on opposite sides of the window rectangle and asserts the hit test follows only the pointer position.
  - The first two ran on this machine (macOS); the latter two only have `cargo check --target x86_64-pc-windows-msvc` type checking,
    see residual risk 7.
