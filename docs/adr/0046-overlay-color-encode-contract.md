# ADR-0046: Overlay color contract requires linear -> sRGB encoding on both platforms

Status: Superseded by ADR-0063
Date: 2026-09-18
Superseded date: 2026-09-24
Supersedes: None (corrects the Technical Design §Renderer color paragraph and the
conclusions of two Phase 3/5 acceptance evidences)

> This document records the fix decision and intended implementation path once used to close
> the Windows/macOS linear encoding asymmetry; pixel verification on target hardware was not
> completed at the time. It discussed "whether both platforms perform linear -> sRGB
> encoding", but did not resolve "whether to match Bongo-Cat-Mver's historical encoded-space
> appearance"; the current product goal is superseded by ADR-0063.

## Context

The same model shows a noticeable color difference between Windows and macOS: midtones
differ overall while pure black and pure white are identical. Investigation ruled out model
resources, texture uploads, and blend modes; the difference lies only in the last step of
the pixel pipeline.

Both platforms are identical before encoding: model, background, and key PNGs are sampled
with sRGB texture views, the shader performs multiply/screen, mask, and premultiplication on
decoded linear RGB, and the blend factor tables are also identical (normal is
`ONE / ONE_MINUS_SRC_ALPHA`, additive is `ONE / ONE`, multiplicative is
`DST_COLOR / ONE_MINUS_SRC_ALPHA`).

The divergence is at the write target:

- macOS sets `BGRA8Unorm_sRGB` on both `CAMetalLayer` and the pipeline color attachment, and
  hardware performs linear -> sRGB encoding on store.
- Windows' flip presentation model can only create a non-sRGB `B8G8R8A8_UNORM` back buffer,
  so the code pinned the swapchain to UNORM — but the back buffer's render target view was
  also created with `CreateRenderTargetView(texture, None, …)`, inheriting UNORM. Linear
  premultiplied values were therefore written directly into a surface that DirectComposition
  interprets as sRGB: midtone output is roughly `v^2.2`, black and white stay unchanged, and
  alpha edges are weighted linearly.

The Windows official documentation gives exactly the half this case was missing: flip model
does not allow an sRGB back buffer, and the correct approach is a UNORM buffer plus an
`_SRGB` render target view. The repository previously treated "DirectComposition does not
accept sRGB swapchain formats" as the complete conclusion, leaving the encoding step never
executed while the Technical Design and two acceptance evidences asserted that these formats
already avoided color-semantics drift between platforms.

## Decision

1. **Both platforms must perform the final linear -> sRGB encoding, using macOS's existing
   linear composition path as the reference.** Windows keeps the `B8G8R8A8_UNORM` swapchain
   and instead has the back buffer's render target view use
   `DXGI_FORMAT_B8G8R8A8_UNORM_SRGB` (`COMPOSITION_RENDER_TARGET_FORMAT`) to perform the
   encoding.
2. **The alpha-only clipping mask target stays linear UNORM.** The mask carries only
   coverage; encoding it would apply gamma twice.
3. **Do not fall back to gamma space to match the old appearance.** The BongoCatMver/OpenGL
   reference path reviewed at the time showed no sRGB texture view or framebuffer encode, so
   this decision kept linear composition (decode + linear math + encode); that source chain
   and final pixels were not verified at the time, and this fix only added the missing
   Windows encoding.
4. **Windows-side changes that cannot be verified locally must leave repeatable shape
   evidence.** Because `bongocat-overlay` cannot be built for Windows targets on a non-
   Windows host, changes involving D3D11 call shapes should check/clippy through a standalone
   probe crate under `--target x86_64-pc-windows-msvc`, with the probe deleted before merge.

## Consequences

- Under the then-current design, the same set of sRGB textures should produce identical
  surface bytes on both platforms and was expected to remove Windows' previous "darker
  overall, stronger contrast" look; that result had no target-hardware readback evidence at
  the time.
- The fix is at the format layer and changes no drawable topology, mask algorithm, frame
  scheduling, or product configuration, so it needs no data migration and does not affect
  `schema_version: 1`.
- The unresolved residual is system-level display color management: macOS lets Core
  Animation convert sRGB content to the display color space, while Windows DirectComposition
  does not. The same set of sRGB values may still look different on wide-gamut displays; that
  is compositor behavior, not part of the renderer contract.
- Matching the old appearance (whether to switch to gamma-space composition) remains a
  separate question. If aligning with the old appearance is decided later, both platforms'
  texture view and attachment formats must change together, along with item 3 of this
  document and the Technical Design.

## Verification

The following records the interim approach as of 2026-09-18; its test names and format
assertions have been superseded by ADR-0063's encoded-space contract and cannot serve as
verification results for the current implementation.

- `windows.rs`'s
  `color_formats_decode_assets_and_encode_the_composited_frame_as_srgb` adds a
  `COMPOSITION_RENDER_TARGET_FORMAT` assertion; the corresponding `macos.rs` test keeps
  `BGRA8Unorm_sRGB`, and comments on both sides point at each other to prevent one-sided
  drift again.
- Locally (macOS 26.5.2 / Apple M1 Pro / Rust 1.97.1) passed: `cargo fmt -p bongocat-overlay
  -- --check`, `cargo clippy -p bongocat-overlay --all-targets --all-features -- -D warnings`,
  `cargo test -p bongocat-overlay`, and the remaining full-workspace gates (three strict
  Clippy groups, `cargo test --locked --workspace` 738 items, `cargo check --locked
  --workspace --release`). Repository-level `cargo fmt --all -- --check` was not run: it
  already failed at HEAD because of two unrelated files in `bongocat-platform`, a pre-existing
  issue.
- D3D11 call shapes (descriptor fields, view dimensions, `CreateRenderTargetView` parameter
  types, DXGI constants) passed check and clippy under `--target x86_64-pc-windows-msvc` via
  a temporary standalone probe.
- Not yet completed: real Windows first frame, Windows job unit test results, and
  cross-platform readback color comparison from the same snapshot. That historical task has
  been superseded by `P3-MVER-COLOR-COMPATIBILITY`; before new cross-platform hardware
  evidence is complete, neither task may serve as acceptance evidence for the current
  appearance.
