# ADR-0080: Hold one physical modifier key to temporarily restore overlay interaction

Status: Accepted (2026-10-04)
Related: ADR-0053 (the unified "gate switch" disabling-binding rule), ADR-0057 (hover hide does not apply during right-button dragging), ADR-0079 (stacked key layers)
Implementation: Issue #970

## Context

Issue #970 reports: with "Click-through" and "Hide on mouse hover" both on, the window can be neither grabbed nor seen, and the only way to drag it is to turn both off, drag it, and turn them back on. What the reporter wants is **a key they can hold down**. The issue text names both click-through and hover hide, and the maintainer confirmed handling it as the issue describes: this key pauses both together.

The scope contains two independent items, both blocked by the same requirement:

1. **At runtime**: while a configured modifier key is pressed, the overlay pauses click-through and hover hide; it restores them immediately on release.
2. **In settings**: the recorder control accepts only **one** modifier key, completes on press, and **must distinguish left from right** — Left Shift and Right Shift are two different configuration values.

Item 2 determines the shape of the whole solution. GPUI cannot distinguish left from right:

- On macOS, pressing a modifier key produces `NSFlagsChanged`; `parse_keystroke` builds a `Keystroke` only for `NSKeyDown` / `NSKeyUp`, so **pressing a modifier key produces no key event at all**;
- `ModifiersChangedEvent` carries only `modifiers: Modifiers` (four booleans) and `capslock`, with no key identity;
- On Windows, `VK_SHIFT | VK_CONTROL | VK_MENU | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN` all fall into the same branch and likewise produce only `ModifiersChanged`.

So the existing shortcut recorder field cannot be reused as the requirement demands: it works by treating modifiers first as `Modifiers` boolean bits and then letting a following non-modifier key close the capture (`shortcut_from_capture` returns `None` outright for a modifier-only combination, and a test pins that), while this feature wants exactly "one modifier key only".

The only place that knows physical keys is the application's own input pipeline. The `bongocat-platform` scan code table and macOS `modifier_device_bit` have long mapped the left and right sides separately onto HID `0xE0..=0xE7`; `bongocat_input::PhysicalKey` is the type of that channel, and the runtime's `InputState` holds the pressed set and clears it through the release, reconcile and reset paths. Therefore **both recording and runtime evaluation must read the runtime's pressed set, not UI events**.

## Decision

### 1. `ModifierKey` is a closed vocabulary of eight modifier keys, living in `bongocat-input`

`bongocat_input::ModifierKey` is `LeftControl | LeftShift | LeftAlt | LeftMeta` plus the matching `Right*` variants. A single `(ModifierKey, u16)` table provides both `ALL` and `hid_usage()`, so "order" and "usage" cannot diverge. `PressedModifiers` is the bit projection of the pressed set onto that table.

It lives in `bongocat-input` rather than the configuration crate because four layers must say the same thing: the on-disk document, the runtime's `OverlaySettings`, the settings protocol, and the overlay's own `OverlaySessionOptions`. If any layer writes its own spelling again, it can silently diverge from the usage the platform reports. This also gives `bongocat-config` and `bongocat-ui-protocol` each one more dependency edge onto `bongocat-input` — a cost this decision explicitly accepts.

Thus `bongocat-input` gains two dependencies, `serde` and `schemars`. This is a serialization format, not a subsystem; the alternative is writing a second `snake_case` enum for the same eight keys in the configuration crate, with no compile-time constraint tying it to the usage table. The `ModifierKey::name()` test also pins "the spelling equals the variant's snake_case", so renaming a variant fails that test instead of leaving an old document pointing at an old key.

### 2. `input.pressed_modifiers` is the only way to read this setting

`InputSnapshot` gains `pressed_modifiers: PressedModifiers`, computed by `InputState::snapshot` during the same traversal of the pressed map (the four counters on `InputSnapshot` were already four `keys().filter()` passes; merging them into one is an incidental reduction, not extra cost).

Do not reuse `model_input.key_presses`: `snapshot_of.rs` drops any key the current model cannot draw, and modifier keys are exactly the keys models do not provide, so on this surface they mostly do not exist at all. Do not reuse the four counters either: counters cannot answer "which one".

On the overlay side it is read once, in `update_hover_presentation`, shared by both platforms through `OverlaySessionOptions::hold_modifier_pressed`. The resulting presentation is `enabled: hide_on_pointer_hover && input_running && !held` and `(click_through && !held) || hover.hidden() || idle.hidden()`. This follows the same existing rule as right-button dragging in ADR-0057: while dragging is in progress, "pointer is inside the window" counts as false.

Do not make it a new state machine, and do not add a third alpha multiplier: pausing hover hide is exactly "that state machine is turned off", and `PointerHoverHide` already explicitly resets both pending and completed hides when `enabled == false`. The cost is that after releasing the key the pointer is usually still inside the window, so the delay **starts counting again** instead of resuming an expired deadline — the same shape ADR-0057 already accepted, with a test pinning it.

`requires_window_recreation` does not include this field: like hover hide, it must take effect while the window is running, so changing the setting must not replace native window resources.

### 3. The settings-page recorder control reads the runtime's pressed set, so it has "hold" semantics

Add `SettingsCommand::ReadPressedModifiers`; the settings service reads `runtime.client().snapshot().input.pressed_modifiers` and answers directly. It must be a standalone command rather than a layer over `ReadSnapshot`: the control asks every 50ms, while building a snapshot scans the model library on disk. It is an existing atomic read on the runtime: it adds no input consumer and no service-to-UI push channel — the settings protocol is still request-reply, the UI polls, and adding a push would be a much larger change.

"Hold" semantics follow from facts rather than preference: what is read is the **pressed set**, not an edge; a quick click can fall entirely between two polls, while holding cannot. The setting itself also asks the user to hold still, so the recording gesture and the use gesture are the same gesture.

The recorder hint wording follows the shortcut recorder field, not this mechanism: `Press a key combination to record` / `Click to record a shortcut` correspond to `Press a modifier key to record` / `Click to record a modifier key`. This row therefore reads as the same gesture as the shortcuts page on the same page, and the mechanical difference (it must still be held at the next poll) is carried by "while held" in the description rather than repeated in the hint — a "long press" warning that appears only in the recorder control would make the two recorder fields look like two different things.

The rest of the control reuses existing logic as far as possible: the frame's appearance, tab position, clear button and `Escape` cancel are written like the shortcut recorder field; the display format reads the same `macos_shortcut_token` symbol table and puts a word for the side **before** the symbol (the side word before the symbol rather than a letter after it: a letter after the symbol reads as part of the symbol); non-macOS platforms spell names like `Left Shift`, using the same words as `Control+Shift+A` on the shortcuts page.

The side marker is **a word in the interface language**, switching with the resolved language (`side_left` / `side_right`), not fixed letters. The modifier symbol itself is never translated in any language, but the side marker is the only part of this row that follows the interface language — like the row's title, it is product copy; writing `L` / `R` would produce a keycap nobody can read, and the only label that reads like no human language anywhere.

All seven languages must say the same thing, so two constraints are pinned by tests:

- **One noun.** The title and the two recorder hints use the same word for the modifier key in every language. If three sentences in the same row are translated from different glossaries, the same key gets two names.
- **No language implies a duration threshold.** This feature has no threshold: however long you hold, that is how long it lasts, so titles always use a "hold" verb in every language (such as `Hold` in English), never a "long press" form — the latter also reads as "press for long enough" in some languages, and the implementation has no such duration. The recorder hint says "press" like the shortcut recorder field; the division between the two is described above.

This row is the only setting on the Model window page with a description, following the ADR-0066 criterion rather than a new convention: **a description appears only when the title and control cannot say it clearly**. It spells out the on-page titles of both settings it pauses, **in page order**: first "Click-through", then "Hide on mouse hover". Quoting the titles is the only way to attach the sentence to something on screen; describing the effects instead would make the user map "Receive mouse clicks" back to "Click-through" themselves. And read in page order, the reader does not have to reorder it in their head. Without it, a user faces a switch that "makes the window temporarily invisible and untouchable" without seeing which two settings it affects, or whether releasing will matter, and would rather leave it off. The description also enters the search index, so searching "click-through" finds this row from anywhere in the settings window.

This row is placed **last** in the Window behavior group, not next to the two items it affects. The reason is layout, not content: Click-through is on the third row and Hide on mouse hover is on the sixth row, with "Keep on screen" between them, so **no linear position puts it next to both**. Placed after the whole group, both paused switches are above it and it reads as a note on the settings above; a negating modifier appears after the items it modifies rather than before them (before would read as "this switch enables them"). The adjacent "Hide when idle" items are indeed unaffected by it; that misleading adjacency is carried by the description itself — the text is right in the row and names the other two affected settings verbatim.

Placing it on the shortcuts page is explicitly rejected: that page holds two binding scopes governed by gates (window shortcuts / model behavior shortcuts) with conflict detection rules (ADR-0052, ADR-0066), while this row is neither an application command nor a model behavior, with no gate and no conflict domain; putting it there would either escape both gates or be wrongly swept into one. Creating a separate group for it is also rejected: ADR-0066 defines that page as exactly three groups, and groups can become secondary navigation, so adding a group for one row equals adding a sidebar entry.

Tests in turn pin both of these: `the_recorder_description_names_both_settings_it_suspends` compares the description against those two catalog titles **and checks their order**, so renaming a setting, renaming it but forgetting the description, or reversing the order all fail here instead of leaving a row pointing at a switch that no longer exists on the page.

### 4. This row is not subject to a switch gate, only to structural editing blocking

ADR-0053 defines a "switch gate" as **one** switch binding the settings below it. This row is bound by two switches: `click_through` and `hide_on_pointer_hover` are both above it, but they are not adjacent to each other, so picking either as the gate source is arbitrary. A row greyed out because some unrelated switch is off is worse than a row that "stores the value and takes effect once either switch is on".

So it connects only to `editing_blocked`, consistent with step 5 (mutation method guards) of the ADR-0053 section 2 standard flow: recording and clearing are both refused while `editing_blocked`. This is an explicit deviation from that ADR's binding premise, not an omission.

### 5. Applies only to click-through and hover hide, not idle hide

Both the issue and the maintainer's confirmation name only these two. During idle hide the user is already operating input anyway (otherwise the timer would not reset), so pausing it too has no observable benefit while making "temporarily disabled" cover three behaviors instead of two. The scope therefore stays at two.

## Explicitly not doing

- **No "hold any modifier key" mode**. The requirement explicitly asks to record one specific physical key.
- **No Caps Lock in the vocabulary**. It has no left/right distinction, which conflicts with "must distinguish left from right".
- **No new input observer or push channel on the UI side**. Recording reads the runtime, the same source as runtime evaluation.
- **No caching of the held state**. Any cache would let the overlay stay interactive after the key is released.
- **No migration on the `Schema` version**. The new field is `#[serde(default)]`, missing means `null`.

## Consequences

- With click-through or hover hide on, you can hold the configured modifier key and drag the window directly, without toggling settings back and forth.
- Left and right are two independent settings, so you can use whichever hand you habitually drag with.
- There is only one spelling across configuration, runtime settings and overlay options; the usage the platform reports and the on-disk token are bound by the same table.
- The recording mechanism has "hold" semantics: one quick click may be missed, which is a direct consequence of reading the pressed set rather than an edge. The hint still says "press" like the shortcut recorder field, so this difference is invisible to the user — in practice holding works, and it is the same gesture the setting itself asks for.
- The row is not greyed out with the switches; setting it while both switches are off does not error, and the value is kept until either switch turns on.
- This setting does not participate in idle hide.

## Residual risks and items to verify (must not be treated as confirmed)

1. **Not verified on real Windows hardware.** The change covers `update_hover_presentation` on both platforms, but the Windows Raw Input and D3D11 paths cannot execute on this machine; only macOS was run on real hardware.
2. **The actual drag feel while holding was not measured.** The logic is pinned by tests (click-through narrowed, hover reset, delay restarted), but there is no measured evidence of whether there is perceptible latency from "hold" to "grab the window" on a real machine.
3. **Left/right distinction depends on the usage the platform reports.** The platform-side mappings (Windows E0/E1 prefixes, macOS `modifier_device_bit`) already have their own tests and none were added here; whether every physical key maps to the expected usage in both platform combinations was not checked on real hardware in this change.
4. **Keyboard accessibility of the recorder control has only unit-level evidence.** Tab position, the clear button and `Escape` are covered by render-test clicks; actual announcements under VoiceOver / Narrator were not measured.
5. **The real-machine cost of the 50ms poll was not measured.** It runs only while the control is armed and each poll is one atomic read, but no check under real load confirmed it has no observable effect on the settings thread.

## Verification

- `bongocat-input`: `every_modifier_names_one_distinct_left_and_right_hid_usage`, `the_two_sides_of_a_modifier_are_separate_configuration_values`, `a_stored_token_round_trips_and_anything_else_is_refused`, `the_pressed_set_projection_answers_per_modifier_and_keeps_the_sides_apart`.
- `bongocat-config`: `the_hold_modifier_stores_one_physical_key_and_defaults_to_none`, `the_hold_modifier_defaults_when_missing_from_older_data`, `an_unknown_hold_modifier_is_refused_by_the_strict_parse`, plus the `hold-modifier-to-interact` / `-unknown` pair in `shared/config/fixtures`.
- `bongocat-runtime`: `the_pressed_modifier_projection_keeps_the_two_sides_apart`, `a_reset_clears_the_pressed_modifier_projection`, `a_reconciled_release_ends_the_modifier_hold`.
- `bongocat-overlay`: `the_hold_modifier_answers_for_the_configured_physical_key_only`, `recalling_the_hold_modifier_never_replaces_the_window`, `a_hold_restores_the_overlay_and_letting_go_starts_a_fresh_delay`.
- `bongocat-app`: `the_pressed_modifier_read_reports_the_physical_key_and_moves_no_revision`.
- `bongocat-ui`: `a_held_modifier_is_recorded_as_the_physical_key_it_is`, `two_held_modifiers_resolve_to_the_same_key_every_time`, `a_cancelled_recording_writes_nothing_even_if_a_key_is_held_afterwards`, `the_recorder_frame_arms_the_recording_and_the_clear_control_does_not`, `structural_editing_blocking_renders_the_recorder_inert`, `the_recorder_names_the_side_of_the_key_it_stores`, `the_side_word_follows_the_interface_language`, `every_prompt_in_the_row_names_the_modifier_the_same_way`, `the_recorder_description_names_both_settings_it_suspends`, `the_recorder_copy_is_named_in_every_shipped_language`.
