# ADR-0049: Semantic separation of the Globe key and `Fn`

Status: Accepted (2026-09-19)
Depends on: ADR-0041 (complete key vocabulary and binding coverage), ADR-0042 (a key action triggers only when its key image exists), ADR-0038 (left/right Alt key image naming and legacy-name compatibility), ADR-0037 (in-app import of BongoCatMver models)

## Context

The requirement is "F1–F24 and the macOS bottom-left Globe key must both be supported completely, and must not share one image". After archaeology, one premise needs correction:
**there is no sharing today, and `Fn` was never the name of the Globe key.**

Facts that determine the shape of this ADR:

1. **`Fn` is an "F-number wildcard", not the Fn key.** Its only producer is the legacy
   `pre-refactor:src/composables/useDevice.ts:105-110`:

   ```js
   if (key.startsWith('F') && unsupportedKey) {
     nextKey = key.replace(/F(\d+)/, 'Fn')
   }
   ```

   It applies only to `F<number>` keys for which the model has not drawn a per-key image. The
   `resources/models/{standard,keyboard}/resources/left-keys/Fn.png` files shipped with the two
   built-in keyboard models (one of each model's 55 key images) are that shared image. The physical
   Fn key is called `Function` in `rdev`, has no digit after `F`, and does not match that regex.

2. **In the legacy version the Globe key's name is `Function`, and it is reachable.** `rdev`'s macOS
   table `const FUNCTION: CGKeyCode = 63;` maps to `Key::Function` (upstream
   `rdev/src/macos/keycodes.rs:36,274`), `pre-refactor:src-tauri/src/core/device.rs` derives names with
   `format!("{:?}", key)`, and the legacy model store's key set is the model package's own filename
   stems (`pre-refactor:src/pages/main/index.vue:82`). A model that provided `Function.png` therefore
   could draw the Globe key in the legacy version — known built-in and community models simply never
   shipped that image.

3. **The Globe key is completely unreachable in BongoCat.** `map_key_code` in
   `bongocat-platform/src/macos.rs` has no arm for keycode `63`, and the `FlagsChanged` branch looks up
   the table before decoding (same file, `1636-1641`); when the lookup misses it counts the key in
   `unmapped_keys` and drops it. Only that one arm is missing: `ModifierDecoder` has recognised 63 for
   a long time (`modifier_family_bit` contains `63 => MaskSecondaryFn`).

4. **`Fn` cannot be the name of two keys at once.** If the Globe key were named `Fn`, then the
   `Fn.png` in old packages (the shared function-key image) and the new Globe key artwork would share
   a name, and import normalisation could not tell them apart. This product does not migrate (AGENTS.md
   §4.1), so models already installed in user data roots will not be re-normalised. The result would be
   pressing F3 to draw the Globe picture and pressing the Globe key to draw the function-key picture —
   a regression in both directions, with no normalisation rule that can satisfy both sides. This is
   not a trade-off; the design itself does not work.

5. **The Globe key is not on the HID Keyboard/Keypad page.** It is Apple vendor page `0xFF`, usage
   `0x03` (`KeyboardFn`). No `0x04..=0xe7` interval covers it, so naming, bindings, and the union of
   both contracts must list it explicitly.

## Decision

### 1. Globe key = `Globe`

`bongocat-render` adds `GLOBE_KEY_USAGE: u16 = 0xff03` (the folded value `0xff00 | 0x03`) as the single
source shared by all six places; `bongocat-runtime::PhysicalKey::GLOBE` is that value, and the keycode
table in `bongocat-platform` also refers to it instead of repeating the number.

Not `Fn`: see fact 4. Not `GlobeKey`: the vocabulary has no `*Key` suffix, while `KeyA`…`KeyZ` is the
existing W3C `KeyboardEvent.code` spelling and adding a suffix would make it read as the same family.
`Function` is the legacy name, but it differs from the function-key fallback name `Fn` by only two
characters while meaning something different — this repository has already been bitten by a
near-identical pair such as `Backslash`/`BackSlash` (ADR-0050), and the vocabulary should not carry
another pair like that.

### 2. `Fn` keeps its original meaning; `Fn.png` is neither renamed nor migrated

`Fn` is the shared fallback image name for F1–F24, and that meaning is already correct. Renaming it
would move every existing model's function-key artwork onto the Globe key: a behaviour regression for
all existing models, and a direct conflict with "import must stay compatible with legacy image
assets".

The candidate lists for the Globe key and the function keys are **fully disjoint**:

```text
F1 … F24 (0x3a..=0x45, 0x68..=0x73) → F1 … F24, Fn
0xff03   (Globe)                    → Globe, Function
```

A model that only provides `Fn.png` cannot draw the Globe key; one that only provides `Globe.png`
cannot draw the function keys.

### 3. Globe key candidates and legacy-name compatibility

`Function` is the legacy version's reachable name for the same physical key, and it sits after the
most specific name. Import normalisation renames
`resources/{left-,right-}keys/Function.png` to `Globe.png`; the runtime `Function` candidate ensures
that packages **already installed** (which will not be re-normalised) still draw. This is isomorphic to
ADR-0038's handling of `AltGr`.

### 4. macOS maps keycode 63

`map_key_code` gets `63 => PhysicalKey::GLOBE.hid_usage()`. Windows gets no mapping: the Fn key is
handled by keyboard firmware and Raw Input never reports it, so there is no code to map.

### 5. Mver conversion fills in F13–F24

`legacy_virtual_key_name` adds `0x7C..=0x87` → `F13`…`F24`. `VK_F13`…`VK_F24` = `124`…`135` are
consecutive constants in the `windows` crate's `Win32/UI/Input/KeyboardAndMouse`, which can be
cross-checked offline; they are not a guessed hardware table. The Globe key does not exist in the
legacy code space, so conversion never outputs `Globe.png`.

## Explicitly not done

- **Do not rename `Fn.png`**, for the reason in Decision 2.
- **Do not add any built-in artwork for the Globe key**: both built-in keyboard models and `gamepad`
  stay as they are, and pressing the Globe key produces no action (ADR-0042's missing-image rule).
- **Do not add a Windows mapping**: Fn is handled by firmware, and Raw Input does not report it.
- **Do not guess Windows scan codes for F13–F24**: the repository already decided in TODO
  `P4-MODEL-LEGACY-SOURCE` that there is "no scan code to rely on; do not guess a value", and that
  decision stands. On macOS, Carbon has no `kVK_F21`…`kVK_F24`.
- **Do not change the bounds of `FUNCTION_KEY_USAGES`**: the `Fn` fallback still covers only
  `0x3a..=0x45` and `0x68..=0x73`.

## Residual risks and items to verify (must not be treated as confirmed)

1. **F21–F24 are "named, but unreachable on both platforms"**: Windows scan codes are not filled in
   (see above), and macOS has no matching keycodes. The vocabulary keeps them so models can draw the
   images up front; it does not claim that the platforms can report them.
2. **The Globe key has not been verified on real macOS hardware**: whether periodic reconciliation with
   `CGEventSourceKeyState(63)` wrongly releases the Globe key has only synthetic event evidence (see
   Verification); real HID state has not been tested.
3. **The `Function.png` compatibility path is covered only by unit tests**: there is no sample of an
   old model in a real user data root, and it is unclear whether `Function.png` exists in the wild
   (it never shipped with any known model).
4. **The name `Fn` is still easy to misread**: it reads like the Fn key. This ADR chooses not to touch
   it (renaming would regress existing models), at the cost of having to stress the point repeatedly
   in documentation; the doc comment on `bongocat-live2d::key_name_candidates` already says so.
5. **The Globe key belongs to the left hand**: consistent with the rest of the keyboard area, but the
   paw placement has not been confirmed visually on real hardware.
6. **The `bongocat-overlay` preview tool does not know the Globe key**
   (`preview_input_bindings`, `macos/switch_preview.rs` / `windows/switch_preview.rs`). That table is
   stuck in its pre-ADR-0041 form, lacks even F1–F12, and is unaware of key images. ADR-0042 residual
   risk 4 already records that it is a manual diagnostic tool and was not brought in line in this
   change. `just preview` therefore does not cover the Globe key.

## Verification

Completed (2026-09-19, local macOS / aarch64):

- `bongocat-live2d`, 55 tests (2 new):
  `the_globe_key_never_shares_an_image_with_the_function_row` asserts that the candidates for `0xff03`
  are exactly `["Globe", "Function"]`, that the F1–F24 candidates contain neither `Globe` nor
  `Function`, and uses synthetic assets to assert that `Fn.png` cannot draw the Globe key and that
  neither `Globe.png` nor `Function.png` can draw a function key;
  `every_key_image_name_the_conversion_can_install_resolves_to_a_key` (see ADR-0050).
- `bongocat-platform`, 62 tests (1 new):
  `this_adapter_reports_f1_through_f20_and_the_globe_key_only` iterates over every `u16` keycode and
  asserts that the reachable function keys are exactly `0x3a..=0x45` ∪ `0x68..=0x6f` (F1–F20) and that
  `0xff03` is the only output outside the `0x07` page;
  `mac_key_codes_map_to_usb_hid_usages` adds `map_key_code(63) == Some(PhysicalKey::GLOBE)`.
- `bongocat-runtime`, 74 tests (1 new):
  `the_globe_key_projects_through_the_model_snapshot_like_any_other_key` runs the full path
  input → binding → `model_snapshot`, proving that it does not index usages by position, does not
  narrow to `u8`, and is completely inert when unbound.
- `bongocat-app` `--lib` (1 new): `the_globe_key_binds_only_for_a_model_that_ships_its_image` asserts
  that none of the four built-in/installed models binds the Globe key, while a model that provides
  `Globe.png` or `Function.png` binds it to the left hand.
- `bongocat-model` (2 new): `the_globe_key_image_is_renamed_from_its_pre_rename_stem` asserts
  `Function.png` → `Globe.png` and that `Fn.png` is kept as it is.
- **Mutation verification**: each of the six changes was reverted one at a time (remove the naming
  arm, remove the keycode arm, remove the normalisation entry, change `BackSlash` back to the old
  spelling, remove the F13 arm, remove the binding statement). The corresponding tests all turned red
  (exit 101); each change was then restored and the file contents were checked to match.

**Not run**: the Globe key and paw placement on real macOS hardware, real Windows hardware, regression
on real community models, and clicking in the real UI.
