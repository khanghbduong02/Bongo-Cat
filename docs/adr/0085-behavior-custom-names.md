# ADR-0085: Custom names for motions and expressions

Status: Accepted (2026-10-06)
Related: ADR-0067 (config namespaces and model identity), ADR-0079 (optional-read convention for new config fields)
Requirement: Issue #1111

## Context

Issue #1111 reports: on the shortcuts page, a model's motions and expressions are shown by
position number, like "Motion 1" and "Expression 1", while the resource names inside the model
package are internal numbered spellings. They do not match the one the user has in mind, so every
time one has to recount positions to confirm which key was recorded. This is especially awkward
with many motions and expressions: to bind a key to the 7th motion, one first has to confirm what
number it currently shows as.

The issue also sets the bounds: unnamed rows keep the current numbering, users are not forced to
name everything; names are saved with the model; length must be bounded and blank names rejected;
renaming does not affect existing shortcut bindings or playback previews.

Two existing facts determine the implementation shape:

- **Row labels are numbered by position, and that is the only numbering implementation.**
  `presentation::shortcut_rows` flattens the behaviors a model declares ("all motion groups first,
  then all expressions") into `BehaviorOrdinal`, and `shortcut_behavior_name` derives "Motion 3"
  from it. Numbering runs continuously across motion groups and does not repeat within a category;
  adding a second numbering scheme would make "Motion 3" point at different behaviors on the two
  pages.
- **A row's label sits next to a control that starts recording on press.** In `shortcut_page`,
  clicking anywhere inside a row's chord frame starts recording, and Enter does too; the three
  controls' tab indices are assigned per row ×3 and pinned one by one by tests.

## Decision

### 1. `model.behavior_names` is one row per model per behavior, empty by default

`Vec<ModelBehaviorName>`, each row is `{ model: ModelIdentity, behavior_id: String, name: String }`.
Default `[]`, field carries `#[serde(default)]`.

The default is exactly the issue's "unnamed keeps numbering". A required new field would instead
make every `config.json` written before the field existed fail to parse, fall through "latest valid
backup → default config", and lose user settings — the same reason as ADR-0079 §1.

Row identity uses the full `ModelIdentity` plus `behavior_id`, sharing the **same spelling** with
shortcut bindings and random-play checks (`bongocat_config::ModelBehaviorAction::behavior_id`).
This layer is deliberate: the string appears in three places in config, and writing another
formatting function anywhere would cause either "two behaviors under the same declaration order"
or "wrong behavior after a model update", and neither fails compilation. Both the window side and
the app side go through the single implementation in `bongocat-config`.

Validation: valid model id, parseable `behavior_id`, at most one row per model per behavior, name
non-empty after trim, bounded length `MODEL_BEHAVIOR_NAME_MAXIMUM_CHARS` (64), no control
characters. The name is the row's own display text; a value that is too long or unprintable becomes
the page's own problem rather than the model's.

### 2. A blank name deletes; it is not a name

`set_model_behavior_name` deletes the row first, and writes it back only if the trimmed name is
non-empty. Clearing a text field means "return to the numbered label", so it is a delete request;
storing the empty string would make the page itself decide whether an empty name counts as a name.
Both the window and config sides trim and bound the length, using the **same constant**: the window
must not send a value that config will reject.

### 3. The label prefers the name; the rest of the row is unchanged

`ShortcutRow` gains a `custom_name: Option<String>`, and `name()` uses it first, then falls back to
the numbered label. `Option` rather than `String`: unnamed is the normal state, and `None` means
the page does not have to invent placeholder text for it.

Renaming leaves the capture target, play control, clear control and recorded chord alone — it only
replaces the label text. The app command therefore does not need to touch the shortcut table, and a
chord being recorded during a rename is not cancelled either.

### 4. Renaming happens inline: an edit icon after the name, and only the icon starts editing

This is the only non-obvious trade-off in this ADR.

The initial decision was a separate dialog, because a row's chord frame starts recording on any
click inside the frame, and Enter does too, so putting a text field in that row seemed to have to
share focus and tab order with the "press Enter to start recording" control. But that sharing does
not actually exist: the row's label and the chord frame are **siblings**, not parent and child, and
keyboard events only bubble along the focus path; while the field has focus, the frame's key
handler is not on the path at all. Paying the cost of a dialog for a conflict that does not exist is
not worth it — a dialog splits "the name being edited" and "the name currently being read" onto two
surfaces, and after editing the user still has to confirm which row was changed.

It is therefore changed to the component library's standard editable-text shape, with only one
entry point:

- **An edit icon after the name** (the same `SquarePen` used for model card renaming); clicking it
  swaps the name in place for a text field. The field is prefilled with the row's current label, so
  the user edits something visible rather than retyping it from memory.
- **The name itself stays plain text and is not clickable.** Anyone who has read a heading has seen
  this trap: trying to select text to copy, clicking slightly off starts renaming instead. With
  only the icon as the entry point, the two intents "view the name" and "change the name" are
  separated under the pointer.
- **The field carries no controls of its own**: Enter saves, Escape discards, and the field losing
  focus to somewhere else counts as saving — a half-typed name is not thrown away because the user
  glanced elsewhere. While the field still shows the row's current label, saving is a no-op and
  sends no request.
- **Only one field is open at a time**; opening another row's editor first commits the open edit
  rather than discarding it.
- Field width, font size and row height reuse the model rename input constants: two rename inputs
  that look different would make the same text read like two different values.

The row's three controls (capture, play, clear) keep their positions, tab indices and existing
`shortcut_page` tests unchanged — the rename surface **grows out of the name**, not a fourth control
on the row; the edit icon is not a tab stop either. The edit icon carries a one-word tooltip
("Rename"), and the rename surface has no other explanatory copy: the rule that an empty field
restores the numbered label lives in the config contract, not in the UI.

The cost must be stated clearly: **this row has no fourth tab stop**, so keyboard-only users cannot
reach renaming with Tab alone. Per ADR-0054's visual-first convention, this project keeps no
assistive-technology tree or hidden actions; the visible label is the entry point. This is a
conscious trade-off, not an omission.

### 5. Names travel with the model and are deleted with it

The snapshot carries named rows only for the **current model**, filtered by the config's catalog
entry to drop behaviors the model no longer declares — whether a behavior still exists is a
property of the model package, and a row pointing at a name that no longer exists has nowhere to
live on the page.

Deleting an imported model clears its names in the **same commit** as cleaning up `last_expressions`
and `gamepad_auto_switch`: separate writes would leave a window where config still remembers a model
the store no longer has. When a built-in model and an imported model share a name, the built-in row
is kept, because it refers to a different model (same rule as remembered expressions).

## Consequences

- Users can give each motion and expression their own name; unnamed rows show exactly the same
  "Motion N / Expression N" as before the upgrade.
- The shortcuts page's three controls, tab indices, capture semantics, play and clear are unchanged.
- Names are display text only: runtime is unaware of them; renaming does not touch the shortcut
  table and does not cancel an in-progress capture.
- Automation contracts all land on the real implementation:
  - `bongocat-config` (`a_configuration_written_before_behaviors_could_be_named_still_loads`,
    `a_behavior_name_is_parsed_bounded_and_held_once_per_behavior`) removes the field from the
    serialized current default to simulate the bytes of an old document, and pins parsing, length,
    printability and "one row per behavior";
  - `bongocat-app` (`a_behavior_name_is_stored_and_read_back_for_its_own_model`,
    `renaming_the_same_behavior_replaces_its_row`,
    `clearing_a_behavior_name_removes_its_row`,
    `the_same_behavior_of_two_models_is_two_rows`, `a_name_is_trimmed_before_it_is_stored`) covers
    writing, overwriting, clearing, cross-model and trim;
  - `bongocat-ui` (`a_named_behavior_shows_its_name_instead_of_its_number`,
    `an_unnamed_behavior_keeps_its_numbered_label`,
    `a_name_only_lands_on_the_behavior_it_belongs_to`,
    `naming_a_behavior_leaves_its_binding_and_play_control_alone`,
    `an_application_command_is_never_named`,
    `a_stored_name_is_bounded_and_carries_no_control_characters`,
    `a_confirmed_rename_sends_the_row_identity_it_was_opened_from`,
    `the_pencil_opens_the_field_the_label_opens`,
    `escape_leaves_the_field_without_writing`,
    `saving_an_unchanged_label_writes_nothing`,
    `the_field_replaces_the_label_and_the_row_keeps_its_controls`,
    `opening_another_rows_editor_commits_the_one_that_was_open`) covers label resolution, a name
    not landing on another behavior, "renaming leaves binding and play control alone", the command's
    own identity and revision, the shared length bound in window and config, and rendered inline
    editing: clicking the label, clicking the icon, Enter, Esc, the no-op and committing the open
    edit;
  - `shared/config/fixtures` adds 1 accept and 5 reject cases (unparseable `behavior_id`, blank
    name, control characters, two rows for one behavior, invalid model id).
- Among shared fixtures, only `default.json` adds this key: the new field is optional, and the
  other 48 keep having no such key, which is exactly the "old documents still load" they exist to
  verify.
- `spikes/config-store` keeps its own `NativeConfig` copy and asserts that it serializes
  byte-for-byte identically to `shared/config/fixtures/default.json`, so it must be updated here
  too when product defaults gain a field. `just check` does not cover `spikes/`; missing it is only
  reported by one CI job, so it is updated separately.
- No on-device verification ran: only `just check` and validation scripts under `tools/` ran on
  this machine (macOS), with no macOS or Windows on-device smoke. The inline field's look at
  800×600 and Windows 125/150/200%, and the discoverability of the edit entry point, need on-device
  confirmation.
