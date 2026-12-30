# ADR-0079: The key layer stacks all held keys in press order

Status: Accepted (2026-10-02)
Supplements: ADR-0042 (a key press requires its own key image), ADR-0060 (model package store boundary)

## Background

Issue #965 reports: pressing A and D at the same time shows only one image, "can we debug it somehow so both show together", and asks why
settings has no single-key mode switch. The discussion under the issue makes the reason clear — streamers move fast, "three or four keys go out in an instant",
and if viewers see only one image they cannot tell rapid play from a macro.

The current state is **two separate places each collapsing multiple keys into one**:

- `bongocat-runtime`'s `InputState::model_snapshot_with_filter` keeps only one
  `latest_left_key` / `latest_right_key` per hand and drops the other keys, so `KeyPressSet` has at most two elements.
- `bongocat-live2d-render`'s `resolve_key_overlays` collapses once more per hand with `let mut selected = [None, None]`,
  and its output is always `[left hand, right hand]`.

The pipeline itself was actually ready long ago: `KeyPressSet` is a 64-slot ordered set and `push` preserves insertion order,
`RenderSnapshot::active_keys` is `Vec<KeyOverlay>`, `GpuModel` stores a `Vec`, and both platform renderers iterate
`active_keys` in order. That is, **only the content was limited to 2; the carrier could always stack**.

The z-order needs no new mechanism: on Windows, before drawing the background, `OMSetRenderTargets`'s depth-stencil view is set to
`None`, and the whole renderer never creates an `ID3D11DepthStencilState`, so the key-layer loop inherits that empty binding; on Metal, the
render pass attaches only a color attachment and never creates a depth texture. Both rely purely on submission order.
**The last item in `active_keys` is the top layer**.

Another thing to solve along the way is the order itself. `InputState::pressed` is a
`BTreeMap<InputControl, PressedRecord>`, whose iteration order is ascending HID usage and never press order; the only ordering signal is
`PressedRecord::pressed_at` (`MonotonicMillis`, millisecond precision). The old comparison was
`record.pressed_at >= at`, so **two presses in the same millisecond were decided by usage value**, which has nothing to do with "the last pressed".
Fast repeated presses land exactly in this case.

## Decision

### 1. `model.show_all_pressed_keys` is the only switch, off by default

Placed in `ModelConfig`, as a `bool`, default `false`, positive semantics (`show_…`, not `single_…`); the settings page presents it as
the "Show every held key" switch.

Off by default is deliberate: stacking makes a chord visibly "crowded" on screen, and existing users are used to a single image. Handing the visible change to
one explicit choice also guarantees this field does not change the screen of any user who did not choose it.

It is **the only field in `ModelConfig` with `#[serde(default)]`**. The v1 parsing entry point is strict (`deny_unknown_fields`
and a missing field fails), so a required new field would make every `config.json` written before that field existed fail to parse,
go through the "newest valid backup → default configuration" recovery flow and lose user settings. An old document missing the field loads in compatibility mode,
and is not treated as a new opt-in.

### 2. Press order uses `pressed_at` + the reliable input queue's sequence to form a total order

`PressedRecord` gains `pressed_sequence: u64`, taken from the envelope sequence of the edge that pressed the control, passed in
along with the `apply_event` arguments. The comparison key becomes `(pressed_at, pressed_sequence)`.

The sequence is a process-local monotonic counter, the same value the input queue uses to order events, so it always agrees with the queue's order,
including across millisecond boundaries. **This also fixes tie-breaking in compatibility mode**: when `A` then `D` are pressed in the same millisecond,
it now shows `D` (the later press), instead of a coincidence where the larger usage happened to also be the later press. The behavior document
`shared/behavior/input-semantics.md` already said "the last pressed and still active"; the implementation did not guarantee that before.

### 3. Collapsing remains only in the runtime projection; the renderer no longer collapses per hand

`resolve_key_overlays` now resolves one overlay per press and **preserves the order**. The compatibility-mode projection was already
"left hand first, right hand after", so the item-by-item result of resolving each press matches the old `[None, None]` collapse, and the compatibility-mode picture is unchanged.

Two held keys may resolve to the same image (Fn family fallback, keypad reusing main-block images). That case draws once, keeping the first
resolved one at the bottom: duplicate drawing looks identical and only adds one draw call, while the earlier press belongs below anyway.

### 4. Hand parameters are independent of the display mode

As long as any key bound to that hand is still held, `CatParamLeftHandDown`/`CatParamRightHandDown` is true,
in both modes. Stacking is a display choice: it changes how many images are drawn and their stacking order, without changing how the paw reacts to an individual key,
and without touching pressed state, the release path, reconciliation or Reset.

### 5. On overflow, drop the earliest presses

The 64-slot limit of `KeyPressSet` already existed (to prevent a device from growing memory), and stacked mode makes every slot able to actually draw an image.
After sorting, the projection takes only the last `KeyPressSet::CAPACITY` entries: **the bottom of the stack is history, the top is what the user is watching right now**,
so dropping the earliest presses is preferred. The limit is exposed by name as `KeyPressSet::CAPACITY`, rather than having the projection hard-code an array length.

## Consequences

- With the switch on, a chord is distinguishable key by key in the key layer, and the last pressed key is on top; with it off, the picture matches pre-upgrade.
- The compatibility-mode same-millisecond tie is now decided by sequence, matching the existing wording of the behavior document. This is an observable behavior fix
  that appears only when two presses fall in the same millisecond.
- The renderer adds no state: stacking is expressed entirely by the order of `RenderSnapshot::active_keys`.
- Automated contracts are pinned in four places, all on real implementations:
  - `bongocat-runtime` (`the_stacked_mode_keeps_every_held_key_oldest_first`,
    `the_stacked_mode_does_not_change_which_hands_are_down`,
    `the_stacked_mode_drops_the_oldest_presses_past_the_layer_capacity`) pins total order, ties and overflow;
  - `bongocat-live2d-render` (`every_press_gets_its_own_overlay_in_the_order_the_runtime_supplied`,
    `two_presses_that_share_one_image_draw_it_once`) pins no reordering and same-image drawing once;
  - `bongocat-app` (`a_chord_draws_one_overlay_per_key_with_the_newest_on_top`) runs the full
    "key → projection → overlay resolution → render frame" chain, and compares both switch states in the same test;
  - `bongocat-config` (`a_configuration_written_before_the_key_layer_could_stack_still_loads`)
    deletes the field from the serialized current default to simulate the bytes of an old document, pinning that old data still loads in compatibility mode.
- No shared fixture cases were added. The `activeKeyOverlays` in `shared/fixtures/expected-state` is compared as a `BTreeSet` in
  `crates/bongocat-runtime/tests/shared_input_fixtures.rs` and is a **member set** rather than drawing order; `spikes/fixture-runner` also independently implements "one image per hand". Changing the fixture's `context` syntax and updating two oracles for a mode that exists only after opting in
  would expand the fixture contract "edge semantics of the input state machine" into a "render-order contract". Stacking order is instead pinned by the four real-implementation tests above,
  and the app one covers exactly the same `active_keys` the fixture declares as members.
- No real-machine verification was run: this time only `just check` and validation scripts under `tools/` were run on this machine (Windows); no
  Windows or macOS real-machine smoke was done. The actual look of stacking needs real-machine confirmation.
