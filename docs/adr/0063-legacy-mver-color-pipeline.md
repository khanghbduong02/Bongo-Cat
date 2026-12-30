# ADR-0063: Model rendering uses an encoded-space compatibility color pipeline

Status: Accepted
Date: 2026-09-24
Supersedes: ADR-0046
Revision (2026-09-24): based on real-device feedback about ghosting in multi-layer models
with per-drawable opacity, presentation opacity is applied uniformly by the platform's final
surface after internal drawable composition completes.

## Context and evidence boundary

Users reported that model colors on Windows differ noticeably from Bongo-Cat-Mver. The
source tree at fixed upstream commit `4da0b9468ad3b6ffaa096eba3f080501d6ab0b5c` directly
confirms only these limited facts:

- `myUserModel.cpp` uses the official Cubism Framework OpenGL renderer and loads model
  textures through `LAppTextureManager::CreateTextureFromPngFile`.
- The `PREMULTIPLIED_ALPHA_ENABLE` conditional branch in `myUserModel.cpp` calls
  `IsPremultipliedAlpha(false)` when the macro is undefined.
- Drawable clipping, order, and blend are left to the official renderer; background, device,
  and key resources are additionally composed at the mode layer.
- The legacy `src/pages/main/index.vue` from behavior-inventory baseline `44f44bc` applies
  `window.opacity / 100` to the root container holding the background, Live2D canvas, and
  key images; this supports the product semantics that "window opacity belongs to the final
  surface", but it is not proof of how opacity is implemented in the fixed Mver C++ commit.

That commit does **not include** the `LAppTextureManager` implementation, the official
OpenGL shader, full build flags, or pinned versions of SFML or Cubism Framework. Therefore
the Mver commit alone cannot establish the final binary's texture upload formats, shader
math, background/key upload semantics, or exact pixel results.

The project separately pinned the behavior source for Cubism Native Framework R5 `5-r.5`
(`docs/cubism/cubism-framework-behavior-sources.md`). Its OpenGL reference path uses an
ordinary `GL_RGBA` render target and encoded-space shader color handling, but that is an
independent R5 oracle, not direct proof of the Mver binary source.
This ADR chooses the compatibility direction because of the user report, the limited Mver
evidence above, and the independent reference path; the source chain and pixel equivalence
remain TODO acceptance gates and are not hidden by this ADR's Accepted status.

## Decision

1. **Both platforms use the encoded-space compatibility contract.**
   - Windows: model, background, and key textures use `DXGI_FORMAT_R8G8B8A8_UNORM`; the
     composition back buffer and render target view use `DXGI_FORMAT_B8G8R8A8_UNORM`.
   - macOS: model, background, and key textures use `MTLPixelFormat::RGBA8Unorm`;
     CAMetalLayer and the color attachment use `MTLPixelFormat::BGRA8Unorm`.
   - Alpha is still output as premultiplied alpha; the clipping mask still uses an alpha-only
     UNORM target.
2. **Do not insert sRGB decode/encode in either platform's shader, and do not implicitly
   convert blend colors.** Shaders, filtering, premultiplication, and blend factors on both
   platforms are driven by the same platform-independent contract, avoiding a fix on only
   one side. Model, background, and keys are first composed internally using model/resource
   alpha; window presentation opacity does not enter per-drawable fragment alpha, but is
   applied once uniformly after final surface composition by the Windows DirectComposition
   visual effect or macOS `NSPanel`. This prevents multi-layer Live2D from attenuating each
   layer and producing ghosting.
3. **Consume the Core's `double_sided` state.** Both D3D11 and Metal cull back faces on
   non-double-sided drawables (including mask sources); both explicitly treat
   counter-clockwise as front-facing. Horizontal mirroring reverses triangle winding, so
   mirroring switches to the opposite cull face; double-sided drawables, the background, and
   the key overlay are not culled.
4. **This is a compatibility-first product decision, not a claim of encoded-space linear
   photometric correctness.** Switching to linear-light in the future requires a separate
   decision that changes both backends, the pixel contract, screenshot baselines, and the
   technical design at once; it is not allowed to change only the Windows RTV or only the
   Metal drawable.
5. **Model resources, schema, and user configuration do not change.** This is a
   renderer-only behavior fix; it needs no migration, version branch, or old-configuration
   conversion.

## Impact

- While the source chain is not yet fully verified, prefer product-compatible semantics that
  explain the user's color difference without changing model resources; whether it matches
  actual Mver pixels is still decided by hardware readback.
- Both platforms use the same encoded RGBA inputs and blend states; presentation opacity is
  applied uniformly after internal drawable composition by each platform's final surface
  mechanism, avoiding one-sided drift from automatic gamma conversion or per-layer
  attenuation.
- macOS Core Animation and Windows DirectComposition may still apply different system-level
  display conversions to the final surface on wide-gamut displays; the renderer does not
  promise absolute cross-system color-management consistency.
- Do not copy Cubism Framework C++ sources, shader text, or vendor binaries into the
  product; the implementation uses only the project's own contract and obeys the Cubism
  license boundary.

## Current verification and remaining gates

Completed automated verification:

- `cargo fmt --all -- --check`;
- `cargo clippy -p bongocat-overlay --all-targets --all-features --locked -- -D warnings`;
- `cargo test -p bongocat-overlay --locked` (currently 72 passing);
- `cargo test -p bongocat-render --locked` (16 passing) and
  `cargo test -p bongocat-live2d-render --locked` (3 passing);
- `cargo check -p bongocat-overlay --target x86_64-apple-darwin --locked`;
- `cargo check --workspace --release --locked`;
- Windows `bongocat-overlay` model-switch preview (including creation, submission, and
  resource switching of the D3D11/DirectComposition visual opacity effect) passes; this is
  only a renderer lifecycle smoke test, not Mver pixel acceptance;
- unit tests for the shared culling decision, blend-factor contract, and format contract on
  both platforms.

The full `cargo test --workspace --locked` currently reports 136 passed, 1 failed in the
`bongocat-app` test binary:
`settings::tests::service_renames_and_covers_a_model_of_either_origin`'s Windows path
separator/prefix assertion; the command then stops and cannot be reported as a whole
workspace pass. `cargo clippy --workspace --all-targets --all-features` also triggers the
repository's existing mutually exclusive feature `compile_error!` between
`storage-test-injection` and Production, so workspace static checks use a command without
`--all-features` and record that limitation separately.

Not yet completed, and therefore compatibility acceptance cannot be claimed:

- the actual Cubism/SFML versions, texture manager, and shader provenance of the real Mver
  build;
- first frame, model screenshots, and same-snapshot readback on Windows/macOS target
  machines;
- cross-platform comparison of encoded RGB, premultiplied alpha, mask, blend, presentation
  opacity, and color tolerance;
- mipmap generation/downscale filtering, background and key layer order, and complex mask
  channel parity;
- hardware verification on real GPUs/drivers, display color management, and mirror/culling.

Until that evidence is complete, `P3-MVER-COLOR-COMPATIBILITY` and the related TODOs stay
unchecked.
