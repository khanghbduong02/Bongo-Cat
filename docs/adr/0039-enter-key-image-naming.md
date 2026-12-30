# ADR-0039: Key image naming for main Enter and keypad Enter, and legacy-name compatibility

Status: Accepted (2026-09-17)
Depends on: ADR-0038 (key image naming and legacy-name compatibility for left/right Alt), ADR-0037 (in-app import of BongoCatMver models), ADR-0036 (model import source detection and staging boundary; **that ADR was withdrawn on 2026-09-22**), ADR-0004 (reconcilable input state)

Revision (2026-09-22): after ADR-0036 was withdrawn, the only model source left is a directory, so the archive half of "two sources: directory and `.zip`" in decision 4 of this document no longer applies. **The naming decision itself is unchanged.**

## Background

ADR-0038 handled the `rdev` legacy names for left/right Alt, but the same `rdev` vocabulary has a second problem: the key image for the main Enter key
(HID usage `0x28`) is called `Return`. Repository preset models
(`resources/models/{standard,keyboard}/resources/left-keys/Return.png`) and real community models
(community character models and `Bongo Cat v0.16/BongoCat`'s standard mode) all carry `Return.png`, and runtime
`key_name_candidates(0x28)` also looks up that name — the two are consistent, but `Return` is not an HID-semantic name.

The more practical gap is the keypad: keypad Enter is a different physical key (HID `0x58`, Windows Raw Input
make code `0x1c` + E0 extended bit, macOS keycode `76`); `bongocat-platform` maps it correctly to `0x58` on both platforms, but `key_name_candidates` has no candidates for `0x58` — pressing keypad Enter draws nothing.
The old vocabulary has no name for it either: scanning all real samples on this machine (a character model, a keypad model, and Bongo Cat v0.16),
no model provides artwork for keypad Enter, and the old product was completely unaware of it.

Two facts shape this ADR:

1. **The `Num` prefix is already taken by the number row in the product vocabulary.** `key_name_candidates(0x1e..=0x27)` outputs
   `Num1..Num0` (main number row), and preset models and community models draw according to that convention. Keypad Enter cannot be called
   `NumEnter`, or it would conflict with existing semantics.
2. **BongoCatMver's key table does not distinguish the two Enters.** The legacy table uses Windows virtual-key codes + `GetKeyState`
   queries; `VK_RETURN` (`0x0D` before the `0x13` note, tutorial number `13`) is true for both main Enter and keypad Enter,
   exactly like `VK_MENU` for left/right Alt (the precedent of ADR-0038 decision 4). Real samples
   (`bongo_cat_mver_0.1.6_64`) have keyboard/standard bindings that do not contain `13`, and gamepad's `13` is D-pad down,
   so this change does not affect conversion output for real samples.

## Decision

### 1. Naming scheme

| Physical key | HID usage | canonical name | Notes |
| --- | --- | --- | --- |
| Main Enter | `0x28` | `Enter` | Replaces `Return`, consistent with HID semantics |
| Keypad Enter | `0x58` | `KpEnter` | Reuses the `Kp` prefix already present in the Mver conversion vocabulary (`Kp0..Kp9`, `KpMultiply`, `KpPlus`, `KpMinus`, `KpDecimal`, `KpDivide`) |

The two names belong to different HID usages and their candidate lists do not overlap, so there is no resolution conflict.

### 2. Runtime: exact name first, `Return` is a second legacy-name leftover

`key_name_candidates` candidate order:

```text
0x28 (main Enter)    → Enter, Return
0x58 (keypad Enter)  → KpEnter, Enter
```

- `Enter` comes before `Return`: newly imported and preset models hit the canonical name; an installed model that has not been normalized
  falls back to `Return.png`, and main Enter still draws as before (the same reason ADR-0038 keeps `AltGr` — this product has no
  in-place migration path, so old installations stay usable only through a runtime alias).
- `KpEnter` comes before `Enter`: if the model drew dedicated artwork, use it; otherwise fall back to main Enter's artwork. The fallback is
  implemented in `key_name_candidates` (resource loading layer) and does not require the model to provide extra images; once a model adds `KpEnter.png`,
  it is preferred automatically. `Return` never appears in the `0x58` candidates — it was never keypad Enter's name.

### 3. Preset models renamed, frozen snapshot synchronized field by field

Under `resources/models/{standard,keyboard}/resources/left-keys/`, `Return.png → Enter.png`
(`git mv`, bytes unchanged). `shared/fixtures/model-fixtures/preset-model3-index.json` updates both
`id` and `file`; the entry moves alphabetically by id between `Delete` and `Escape`. The `spikes/model-package`
parser's `preset_model_indices_match_frozen_snapshot` passes again, meaning field-by-field equality (this also cleaned up the
untracked `resources/models/standard/resources/.DS_Store` in the working tree, the same distractor recorded in ADR-0038).
Preset models do not add `KpEnter.png`: there is no dedicated artwork, and falling back to `Enter.png` is the
expected behavior.

### 4. Package import normalization extended to `Return`

`key_names::LEGACY_KEY_IMAGE_NAMES` adds a third entry `("Return", "Enter")`, following existing rules: handle only
regular files directly under `resources/{left-,right-}keys`, keep the canonical file when it already exists and leave the legacy name in place,
and the source the user selects is always read-only input.

### 5. Mver conversion: `VK_RETURN` expands to two names

`legacy_key_names` returns `["Enter", "KpEnter"]` for keyboard-mode `0x0D` (`legacy_key_name` single-value
table changes from `Return` to `Enter`, for tests and documentation to pin the spelling); the same converted image is installed under both names and resolved at runtime
by the key actually pressed. This is exactly like the `VK_MENU → AltLeft + AltRight` expansion; gamepad mode is
unaffected (`13` remains `DPadDown`).

`0x10` (Shift) and `0x11` (Control) keep their family names unchanged — the same reason as ADR-0038 decision 4: changing them would
move the conversion-output evidence for real samples, so leave that to a separate change.

## Explicitly not doing

- **Do not introduce a third spelling such as `NumEnter`**: `Num` is already taken by the number row.
- **Do not upgrade installed models in place**: existing installations stay usable through the runtime `Return` alias (same as ADR-0038).
- **Do not wire `Kp0..Kp9`, `KpMultiply` etc. into runtime candidates in this change**: Mver conversion has long emitted these names, but
  `key_name_candidates` still does not resolve them (pressed `0x54..0x63` have no candidates and draw nothing). This is the same class of existing gap recorded in ADR-0037
  (the same as per-key artwork for function keys `F1..F12` being unreachable); no model in the repository has drawn these keys,
  the change has no real data to verify, and it is recorded as a follow-up item. This change wires only keypad Enter because it has a clear product requirement.
- **Do not do dynamic legacy-name mapping at model load time**: packages on disk should use the product's own vocabulary (same as ADR-0038).

## Residual risks and items to verify (must not be treated as confirmed)

1. **The `Return` alias was verified only in unit tests**: the whole chain was not run on a model with `Return.png` already installed in a real user data root.
2. **Keypad Enter real-machine events were not verified**: the mapping of `0x58` on both platform adapters is existing code (Windows
   `(0x1c, E0)`, macOS keycode `76`, each with contract tests), and this change adds no real-machine key verification; the Windows
   side is also subject to the existing cross-compilation limitation.
3. **If a community model has an image named `Enter.png`** (theoretically impossible; the old vocabulary never used that name),
   normalization keeps it and leaves `Return.png` — the runtime prefers `Enter`, so behavior is still correct.
4. **The Mver expansion depends on real samples not containing `13`**: once a real Mver model binds `13` in keyboard mode,
   its conversion output will include an extra `KpEnter.png` (byte-identical to `Enter.png`). This is a behavior-preserving design result,
   not a defect, but it changes that sample's output evidence.

## Verification

Done (2026-09-17, this machine macOS / aarch64):

- `bongocat-live2d` 47 tests (2 added). `enter_keys_resolve_distinct_names_with_a_keypad_fallback`
  pins the two candidate lists (`0x28 → [Enter, Return]`, `0x58 → [KpEnter, Enter]`) and the hit results for four models
  (canonical, dedicated two-image, legacy-name-only `Return`, empty resources);
  `shipped_keyboard_models_draw_both_enter_keys_from_the_renamed_artwork` asserts with real preset models that
  both `0x28` and `0x58` hit `resources/left-keys/Enter.png` and that `Return.png` no longer exists.
- `bongocat-model` 93 tests (1 added, 2 rewritten): the 3 existing `key_names` cases are extended to `Return →
  Enter` (renaming in both side directories, canonical preferred when both exist); `mver`'s
  `alt_control_codes_never_collapse_left_and_right` is extended to `0x0D → [Enter, KpEnter]` (gamepad's
  `13` remains `DPadDown`), and a new
  `one_shared_enter_binding_installs_the_same_overlay_for_both_keys` (one `13` binding produces
  `Enter.png` + `KpEnter.png` with identical bytes).
- `spikes/model-package` 15 tests all green: the frozen snapshot and re-parsed output match field by field.
- **Real community model verification** (`BONGOCAT_PACKAGE_SAMPLE` gate cases, run once for directory and once for `.zip`):

  | Sample | Legacy names | Result |
  | --- | ---: | --- |
  | Character model · standard mode (directory / zip) | 3 | `Alt.png`, `AltGr.png`, `Return.png` renamed, bytes identical, source not rewritten |
  | `Bongo Cat v0.16/BongoCat - standard mode` | 3 | Same as above |
  | Keypad model · standard mode.zip | 0 | No renaming, 15 images byte-identical |

- **Real Mver sample regression**: `cargo run -p bongocat-model-store --example model_conversion_smoke --
  --source /Users/ayang/Downloads/bongo_cat_mver_0.1.6_64` output per mode matches ADR-0037's record exactly
  (standard 31 files / 1 081 672 bytes, keyboard 23 files / 1 015 987 bytes, gamepad 28 files /
  1 082 753 bytes), confirming that the `0x0D` expansion and `Return → Enter` did not change real sample output.

**Not run**: Windows build and real-machine keys, the `Return` compatibility path for models installed in a real legacy install data root,
any real UI click (see residual risks).
