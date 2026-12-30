# ADR-0050: Converted key image names must use the product spelling

Status: Accepted (2026-09-19)
Depends on: ADR-0037 (in-app import of BongoCatMver models), ADR-0038 (left/right Alt key image naming and legacy-name compatibility), ADR-0039 (main Enter and keypad Enter key image naming and legacy-name compatibility), ADR-0049 (semantic separation of the Globe key and `Fn`)

## Context

ADR-0049 requires that "the mapping between key events, key names, resource names, image fallback, BongoCat model import, and Mver conversion is fully consistent". When turning that sentence into a testable check, two tables turned out to have each drifted in one spelling.

Facts that determine the shape of this ADR:

1. **The drift was found with a programmatic diff, not by eye.** A regex extracted every `"name"` literal from `mver::legacy_virtual_key_name` and `live2d::key_name_candidates` (including `KEY_LETTERS`, `KEY_NUMBERS`, `KEYPAD_DIGIT_NAMES`, `bongocat-render::FUNCTION_KEY_NAMES`) and took the set difference: **exactly one of 114 conversion output names slipped through — `Backslash`.**
2. **The one that slipped through is a dead key.** `0xDC => Some("Backslash")` in `mver.rs` copies the reference tool `BongoCat-Converter/src/utils/keyMap.ts`'s `220: "Backslash"`, while the product vocabulary has `0x31 => Some("BackSlash")`. The `Backslash.png` installed by conversion has never been selectable since the feature launched; under ADR-0042 that key **produces no action at all** — no image is drawn and the paw does not press down. This is the same class of bug ADR-0038 recorded for `AltGr`.
3. **A case-only rename is a no-op on case-insensitive filesystems.** Neither macOS nor Windows distinguishes path case, so in the "rename" `Backslash.png` → `BackSlash.png`, `destination.exists()` is always true (the destination is actually the same file), normalisation skips it, and the package keeps the old spelling. What actually lets such packages draw is the **runtime candidate alias**; normalisation only truly renames on a case-sensitive filesystem (not a first-release platform).
4. **A contract test that only asserts "it resolves" cannot stop this kind of drift.** Once the alias exists, the old spelling also resolves, so the assertion "conversion output resolves" still passes if the drift comes back. Mutation verification confirmed this: changing `BackSlash` back to `Backslash` first left the "resolves" version **green**.

## Decision

### 1. Conversion output uses the product spelling

`legacy_virtual_key_name` outputs `BackSlash` for `0xDC`. This follows the same approach as ADR-0038's `Alt`/`AltGr` → product name and ADR-0039's `Return` → `Enter`: conversion writes the product vocabulary, and the runtime candidates cover the legacy spelling.

### 2. The runtime candidate adds the legacy spelling as the last alias

```text
0x31 (BackSlash) → BackSlash, Backslash
```

The canonical name comes first. Packages that are already installed and will not be re-normalised (there is no migration path) can therefore still draw.

### 3. Import normalisation registers that spelling

`LEGACY_KEY_IMAGE_NAMES` adds `("Backslash", "BackSlash")`. Per fact 3, this is usually a no-op on the two first-release platforms; registering it gives "legacy spelling → canonical" a single source instead of scattering it across runtime aliases.

### 4. Make "names conversion can install" a traversable contract and assert two things at once

- `bongocat_model::legacy_keyboard_key_image_names()`: traverses every virtual key code of both keyboard modes and returns the deduplicated, sorted set of output names. Gamepad button names are **not** included (they are artwork names for gamepad models and do not enter key image resolution; ADR-0037).
- `bongocat-live2d::every_key_image_name_the_conversion_can_install_resolves_to_a_key`: asserts for every output name that it **both resolves and is a canonical name** (that is, the first entry in the candidate list of some reachable usage). Checking only the former is not enough (fact 4). `Shift` and `Control` are **intentionally** non-canonical names (the legacy table gave both sides the same code; ADR-0038 Decision 4); they are recorded in an explicit exception list, and the test asserts both exceptions are still necessary so the list does not become dead code.

This way the next drift is found by a test instead of by a user.

## Explicitly not done

- **Do not include game button names in this contract**: they do not enter the key image resolver (ADR-0037).
- **Do not add a third spelling** (such as `BackSlashKey`): ADR-0038 already explicitly rejected doing that kind of thing.
- **Do not expand `Shift`/`Control` to both sides**: that would also invalidate the real-sample conversion evidence recorded in ADR-0037.

## Residual risks and items to verify (must not be treated as confirmed)

1. **Installed legacy packages work through the alias; nothing on disk is rewritten**: `Backslash` is part of the runtime candidate table and is permanent vocabulary.
2. **The exception list is two hard-coded names**: if `Shift`/`Control` ever receive canonical spellings, the exception assertion turns red first and reminds maintainers to remove them, but removal itself is a manual action.
3. **The drift is not covered by a real sample**: the repository's only real Mver sample (`bongo_cat_mver_0.1.6_64`) has a key table without `0xDC`, so this path is covered only by synthetic tests.
4. **Behaviour on case-insensitive filesystems has only been verified on macOS**: Windows is case-insensitive as well, but this normalisation path has not been run on real hardware there.

## Verification

Completed (2026-09-19, local macOS / aarch64):

- **Red first, then green**: before the fix `every_key_image_name_the_conversion_can_install_resolves_to_a_key` turned red and reported exactly `no key resolves these conversion outputs: ["Backslash"]`; it turned green after the fix.
- **Mutation verification (key)**: changing `0xDC` back to `Backslash` turned that test red (exit 101), proving the assertion has teeth; it also confirmed that the first version which only asserted "resolves" would **not** turn red, so the assertion was strengthened to "also a canonical name".
- `bongocat-model-store` adds `the_conversion_emits_the_product_spelling_for_every_key_image`: for `BackSlash`/`Backspace`/`Enter`/`AltLeft`/`AltRight` it asserts as pairs that "the new spelling appears and the old spelling does not", and asserts all output names are valid resource stems.
- `bongocat-model-store` adds `a_case_only_legacy_stem_keeps_its_artwork_under_the_canonical_name`: asserts the artwork can be read under the canonical name (**without asserting the old name disappears** — on a case-insensitive filesystem it would not disappear anyway).
- `cargo test --locked -p bongocat-model-store -p bongocat-live2d` is all green.

**Not run**: regression on a real Mver sample (the sample's key table has no `0xDC`), and the normalisation path on real Windows hardware.
