# Bongo-Cat-Mver Reference Baseline

Status: behavior reference is fixed
Initially recorded: 2026-08-30
Last reviewed: 2026-09-24

## 1. Pinned source

- Repository: <https://github.com/MMmmmoko/Bongo-Cat-Mver>
- Pinned commit: `4da0b9468ad3b6ffaa096eba3f080501d6ab0b5c`
- Relation to this project: the original upstream implementation and a product-behavior reference for BongoCat, not a Cargo dependency, vendored source or current architecture template.

Later archaeology must first confirm the commit of the source being observed. If a newer commit is needed, first record the diff, behavior changes and reason for adopting it; do not overwrite this baseline with conclusions from a floating default branch.

## 2. Primary lookup entry points

| Question | Reference file | Evidence to observe |
| --------------------- | -------------------------------------------------- | ------------------------------------------------------------------------- |
| Cubism model lifecycle | `BongoCatMver/src/myUserModel.cpp` | model3 resource assembly, motion/expression/physics/pose, renderer creation and destruction |
| Model layout and drawing | `BongoCatMver/src/myUserModel.cpp` | `SetupFromLayout`, MVP, texture binding, premultiplied alpha, `DrawModel` |
| Standard mode | `BongoCatMver/src/mode/mode98_live2d_standard.cpp` | Combination order of Core update/draw with background, device, hand, key and sound resources |
| Application and window loop | `BongoCatMver/src/main.cpp` | Window creation, message/draw loop, mode switching and shutdown |
| Frame rate and animation time | `BongoCatMver/include/catmain.h`, `src/main.cpp` | Window frame budget, present cadence and animation time source |
| Input capture | `BongoCatMver/src/input*.cpp`, mode files | Down/up sources, device state queries, mode mapping and lost-release cases |
| Model resource conventions | `BongoCatMver/model`, `BongoCatMver/img` | Preset models, backgrounds, keycaps, mouse/gamepad resources and directory relations |

When file names change with upstream versions, search for the relevant API or product field with `rg`; do not infer behavior from memory.

For the complete semantics of the frame-rate limit — window frame budget and present cadence, decoupling of the animation time source from frame rate, and explicitly rejected practices — see `docs/migration/bongo-cat-mver-frame-rate-semantics.md`; that document only expands this baseline on the single topic of frame rate, and the commit and usage rules still follow this file.

## 3. Confirmed and still-to-check rendering evidence

The source tree of the pinned commit directly confirms:

- `myUserModel.cpp` draws the model through the official Cubism Framework OpenGL renderer.
- The model3 layout is handled by the model matrix; the caller then combines projection/MVP.
- Textures are bound by model setting index and handed to an external dependency for loading through `LAppTextureManager::CreateTextureFromPngFile`.
- `myUserModel.cpp` calls `IsPremultipliedAlpha(false)` when `PREMULTIPLIED_ALPHA_ENABLE` is undefined; however, whether that macro was defined in the actual Mver build cannot be proven from the pinned commit because it lacks sufficient build configuration.
- Clipping, drawable order and blending are left to the official renderer; final frames in standard/gamepad modes also overlay background, device and key resources, with the combination order in the mode layer.

That commit **does not include** the `LAppTextureManager` implementation, official OpenGL shaders, pinned Cubism Framework/SFML versions, or full build flags, so it cannot by itself prove the actual binary's texture upload formats, shader math, or every background/key compositor detail. The separately pinned Cubism Native Framework R5 `5-r.5` behavior source (see `docs/cubism/cubism-framework-behavior-sources.md`) does show an ordinary `GL_RGBA` render target and an encoded-space shader reference path, but it is an independent R5 oracle, not direct proof of that Mver binary's source.

Therefore the encoded-space color contract is currently a compatibility choice based on user reports, pinned Mver call relations and an independent R5 reference source; the exact source chain, background/key upload semantics and final pixel consistency are still confirmed by the TODO's real-device/readback gate. The behavior-inventory baseline `44f44bc`'s old `src/pages/main/index.vue` separately directly confirms that window opacity applied to the root container holding the background, Live2D canvas and key images; that is legacy product-behavior evidence, not direct proof of opacity or shaders from the pinned Mver C++ commit. BongoCat's Metal/D3D11 renderer, safe wrapper, runtime and resource compositor still have to be implemented within the Technical Design's Rust boundaries and follow the existing-solution reuse order in ADR-0030.

## 4. Motion and expression lifecycle evidence

The pinned commit's `BongoCatMver/src/myUserModel.cpp` shows:

- Each frame, `Update()` first restores model parameters, then updates motion, then updates the expression manager independently; motion and expression are two layers with different lifecycles.
- `SetExpression()` starts the target expression with force priority. The pinned R5 expression manager deletes old layers once the newest expression finishes fading in but keeps the newest layer; the newest expression has no duration and does not clear itself. Thus BongoCat's "the newest expression stays applied after fading in until replaced, the model switches, or shutdown" is existing reference semantics, not a new timed-playback behavior.
- The same file starts an idle motion when `_motionManager->IsFinished()` is true. Therefore "keep the final pose after a one-shot motion finishes" is not literally implemented by that C++ file; it is a decision explicitly requested by maintainers on 2026-09-24 and written into the product. The implementation only aligns it with Mver expression's persistent-newest-layer principle and does not misstate the pinned commit's automatic idle switching as source fact.

That difference concerns only the product-visible completion semantics; it still follows this document's rules of pinning the commit, using it only as behavior evidence, and not copying C++ business code.

## 5. Automatic breathing and physics evidence

The same pinned commit's `BongoCatMver/src/myUserModel.cpp` also shows another source of idle motion:

- Every model load creates `CubismBreath`, with fixed offset/peak/cycle configuration for `ParamAngleX`, `ParamAngleY`, `ParamAngleZ`, `ParamBodyAngleX` and `ParamBreath`, added back through `AddParameterValue` with weight `0.5`; this does not depend on whether model3 declares a `Breath` group.
- `Update()` calls breath after motion, expression and product drag, then runs `Evaluate()` on the `physics3` declared by model3, and finally calls Core update. Physics inputs/outputs, particle delay, mobility, and the Framework's linked time-step/interpolation semantics together produce idle sway of hair and similar parts; the pinned repository does not include the SDK version or Framework source, so R5's fixed-step details cannot be attributed directly to Mver.
- Therefore "the model has no motion file" does not mean "there is no idle animation"; this repository's current Rust physics3 v3 evaluation and reference breath can only rest on the pinned commit's structural evidence and local real-model diagnostics, and must not claim full Cubism Framework compatibility as complete.

## 6. Usage rules

When facing input, model, rendering, window or mode behavior questions:

1. First find actual evidence in the remote `pre-refactor-tauri` branch, fixtures, and this pinned Mver commit.
2. Separate "product-visible semantics" from "old technical implementation details"; write only the former into current contracts.
3. Evaluate existing solutions per ADR-0030, then implement within the current platform API, Rust owner and strongly typed runtime boundaries.
4. Add a fixture, snapshot, screenshot or real-device reproduction for conclusions; acceptance cannot rely only on "the original did it this way".
5. If Mver, remote legacy behavior and the Technical Design conflict, the Technical Design is the architecture source of truth; write product-semantics conflicts into TODO/ADR and make an explicit choice instead of guessing silently.

Do not copy C++ business implementations directly, reintroduce SFML/OpenGL/DirectInput as production dependencies, or bypass current runtime, input, renderer and platform boundaries with old global state and thread models.
