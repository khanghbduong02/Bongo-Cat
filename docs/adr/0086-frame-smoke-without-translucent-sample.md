# ADR-0086: Frame smoke validation no longer requires "one translucent pixel sampled"

Status: Accepted (2026-10-07)
Supplements: ADR-0055 (cover for imported models is captured from rendering), ADR-0030 (implementation decision ladder)
Requirement: User report — after importing two Mver models at the same time, enabling the second one frequently shows "The selected model could not be activated", and only repeated clicks occasionally succeed; importing either model alone works normally.

## Background

The two models the user provided are products of the same BongoCatMver conversion and are byte-identical (only `resources/cover.png` differs), so "which model was imported first" is not a variable: what really decides success is **the composite result of the frame at switch time**.

Two facts pin the problem on the render-side smoke validation:

- The product log (`production/logs/application-2026-10-07.log`) has only one deduplicated failure record:
  `model/activation_failed | phase=selection | reason=runtime_command_failed`. `record_once` deduplicates,
  so "frequent prompts" are just this one line in the log; `RuntimeCommandFailed` corresponds to failures the runtime reported for this sequence, not to a model-package, store or configuration problem.
- The model itself can be enabled: measured on this machine, the model has `drawables=300`, `masked_drawables=106`, `textures=1`, and the cover (which goes through the **same** `GpuModel::prepare` + first-frame validation path at import time, see ADR-0055) was captured successfully, so the explanation "the model is corrupt" does not hold.

The root cause is in `bongocat-overlay::frame::validate_frame_smoke`. It samples drawables on a fixed 17×17 grid, and originally required 5 things to hold at once, one of which was `translucent_pixels > 0` — **at least one sampled pixel must have `0 < alpha < 255`**. This criterion treated "whether there is anti-aliasing" as "whether this frame is a real image", while anti-aliasing is a property of the artwork and grid placement, not of rendering correctness: for a model with a single 8192² texture, hard alpha edges and a small share of the canvas, every sampled point may end up either transparent or fully opaque after compositing. The validation then fails, and the position of this validation decides the consequence:

- At model switch it runs inside `create_overlay` before `report_model_commit` (`replacement.draw(true)`);
  a failure means `reject_model_commit` → the runtime publishes `GpuPreparationFailed` → the app maps it to
  `RuntimeCommandFailed` → the settings page shows "The selected model could not be activated".
- Because it varies with pose, cursor position and key images (the same model passed at cover capture but failed at this switch), it appears as "click many times and it occasionally succeeds". The "the second imported one fails more easily" the user observed was only because that model happened to be the one being switched to.

Local reproduction (macOS arm64, real Metal, placing both installed models in one model directory and switching with `--switch-cycles`):

| Object | drawables / masked / textures | Switch result (before fix) |
| --- | --- | --- |
| User's model | 300 / 106 / 1 | 3/3 failed on the **first** switch: `Metal renderer readback found no translucent alpha coverage` |
| Repository preset model | 21 / 5 / 3 | Passed |

## Decision

### 1. Remove the `translucent_pixels > 0` criterion and keep the other three

`validate_frame_smoke` now requires only:

- at least one transparent pixel — outside the model really has not been drawn, which distinguishes "a surface of opaque junk";
- at least one model pixel (opaque + translucent > 0) — something really was drawn;
- at least two visible colors — it is an image, not a solid-color fill.

These three already fully cover the question this validation really answers ("is this surface an image"). The deleted criterion cannot add to that answer (an uninitialized junk surface still satisfies it, and a solid-color fill is blocked by the third), and it makes legitimate models fail. `FramePixelStatistics` still counts `translucent_pixels`; it is diagnostic data only and no longer a criterion.

### 2. Keep the semantics "a failed validation rejects this model commit"

Failure was not turned into "treat as temporarily unavailable and retry". A truly empty surface (no model pixels) is a stable state in an environment without a compositor, and ADR-0055 residual risk 5 already treats "failure" as the correct signal; unlimited retries only turn it into a stuck window. This change only removes the false positive.

## Consequences

- Models like this one (one large texture, hard alpha edges, much empty canvas) now succeed on the first enable, without repeated clicks.
- Preset models and existing behavior are unchanged: they still pass the same three criteria, and the `just` preview and cover-capture paths are unaffected.
- Automated contract:
  - `bongocat-overlay` adds `frame_smoke_accepts_a_frame_without_a_semi_transparent_sample`
    (passes with only transparent + opaque samples, pinning this ADR); the original rejection cases now pin the message of each of the three criteria;
  - `frame_smoke_requires_transparent_and_antialiased_model_coverage` is kept; translucent samples still count as valid samples.
- The `Renderer readback` readback and statistics stay unchanged; both backends (Metal / D3D11) share the same function, so the change applies to Windows as well.

## Explicitly not doing

- **Do not tune grid density or switch to adaptive sampling**: the grid is smoke's fixed measurement; a denser grid only turns "sometimes not sampled" into "not sampled later", without changing the error in the criterion itself.
- **Do not add retries to this validation**: the issue asks for the cause of the conflict; adding retries hides the false positive.
- **Do not change the semantics of `reject_model_commit`**, and do not touch `RUNTIME_TIMEOUT` (2 s on the app side / 250 ms on the overlay side).
- **Do not address in this change the memory usage from the 8192² texture and the 106 mask textures allocated at drawable size**: measured on this machine, a single overlay already uses about 620 MiB, and the old and new copies coexist during model switch. This is an independent resource problem, see residual risk 1.

## Residual risks and items to verify

1. **The model's memory usage is high and was not affected by this change**: `drawables=300`, `masked_drawables=106`, each mask texture is allocated at drawable size; measured `device.currentAllocatedSize()` is about 620 MiB for one overlay, and the old and new copies coexist during a switch. This machine (Apple Silicon unified memory) did not fail; low-memory machines and Windows were not verified.
2. **The product UI path was not clicked on a real machine**: reproduction used the `bongocat-overlay --switch-cycles` switch preview (`sync_frame` + `draw(true)`), and the failure message comes from the same `validate_frame_smoke` as the product. The product's `ProductOverlaySession` uses `create_overlay` + `reject_model_commit`; the difference between the two is error handling rather than the criterion, but "clicking enable on the settings page no longer reports an error" still needs one real-machine confirmation.
3. **The Windows backend was not verified on a real machine**: `validate_frame_smoke` is a platform-independent shared implementation; the Windows side holds only from this repository's cross-compilation view (the same kind of limitation as ADR-0055 residual risk 3).
4. **The memory-growth assertion in the `switch-cycles` preview is itself unstable**: after the fix, switching this model still reports `Metal allocation grew from 655622144 to 655884288 bytes`, an increase of 256 KiB (0.04%), and preset models occasionally trigger it too. This is a problem with the diagnostic preview's assertion criterion (the Metal allocator is not monotonic); the product path has no such assertion, and it was not addressed in this change.

## Verification

Done (2026-10-07, this machine macOS arm64, real Metal device):

- Both reproduction and regression evidence come from the same one-off probe (`examples/switch_probe` in `bongocat-overlay`, deleted after use), which put both installed models in one model directory and called the public `run_model_switch_preview`:
  - before the fix: 3/3 failed on the first switch with
    `Metal renderer readback found no translucent alpha coverage`;
  - after the fix: 3/3 **all six switch commits succeeded** (only the residual-risk-4 assertion reported an error, and that assertion runs after the loop, so its error itself proves every switch had already committed); the same probe still passes for the repository preset model.
- `cargo fmt --all -- --check` passed; `cargo clippy --locked -p bongocat-overlay --all-targets --all-features
  -- -D warnings` passed; `cargo test -p bongocat-overlay --locked` was fully green (78 tests).
- **Not run**: Windows real machine, clicking enable on the settings page on a real machine, low-memory machines, `--settings-window-smoke`.
