# ADR-0041: Complete key vocabulary and binding coverage

Status: Accepted (2026-09-17)
Depends on: ADR-0040 (keypad key image `Kp*` naming and main-keyboard image fallback), ADR-0039 (main Enter and keypad Enter key image naming and legacy-name compatibility), ADR-0038 (left/right Alt key image naming and legacy-name compatibility), ADR-0004 (reconcilable input state)

## Background

ADR-0040 connected `Kp0..Kp9`, `KpMultiply` and the rest into the runtime candidates, but its scope at the time covered only the keypad, and the rationale mixed in the fact that "no model currently draws these keys". This ADR corrects that thinking: **the key vocabulary is a contract with model authors, not a list of "which images the preset models currently draw".**

The facts that shaped this ADR:

1. **The vocabulary was incomplete.** Before this change `key_name_candidates` named only letters, the number row, `Enter`, `Escape`, `Backspace`, `Tab`, `Space`, `BackQuote`, `Slash`, `CapsLock`, the four arrow keys, the keypad, modifier keys and `F1..F24`. The following usages had no arm and fell into `_ => function_key` (`None`): `0x2d` `Minus`, `0x2e` `Equal`, `0x2f` `LeftBracket`, `0x30` `RightBracket`, `0x31` `BackSlash`, `0x32`, `0x33` `SemiColon`, `0x34` `Quote`, `0x36` `Comma`, `0x37` `Dot`, `0x46` `PrintScreen`, `0x47` `ScrollLock`, `0x48` `Pause`, `0x49` `Insert`, `0x4a` `Home`, `0x4b` `PageUp`, `0x4c` `Delete`, `0x4d` `End`, `0x4e` `PageDown`, `0x64`, `0x65` `Apps`, `0x67`.
2. **The cost of a missing name is not theoretical.** `0x4c` (`Delete`) is in the left-hand table of `input_bindings_for_model`, and `resources/models/{standard,keyboard}/resources/left-keys/Delete.png` **ships with the preset models** — but with no name arm, `key_name_candidates(0x4c)` returns no candidates, so **`Delete.png` has never been drawable since it shipped**. Checking all 55 key images of both preset models one by one, `Delete.png` is the only unreachable one. This is the same class of error as the earlier gap for per-key function-key images (closed in the function-key item).
3. **Names and bindings must cover the same set.** `InputState::model_snapshot` drops keys with `hand_for == None` through `None => {}`, and `resolve_key_overlays` is never called. So "named but not bound" is just as unreachable as "unnamed" — adding names without bindings makes the vocabulary decorative. ADR-0040 already hit this pitfall (`KpEnter` had a name but no hand ownership).
4. **The scope is bounded by what the platform adapters actually produce.** Windows' `map_scan_code` produces `0x04..=0x31`, `0x33..=0x45`, `0x46..=0x4e`, `0x4f..=0x64` and the eight modifier usages `0xe0..=0xe7` (E0/E1 prefixes and non-extended codes); macOS' keycode table produces `0x04..=0x31`, `0x33..=0x45`, `0x4a..=0x63`, `0x67`, `0x68..=0x6f`, `0xe0..=0xe7`. Their union = `0x04..=0x65` ∪ `{0x67}` ∪ `0x68..=0x73` ∪ `0xe0..=0xe7`. Neither produces `0x66` (`Power`).

   > **Revision (2026-09-17, same day):** the union originally written in this fact omitted the modifier usages `0xe0..=0xe7` (they are not in any of `0x04..=0x65`, `0x67`, `0x68..=0x73`), and the binding loop in decision 2 was rewritten from that incomplete union, so the eight modifier usages lost their hand ownership: `Shift`/`Control`/`Alt`/`Meta` key presses were dropped by `InputState::model_snapshot`, the model could no longer draw modifier art such as `ShiftLeft.png`, `AltLeft.png`, `AltRight.png`, `Meta.png`, and paws stopped pressing down for them — which also simultaneously voided what ADR-0038 had done specifically for Alt images. Fix: the binding loop got `0xe0..=0xe7` → left hand back, and the union was written into the binding contract test as the **specification** (iterate `0x04..=0x65` ∪ `{0x67}` ∪ `0x68..=0x73` ∪ `0xe0..=0xe7`, assert each usage's binding equals "bound if this model can draw it"), rather than iterating only the segments the implementation happened to use. The test blind spot is the direct reason this regression slipped past `just check`: at the time both the naming test and the binding test iterated only the first three segments.
5. **The names given by the old key mapping image are the basis of the vocabulary.** It covers the standard 104/105 layout plus the keypad, including `Minus`/`Equal`/`LeftBracket`/`RightBracket`/`BackSlash`/`SemiColon`/`Quote`/`Comma`/`Dot`/`PrintScreen`/`ScrollLock`/`Pause`/`Insert`/`Home`/`PageUp`/`Delete`/`End`/`PageDown`/`Apps`, names the current code has no arm for. The spaces in the image are only typography (`Back Quote` → `BackQuote`, `Kp Divide` → `KpDivide`); actual resource names have no spaces.

   > **Image-reading conventions (2026-09-19, confirmed with the author).** The reference image has two kinds of marks that **carry no implementation semantics**, plus one note about scope; do not treat them as gaps when checking:
   >
   > - **Line wrapping in multi-word labels is typography, not part of the name.** `Back Quote`, `Control Left` and `Kp Divide` are single-segment names displayed across a line break.
   > - **The three green dots in the top-right corner (Num Lock / Caps Lock / Scroll Lock) are purely decoration**, used only to mark the three lock keys as one class. **They do not mean the app shows lock state** — the current implementation has no lock-state indicator and does not plan to add one (outside the first-release scope). Reading them as "should show a Caps Lock light" is over-interpreting the image.
   > - **The image is a physical-layout reference, not a promise that every platform can draw every key.** A few keys in the image are reachable on only one platform: `PrintScreen`/`ScrollLock`/`Pause`/`Insert` only on Windows, `Globe` only on macOS. Creating art from the image is still correct — a key a platform cannot produce just cannot be drawn on that platform; it is not a naming error. See fact 4 for platform boundaries.
   >
   > The three lock keys themselves are normal members of both vocabulary and bindings: `0x39` `CapsLock`, `0x47` `ScrollLock` and `0x53` `NumLock` each have a name (`bongocat-live2d::key_name_candidates`), and all are bound to the left hand by the `0x04..=0x65` loop in `input_bindings_for_model`; whether they can actually be drawn depends only on whether the model has the matching art (ADR-0042; the preset models do not ship these three images, so they currently do not draw — by design). Reachability follows what the two adapters actually produce: `CapsLock` (macOS keycode `57`) and `NumLock` (macOS keycode `71`) are reachable on both platforms, while `ScrollLock` is **Windows only** — macOS has no matching keycode, as the macOS-side exhaustive test's expected set does not include `0x47`.

## Decision

### 1. Name all keys of the standard layout plus keypad

`key_name_candidates` gains exact names for every missing usage above:

```text
0x2d Minus   0x2e Equal   0x2f LeftBracket   0x30 RightBracket   0x31 BackSlash
0x32 IntlHash   0x33 SemiColon   0x34 Quote   0x36 Comma   0x37 Dot
0x46 PrintScreen   0x47 ScrollLock   0x48 Pause
0x49 Insert   0x4a Home   0x4b PageUp   0x4c Delete   0x4d End   0x4e PageDown
0x64 IntlBackslash   0x65 Apps   0x67 KpEqual
```

- `0x32`/`0x64` are extra ISO/ABNT2 keys, unnamed in the old image. Reuse the existing W3C UI Events `KeyboardEvent.code` spellings `IntlHash`/`IntlBackslash` rather than inventing vocabulary; `0x64` is a usage Windows' `map_scan_code` really produces, and leaving it unnamed would leave another unreachable key.
- `0x67` (keypad `=`) is produced only by macOS (keycode `81`), and is named `KpEqual` following the existing `Kp*` scheme.
- **Naming does not depend on whether art exists.** These keys have no images today; that is a resource fact, not a naming basis.

### 2. Bindings cover the same set

The keyboard-model branch of `bongocat-app::input_bindings_for_model` collapses into one loop:

```text
0x04..=0x65 (except arrow keys 0x4f..=0x52) → left hand
F13..F24 (0x68..=0x73)                      → left hand
0x67                                         → left hand
0xe0..=0xe7 (eight modifier keys)            → left hand   ← restored by the 2026-09-17 revision, see fact 4
```

Arrow keys still belong to the right hand and still apply only to `Installed`/`keyboard`/`gamepad` (the `standard` preset still does not bind arrow keys, consistent with the existing contract tests); the `gamepad` preset is still a button-only mapping. The division "left paw draws the keyboard area, right paw draws arrow keys" is unchanged.

> **Revision (2026-09-17, same day, see ADR-0042):** this section describes the **candidate** hand table, which still covers the whole layout. The per-model bindings actually written into the runtime are the intersection of that table with "the key images this model really has": keys without an image no longer enter `InputState::model_snapshot`, so they neither drive `CatParamLeftHandDown`/`CatParamRightHandDown` nor produce a key overlay. Residual risk 1's "paw feedback even without an image" was removed by ADR-0042; the rule that naming does not depend on art existing is unchanged — once a model supplies an image, the binding recovers automatically.

### 3. `PrintScreen` is bound, but explicitly not a function key

The boundary of `FUNCTION_KEY_USAGES` (`0x3a..=0x45` and `0x68..=0x73`) is **unchanged**; `PrintScreen` does not get the `Fn` fallback. It simply gets a name and a hand as an ordinary key — which does not contradict "does not get function-key semantics". The original `must not bind PrintScreen` assertion conflated the two; this change replaces it with `function_key_name(0x46) == None` (the real boundary guarantee) + `hand_for(0x46) == Some(Left)` (the new binding fact).

### 4. The already-shipped `Delete.png` becomes reachable again

`0x4c => Some("Delete")` makes the `Delete.png` already shipped with both preset models take effect immediately. This is the only "fix an existing unreachable resource" in this change, not a new capability.

## Explicitly not doing

- **No new preset art for these keys**: names come first, images are decided by the model; the preset models stay as they are.
- **Do not name usages platform adapters cannot produce**: `0x66` (`Power`) is not mapped on either side and stays unnamed (a test asserts this).

> **Revision (2026-09-19):** the above rule's principle was "do not invent names for purely theoretical usages", but its wording was too broad at the time and was not fully followed. `Apps` (`0x65`) was named and bound, yet **neither platform can produce it**: Windows' `map_scan_code` E0 branch has no `0x5d` (the extended scan code for the menu key), and macOS' `map_key_code` has no `110` (`kVK_ContextualMenu`). A key that can never be produced never enters the binding table, so `Apps.png` had never been drawable — name, binding and documentation were all "in place", only the platform layer was not. The same day, both mappings were added (Windows `0x5d => 0x65`, macOS `110 => 0x65`), and **each adapter got an exhaustive assertion** pinning item by item "which usages this adapter actually produces": `bongocat-platform::macos::tests::this_adapter_reports_exactly_the_keycodes_the_platform_defines` and `bongocat-platform::windows::tests::this_adapter_reports_exactly_the_scan_codes_the_platform_defines` (see TODO item 90).
>
> The revised principle has two layers that must not be confused again:
>
> - **The vocabulary may name unreachable keys.** A name is a contract with model authors: if a model provides the art it must take effect, regardless of whether any hardware today can press it. `IntlHash` (`0x32`, macOS gives ISO `#` and ANSI `\` the same keycode) and F21–F24 (`0x70..=0x73`, no Carbide keycode and no Windows scan code to rely on) belong to this class and stay as they are.
> - **The statement "some adapter can produce it" must be backed by that adapter's own assertion**, and must not be inferred from a union. The union in fact 4 of this ADR and both comments on `adapter_keyboard_usages()` were once broader than the facts.
- **Do not change the side strictness of `resolve_key_overlays`**: not drawing when the same-side resource is missing is an existing contract.
- **Do not change the boundary of `FUNCTION_KEY_USAGES`**: `PrintScreen` is still not a function key.

## Residual risks and items to verify (must not be treated as confirmed)

1. **The binding set grew, which is a behavior change**: punctuation keys, `PrintScreen` and navigation keys now make the left paw press down (previously they had no reaction at all). This is a necessary cost of "the name is usable", and it also gives these keys paw feedback when they have no art; but it does change existing behavior, and the look has not been confirmed on real hardware.
2. **All of these key images still do not exist**: apart from `Delete.png`, none of the names added here can draw anything; the model must supply images for a visual effect.
3. **`IntlHash`/`IntlBackslash` are new vocabulary in this change**: the old image did not name them, and of the two platform adapters only Windows produces `0x64`, while neither produces `0x32`. If a more suitable legacy name is confirmed later, it must go through the legacy-name compatibility process.
4. **Real key presses are still unverified**: the two platform adapters' mappings are existing code with contract tests; this change adds no hardware verification.

## Verification

Done (2026-09-17, local Windows / x86_64-pc-windows-msvc):

- `bongocat-live2d` 50 tests (2 new): `every_key_the_platform_adapters_can_report_has_a_name` asserts every usage in `0x04..=0x65`, `0x67`, `0x68..=0x73` has a non-empty candidate list, and asserts `0x66` (`Power`) remains unnamed; `a_model_providing_a_named_key_image_draws_it` uses synthetic resources to assert all 27 newly named keys hit their image when the model provides the matching PNG, and asserts a model providing only the shipped vocabulary still resolves these keys to nothing.
- `bongocat-app` `--lib` 124 tests: `keyboard_models_bind_every_named_key_of_the_standard_layout` (rewritten from the original keypad case) asserts the three keyboard models bind `0x04..=0x65` (except arrows), `0x68..=0x73` and `0x67` to the left hand, arrow keys remain the right hand for `Installed`/`keyboard`, `gamepad` still does not bind the keyboard keypad; the function-key case was changed to assert `function_key_name(0x46) == None` (the real "not a function key" boundary) and `hand_for(0x46) == Some(Left)` (the new binding fact).
- The six gates of `just check` (fmt, three clippy runs, workspace test, release check).

**Not run**: real key presses on Windows/macOS, real UI clicks.
