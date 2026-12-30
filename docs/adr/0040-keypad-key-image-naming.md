# ADR-0040: `Kp*` naming for keypad key images and fallback to main-keyboard key images

Status: Accepted (2026-09-17)
Depends on: ADR-0039 (key image naming and legacy-name compatibility for main Enter and keypad Enter), ADR-0038 (key image naming and legacy-name compatibility for left/right Alt), ADR-0037 (in-app import of BongoCatMver models), ADR-0004 (reconcilable input state)

## Context

ADR-0039 separated the naming of main Enter (HID `0x28`) and keypad Enter (HID `0x58`), and explicitly recorded "wire `Kp0..Kp9`, `KpMultiply`, etc. into runtime candidates" as follow-up work. This ADR is that step.

The facts that shape this ADR:

1. **The keypad is one block, HID `0x53`…`0x63`, and both platform adapters have long mapped the whole block correctly.** Windows' `map_scan_code` (non-extended `0x37/0x47..0x53`, extended `(0x1c,E0)`, `(0x35,E0)`) and macOS's keycode table (`65/67/69/71/75/76/78/82..92`) both produce these usages, each with its own contract tests.
2. **No model has ever drawn dedicated keypad images.** The preset `standard`/`keyboard` models' `left-keys` contain no `Kp*.png`; the real samples collected in ADR-0037/0038/0039 (Undertaker, classic keypad, Bongo Cat v0.16) have none either. Keypad Enter only became drawable after ADR-0039 by falling back to `Enter.png`; the remaining keypad keys draw nothing.
3. **`key_name_candidates` has almost no candidates for the keypad.** Before the change there was only `0x58 → KpEnter, Enter`; `0x53..=0x57` and `0x59..=0x63` all fell into `_ => function_key` (`None`), leaving an empty candidate list.
4. **`InputState::model_snapshot` drops keys with no hand assignment.**
   `bongocat-app::input_bindings_for_model`'s hand table contains only `0x04..=0x27`, the two function-key ranges, `0x28..0x2c`, `0x35/0x38/0x39/0x4c`, `0x4f..=0x52` (right hand), and modifier keys — none of the keypad block. Therefore **the fallback ADR-0039 added for `0x58` is unreachable in practice**: the `KeyPress` from pressing keypad Enter is dropped in the `hand_for == None` `None => {}` branch, and `resolve_key_overlays` is never called. This is the same gap as the unreachable per-key function images (recorded and closed in the function-key item), and is why this ADR must also change the bindings.
5. **The `Num` prefix belongs to the main number row, and the `Kp` prefix belongs to the keypad.** `key_name_candidates(0x1e..=0x27)` outputs `Num1..Num0`; the legacy table for Mver conversion (VK `0x60..0x6F`) outputs `Kp0..Kp9`, `KpMultiply`, `KpPlus`, `KpMinus`, `KpDecimal`, and `KpDivide`; ADR-0039 decision 1 already brought `KpEnter` into this vocabulary.

## Decision

### 1. Keypad-to-main-keyboard correspondence list

Every keypad key that produces **the same character** as a main-keyboard key falls back to that main-keyboard key image; the remaining keys have no correspondence. (After ADR-0041 completed the main-keyboard vocabulary, `KpMinus`/`KpDecimal` also gained a corresponding key; see the table below.)

| Keypad key | HID | Main-keyboard key | Main-keyboard HID | Reusable key image | Fallback candidate |
| --- | --- | --- | --- | --- | --- |
| NumLock | `0x53` | — | — | — | none |
| KpDivide `/` | `0x54` | `/` Slash | `0x38` | `Slash.png` | `Slash` |
| KpMultiply `*` | `0x55` | `Shift`+`8`, no standalone key | — | — | none |
| KpMinus `-` | `0x56` | `-` Minus | `0x2d` | no model provides `Minus.png` yet | `Minus` |
| KpPlus `+` | `0x57` | `Shift`+`=`, no standalone key | — | — | none |
| KpEnter | `0x58` | Enter | `0x28` | `Enter.png` | `Enter` |
| Kp1 … Kp9 | `0x59..=0x61` | 1 … 9 | `0x1e..=0x26` | `Num1.png` … `Num9.png` | `Num1` … `Num9` |
| Kp0 | `0x62` | 0 | `0x27` | `Num0.png` | `Num0` |
| KpDecimal `.` | `0x63` | `.` Dot | `0x37` | no model provides `Dot.png` yet | `Dot` |

HID `0x64` (`Keyboard Non-US \ and |`) is not a keypad key but the extra ISO/ABNT2 key, and this ADR does not handle it.

### 2. Candidate order: exact name first, main-keyboard counterpart second

Candidate order in `key_name_candidates`:

```text
0x53         → NumLock
0x54         → KpDivide, Slash
0x55         → KpMultiply
0x56         → KpMinus, Minus
0x57         → KpPlus
0x58         → KpEnter, Enter
0x59..=0x62  → Kp1 … Kp9, Kp0, then Num1 … Num9, Num0
0x63         → KpDecimal, Dot
```

- Exact name first: if a model draws a dedicated `Kp*.png`, the dedicated image is used, exactly as in ADR-0039's rule for `KpEnter`.
- Main-keyboard counterpart second: no known model draws keypad images, so this fallback is what users actually see. The fallback still lives in `key_name_candidates` (the resource-loading layer) and does not require models to provide extra images. Once a model adds `Kp*.png`, it is automatically preferred, but it **must be placed in `left-keys`** — `resolve_key_overlays` looks up resources only in the directory for the pressed side (see decision 3).
- The three keys with no counterpart keep only their exact names. `*` and `+` are obtained on the main keyboard only through `Shift` (`NumLock` has no counterpart at all), and the main key area has no images for those two keys, so they still draw nothing when missing. No misleading mappings such as "borrow `Num8` for `*`" are introduced.
- Number-table reuse: the new `KEYPAD_DIGIT_NAMES` (`Kp1…Kp9, Kp0`) is index-aligned with the existing `KEY_NUMBERS` (`Num1…Num9, Num0`), so one `hid_usage - 0x59` indexes both tables and they cannot drift apart.

### 3. Bind the entire keypad block to the left hand

`bongocat-app::input_bindings_for_model` adds `0x53..=0x63` → `HandSide::Left` for keyboard models (`Installed` or the preset `standard`/`keyboard`).

- **This step is a necessary prerequisite, not an optional optimization**: keys with no hand assignment are dropped in `InputState::model_snapshot`, so the fallback would never be reachable (fact 4). Adding only candidates without changing the bindings would leave dead code that cannot run in practice.
- **Why the left hand**: `resolve_key_overlays` looks up resources only in the pressed side's directory, and the reusable `Num*.png`/`Enter.png`/`Slash.png` exist only in `left-keys`; the preset `standard` model does not even have a `right-keys` directory, and `keyboard`'s `right-keys` contains only four arrow-key images. Binding to the right hand would make this ADR's fallback unreachable for every known model. The cost is that pressing a keypad key moves the left paw — an acceptable approximation for a "display degradation". The same side strictness also means **a model adding keypad images must put them in `left-keys`**: a `Kp*.png` in `right-keys` is unreachable under the left-hand binding (see residual risk 2).
- `0x4f..=0x52` is untouched: arrow keys remain right-handed, and `standard` still does not bind arrow keys (consistent with the existing contract tests).
- The preset `gamepad` model keeps its button-only mapping and does not bind keyboard keypad keys.

## Explicit non-goals

- **Do not add any `Kp*.png` to the preset models**: without dedicated artwork, fallback is the expected behavior (same as ADR-0039 decision 3).
- **Do not introduce a text/glyph rendering pipeline**: the renderers (`bongocat-render`, `bongocat-overlay`) currently have only textured quads, with no font resources, glyph atlas, or text shader. "Show its readable name" therefore lands as "resolve the readable name to an existing key image", exactly isomorphic to ADR-0039's `KpEnter → Enter`; real on-screen text would need font resources plus both D3D11 and Metal text pipelines, which is a separate change.
- **Do not change `resolve_key_overlays`' side strictness**: not drawing when the same-side resource is missing is an existing contract (Technical Design §11), and it is not relaxed to a cross-side lookup for the keypad.
- **Do not handle HID `0x64`**: an ISO/ABNT2 extra key, not a keypad key.

## Residual risks and items to verify (not to be treated as confirmed)

1. **Real keypad events are still unverified**: both platform adapters' mappings are existing code with contract tests; this change adds no on-device key verification; Windows is also subject to the existing cross-compilation limitation.
2. **The left-hand binding is a product approximation, and it dictates that keypad artwork can only live in `left-keys`**: pressing a keypad key lowers the left paw; a `Kp*.png` placed in `right-keys` is unreachable under the left-hand binding. If right-hand artwork for the keypad is produced later, the binding would have to move to the right hand at the same time (at which point the fallback would lose the `Num*`/`Enter`/`Slash` in `left-keys`), and decision 3 would need rewriting. Note that `bongocat-model-store`'s Mver conversion chooses the output directory from the legacy `lefthand`/`righthand` lists (`OUTPUT_LEFT_KEYS`/`OUTPUT_RIGHT_KEYS`), so a hand-written legacy table that puts keypad codes in the right-hand list would land its output in `right-keys`; no known real sample contains keypad codes, so no such output exists today.
3. **`NumLock`, `KpMultiply`, and `KpPlus` still draw nothing**: the main keyboard has no such keys (`*` and `+` are reachable only through `Shift`), so there is no image to borrow. This is not a defect introduced by this ADR, but users may expect feedback for them too.
4. **`0x64` still has no candidates**: Windows' `map_scan_code` maps scan code `0x56` to `0x64` (the ISO/ABNT2 extra key), and that key still does not draw after this ADR, unchanged from before.

## Verification

Completed (2026-09-17, local Windows / x86_64-pc-windows-msvc):

- `bongocat-live2d` 48 tests (2 added):
  `keypad_keys_name_themselves_and_fall_back_to_their_main_keyboard_twin` pins the candidate list for the whole `0x53..=0x63` block (including the five keys with no fallback listing only their exact name);
  `shipped_keyboard_models_draw_the_keypad_from_the_main_keyboard_artwork` uses the real preset `standard`/`keyboard` models to assert that the twelve keypad keys resolve to `Num1..Num9`, `Num0`, `Enter`, and `Slash` in `resources/left-keys/`, and asserts that the preset models indeed contain no `Kp*` images and the five keys with no counterpart resolve to empty (draw nothing).
- `bongocat-app` `--lib` 124 tests (1 added):
  `keyboard_models_assign_the_whole_keypad_block_to_the_left_hand` asserts the left-hand binding of the whole keypad block for all three keyboard models, and that arrow keys `0x4f..=0x52` are still right-handed on `Installed`/`keyboard` and the preset `gamepad` binds no keypad keys.
- All six gates of `just check` passed: `cargo fmt --all -- --check`; `cargo clippy --locked --workspace --all-targets --all-features --exclude bongocat-app -- -D warnings`; `cargo clippy --locked -p bongocat-app --all-targets --features storage-test-injection -- -D warnings`; `cargo clippy --locked -p bongocat-app --all-targets --features production -- -D warnings`; `cargo test --locked --workspace`; `cargo check --locked --workspace --release`.
  (Note that `cargo clippy --workspace --all-features` without `--exclude bongocat-app` fails because `storage-test-injection` and `production` are mutually exclusive; this is an existing constraint, not introduced by this ADR.)

**Not run**: real Windows key presses, macOS build and key presses, real UI clicks, keypad regression on real community models (no sample draws keypad images, so there is no comparable artifact evidence).
