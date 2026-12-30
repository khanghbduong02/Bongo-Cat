# ADR-0042: A key press triggers an action only when its key image exists

Status: Accepted (2026-09-17)
Depends on: ADR-0041 (complete key vocabulary and binding coverage), ADR-0040 (`Kp*` naming for keypad key images and fallback to main-keyboard key images), ADR-0004 (reconcilable input state)

## Context

ADR-0041 bound the punctuation keys, `PrintScreen`, navigation keys, and the entire keypad block to the left hand, and recorded the cost in residual risk 1: these keys now lower the left paw, while the preset models have no images for most of them. Users reported this as a defect: **when the model has no matching image resource, pressing that key must produce no action.**

The facts that shape this ADR:

1. **A key press's "action" is two things, but there is only one switch.** A key press drives `ProductParameter::LeftHandDown`/`RightHandDown` (Cubism's `CatParamLeftHandDown`/`CatParamRightHandDown`, see `bongocat-runtime::apply_model_input`), and the key layer (`resolve_key_overlays`). Both are decided by the same `hand_for` assignment in `InputState::model_snapshot`: a key with an assignment sets the hand flag and becomes a candidate press for that side; keys in the `None => {}` path are dropped. **So the "binding" is that single switch; no second gate is needed.**
2. **The images ship with the model package, and only the render side knows them.** `bongocat-live2d-render::load_key_assets` scans `resources/left-keys` / `resources/right-keys`, and `resolve_key_overlays` looks up images in the loaded assets in the order of `key_name_candidates`; if none is found, nothing is drawn.
3. **The preset `standard` model's 55 key images contain no `Dot.png`, `Minus.png`, `PrintScreen.png`, `NumLock.png`, or keypad `*`/`+`/`-`/`.`**, and there is no `right-keys` directory. Pressing `.`, `,`, `-`, or `PrintScreen` shows the user "the paw goes down but nothing appears" — an action pointing at something that can never be drawn.
4. **The decision must happen where the model and the bindings meet.** The runtime is a platform-neutral crate that depends on `bongocat-live2d` and `bongocat-live2d-render` only on Windows/macOS, and its `model_snapshot` receives only `InputBindings`; the renderer consumes only the immutable `RenderSnapshot` and must not decide actions (Technical Design §5.2/§5.3). Meanwhile `bongocat-app` already computes bindings for each model when it is activated (`input_bindings_for_model`), so it holds the `CommittedModel`.
5. **"Drawable" must come from the same source as actual drawing.** If the directory scan or candidate order used by the decision differs from the render side, you get "thought it was drawable but it was not drawn" or "drawable but not responding". Both must be answered by the same code.

## Decision

### 1. `bongocat-live2d-render` provides a key image inventory

Add `KeyImageInventory`:

- `read(root)` scans `resources/left-keys` and `resources/right-keys`, takes only regular `.png` files directly in the directory, uses the file stem as the resource name, and **does not decode any images**.
- `provides(side, name)` answers whether a side provides an image of that name.
- `can_draw(side, hid_usage)` answers "can this key be drawn on this side" using the order of `key_name_candidates` — exact name, family image (`Fn`, `Control`/`Shift`/`Alt`/`Meta`), legacy name aliases (`AltGr`, `Return`), and keypad fallback (`Kp1..Kp9` → `Num1..Num9`, etc.) all count.
- `load_key_assets` and `KeyImageInventory::read` share the same private directory scan (`key_image_files`), so "the inventory says yes" and "the renderer loaded it" cannot drift apart; it is also the single source of file rules (directories, case-insensitive extension, regular files only).

### 2. Bindings narrow to the model's actual resources

`bongocat-app::input_bindings_for_model` keeps ADR-0041's static hand table as a **candidate set** (naming and binding still cover the same set; the vocabulary still does not presuppose that artwork exists), but each key is written into `InputBindings` only when `can_draw` is true. That is:

```text
per-model bindings written to the runtime = static hand table ∩ that model's key images
```

- Once a model adds `Dot.png`, the `.` key automatically regains its binding the next time that model is activated — still without product code changes.
- The decision is made in `bongocat-app`; both activation paths, `prepare_model` and `select_model`, pass the inventory of `CommittedModel::root()`, so startup restore, settings-page switching, and overlay preview follow the same rule.
- The decision belongs in the binding layer, not the rendering layer: the renderer must not decide actions, and the runtime should not depend on Cubism/`image` crates just to learn about image resources.

### 3. No image means no action

Keys the model has no image for are not written into the bindings, so `InputState::model_snapshot` drops them at `hand_for == None`: it neither sets `left_hand_down`/`right_hand_down` (and therefore does not drive `CatParamLeftHandDown`/`CatParamRightHandDown`) nor produces a key layer. **The rule is the same for every key lacking an image resource**, whether it is "a name newly added to the vocabulary" or "a name that shipped from the start".

Existing behavior that still applies:

- `Delete.png` (an accessible resource restored by ADR-0041) remains bound and drawn.
- Keypad digits still fall back to `Num1..Num0`, keypad Enter still falls back to `Enter`, and `KpDivide` still falls back to `Slash`.
- Function keys still prefer dedicated `F1.png`…`F24.png` and fall back to `Fn.png` when missing.
- Left/right modifier keys still use their own exact names and fall back to family images.

### 4. Scope is key images

- **Mouse** is outside this rule: `mouse_left_down`/`mouse_right_down` drive `ParamMouseLeftDown`/`ParamMouseRightDown`, which are pointer states rather than key images, and the product vocabulary has no image names for them.
- **Gamepad buttons** are outside this rule: they drive the paws through `hand_for_gamepad`, but the key image resolver has no gamepad-button vocabulary, and gamepad artwork does not enter the key layer today anyway (the preset `gamepad`'s `South.png` and the like are loaded but not drawn).

## Explicit non-goals

- **Do not add any key images to the preset models**: missing is missing; this ADR only stops pretending there is feedback when there is no image.
- **Do not change `key_name_candidates`' vocabulary or `resolve_key_overlays`' side strictness**: naming still covers every key the platform adapters can produce, and a missing same-side resource still draws nothing.
- **Do not move the decision into the runtime or renderer**: the runtime would need Cubism/image decoding to know about image resources, and the renderer deciding actions would break the "renderer consumes only `RenderSnapshot`" boundary.
- **Do not change mouse or gamepad input.**

## Residual risks and items to verify (not to be treated as confirmed)

1. **A key has no action when only the other hand has an image**: side strictness is an existing contract, and "binding" and "drawing" now agree on this point too — if a model puts keypad artwork in `right-keys`, it is unreachable under the left-hand binding (same as ADR-0040 decision 3).
2. **The preset `gamepad` model no longer responds to any keyboard key**: it has no keyboard key images (it previously drew no keyboard layers either), so keyboard input now does nothing to it; gamepad button mapping is unaffected.
3. **Imported models with no key images at all no longer respond to the keyboard**: such models used to lower the paw but draw nothing; now keyboard input has no action on them at all, while the model is still driven by the pointer, breathing, and blinking. This is the direct intent of this ADR, but it changes the look and feel.
4. **The `bongocat-overlay` preview tool still holds its own static binding table** (`preview_input_bindings`, frozen in its pre-ADR-0041 shape) and is unaware of key images: `just preview gamepad` still binds `A` and lowers the left paw, unlike product behavior. It is a manual diagnostic tool and was not changed here; if it is to converge later, it should share the product's binding construction.
5. **On-device look and feel is unverified**: only automated contracts were run; no per-key confirmation was done on real Windows/macOS hardware.

## Verification

Completed (2026-09-17, local Windows / x86_64-pc-windows-msvc):

- `bongocat-live2d-render` resource contracts and `bongocat-live2d` integration tests:
  `key_image_inventory_lists_exactly_the_assets_the_renderer_loads` asserts, for all three preset models, that the inventory and the (side, name) set loaded by `load_key_assets` are equal per side ("reporting" and "drawing" share one source);
  `a_shipped_model_can_draw_only_the_keys_it_ships_artwork_for` asserts that `standard` can draw `KeyA`, `Delete`, function keys (`Fn`), keypad digits (fallback `Num*`), and keypad Enter (fallback `Enter`), cannot draw `.`, `-`, `PrintScreen`, `NumLock`, keypad `.`, keypad `=`, or arrow keys (including that `right-keys` does not exist), and asserts that `keyboard`'s right-hand arrow keys are drawable and `gamepad` cannot even draw `KeyA`.
- `bongocat-app` `--lib` 125 tests (1 added, 3 rewritten):
  `a_key_the_active_model_cannot_draw_never_moves_the_paw` starts the real render application, activates the preset `standard` model, and asserts that pressing `A` (`KeyA.png` present), left `Shift` (`ShiftLeft.png`), and right `Meta` (no `MetaRight.png`, falling back to shared `Meta.png`) all set `left_hand_down` and enter `key_presses`, while pressing `.` (no `Dot.png`) neither sets the paw nor produces a key press;
  `keyboard_models_bind_every_drawable_key_of_the_standard_layout` asserts the binding equals "static table ∩ model key images", **walking the union of both platform adapters' output** (`0x04..=0x65` ∪ `{0x67}` ∪ `0x68..=0x73` ∪ `0xe0..=0xe7`, see the ADR-0041 fact 4 revision), with spot checks that `KeyA`/`Num1`/`Delete`/keypad 1/keypad Enter/left and right `Shift`/`Alt`/`Control`/`Meta` are true and `.`/`PrintScreen`/`NumLock`/keypad `.` are false; the function-key case was changed to assert that `PrintScreen` is no longer bound (no image), and `installed_models_get_default_keyboard_bindings` asserts that the preset `gamepad` binds no keyboard keys and the gamepad button mapping is unchanged.
- All six gates of `just check` passed: `cargo fmt --all -- --check`; `cargo clippy --locked --workspace --all-targets --all-features --exclude bongocat-app -- -D warnings`; `cargo clippy --locked -p bongocat-app --all-targets --features storage-test-injection -- -D warnings`; `cargo clippy --locked -p bongocat-app --all-targets --features production -- -D warnings`; `cargo test --locked --workspace`; `cargo check --locked --workspace --release`.

**Not run**: real Windows/macOS key presses and visual confirmation, real UI clicks, regression with real community models.
