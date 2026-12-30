# ADR-0057: Resize the model window by dragging with the right mouse button

Status: Accepted
Date: 2026-09-23
Revision (2026-09-24): Writing the scale back to configuration no longer recreates the HWND/NSPanel; it uniformly updates geometry on the existing native window and immediately fills the new swap-chain/drawable after the size changes, avoiding exposing an uninitialized transparent frame from a settings update.
Supersedes: none (restores the window resize interaction that exists on the old `pre-refactor` branch and is not yet implemented in the current product)

## Context

The model window size has only one source: the configuration's `overlay.scale_percent`. In this ADR's initial implementation, changing it meant **recreating the whole window** — `OverlaySessionOptions::requires_window_recreation` lists `scale_percent` as a recreation condition, recreation recreates the native window and GPU resources, and `GpuModel::prepare` reloads all model textures. Before this change, the only way to adjust window size was the settings-page slider, and every adjustment came with a visible recreation.

The old version (`pre-refactor` branch `src/pages/main/index.vue`) implemented this interaction on the main window:

```js
if (buttons !== 2 || !shiftKey) return          // right button + Shift
const delta = (movementX + movementY) * 0.5
catStore.window.scale = round(clamp(scale + delta, 10, 500))
```

That is, holding the right button and moving the pointer changes the scale, but it required Shift to be held as well, the range was `10–500`, and it wrote `window.scale` directly (the same source as the settings-page slider). This product did not port that interaction.

Meanwhile, the right button was already taken by the context menu: Windows intercepts `WM_CONTEXTMENU | WM_NCRBUTTONUP` and forwards it as `OverlayContextMenuRequest`, while macOS observes `RightMouseUp` with an `NSEvent` local monitor; both hand it to the application's `muda` menu. Any new right-button interaction must resolve that conflict first.

Neither platform has a window-resize path: the render size is fixed at window creation into swapchain/RTV/mask textures (Windows) or the `CAMetalLayer` drawable size (macOS), and `overlay/src/windows/` and `overlay/src/macos.rs` previously contained no resize code.

## Decision

- **Trigger**: after the right button is pressed, pointer displacement (Euclidean distance) must exceed `3px` to count as a resize; a right-button press below the threshold is still the context menu. Shift is not required — the old version's modifier requirement was a workaround for being unable to distinguish a click from a drag with `mousemove`, and the displacement threshold solves the same problem directly. After the threshold is exceeded, that right-button gesture no longer opens the menu even if the scale does not actually change.
- **Mapping**: `scale = clamp(scale at press + (dx + dy) * 0.5, 25, 400)`. The factor follows the old version (dragging down-right enlarges, dragging up-left shrinks, up-right/down-left cancel out), while the range narrows to the current configuration contract (`OverlayConfig::scale_percent`, `OverlaySettings::is_valid`) instead of the old `10–500`: a drag result must always be accepted by configuration, or a drag would produce a value that cannot be saved. Displacement is always measured relative to the press point, so slow dragging or hand jitter does not change the decision.
- **Starting point**: the scale at press is derived from the window's **current width** (`width / base * 100`, clamped to `25–400` in the same way), not read from `overlay.scale_percent` in configuration. Window geometry and configuration are not always in sync — the user dragged once, the monitor DPI changed, or the configuration was edited by hand — and using the configuration value as the starting point would make the first pointer movement jump the window to another size. Deriving it makes the drag always continue from the size the user sees.
- **Anchor**: the window's top-left corner stays fixed, matching the old `setSize` feel. Windows uses `SetWindowPos(..., SWP_NOMOVE)`; macOS's `NSWindow` frame origin is at the bottom-left, so origin.y is adjusted to keep "the top edge fixed", which is equivalent on screen.
- **Live tracking**: during a drag, the window changes size frame by frame, and the renderer resizes **in place** without recreating the window or reloading textures. Windows uses `IDXGISwapChain1::ResizeBuffers` plus rebuilding RTV/staging and each mesh's mask target; macOS uses `setFrame:display:` plus resetting the drawable size and rebuilding mask textures. All other size-independent resources (device, pipelines, composition graph, model textures, vertex/index buffers) are kept throughout.
- **Size source**: the `100%` base size is `default_overlay_window_dimensions(canvas)`, the same value used when the window is created. The Windows drag state machine works in physical pixels (`SetWindowPos` units), and the base is converted by window DPI; macOS works in points. The size is recalculated from the base and the scale rather than accumulating pixels on the old size, so continuous dragging does not accumulate rounding error.
- **Persistence**: when the drag ends, the final scale is reported to the application through the new `OverlayInteractionSinks::resize_sender`, and the application commits `SettingsCommand::SetOverlaySettings` to write back `overlay.scale_percent`; window geometry still lands in `window-state.json` through the existing placement path (`OverlayWindowPlacementDebouncer` → `OverlayWindowPlacementChanged`). The overlay only makes requests; the application remains the writer of configuration.
- **Idempotency**: after the scale is written back to configuration, the runtime snapshot change makes the frame tick take the in-place size-update branch. That branch first checks whether the window size already equals the size for the new scale (`bounds_match_scale`, tolerance `1px`), and does not rescale when equal — otherwise the size just set by a drag would be multiplied a second time; when a size change is needed, it only updates the existing HWND/NSPanel and swap-chain/drawable, and immediately draws one frame before returning to the frame loop, without replacing the native window.
- **Click-through**: in click-through mode the window returns `HTTRANSPARENT` (Windows) or sets `ignoresMouseEvents` (macOS), receives no pointer messages, and therefore cannot be dragged and has no context menu. This is consistent with the existing "draggable only in non-click-through mode" rule and is not a limitation introduced here.
- **Mutual exclusion with hover hide**: `hide_on_pointer_hover` is inactive while a drag is in progress. That feature fades the window out and lets pointer events pass through, which would interrupt the drag the window itself is performing; on both platforms, hover state calculation treats "dragging" as "the pointer is not over the window", so the window stays visible during the drag and resumes the existing hover behavior when the drag ends.
- **Platform-independent part**: the decision, mapping, clamping, and size calculation live in `bongocat-overlay/src/resize_drag.rs`, which can be tested without a GPU or native window; the platform adapters only read the pointer, change the native window size, and report the final scale.

## Consequences

- Behavior change: the right button no longer unconditionally opens the context menu. Holding the right button and moving more than `3px` starts a resize, and releasing does not open the menu; a press and release in place still opens the same menu.
- Behavior change: the scale range is `25–400%` (previously `10–500%`). This is the configuration contract's range; widening it would require changing the schema, fixtures, settings-page slider, and validation together, which is a separate contract change.
- During a drag, every frame tick does one GPU resize: Windows rebuilds render targets, staging textures, and all mask targets, and macOS rebuilds all mask textures. These resources are small, but a lower frame rate while dragging than at rest is expected, especially on models with masks.
- The write-back after a drag no longer recreates the overlay window; it only aligns the runtime snapshot with the already-finished window geometry. If the settings page changes the scale directly, the existing window resizes in place and immediately draws the first frame at the new size, avoiding showing an uninitialized transparent back buffer/drawable.
- The scale now has two sources (settings page and right-button drag), both writing the same `overlay.scale_percent`, so the settings-page slider shows the drag result after the drag ends.
- Window position and size remain separate: `scale_percent` is in `config.json`, actual geometry is in `window-state.json`. If the two disagree (for example after hand-editing configuration), the next drag starts from the scale derived from the current window width and aligns them when it ends.
- Unverified items: real drag feel on both platforms, the Windows `ResizeBuffers` path, and macOS drawable resize and mask rebuilding have not been checked by eye; the current code passes Windows build checks, but real dragging, monitor/DPI switching, and compositor transparent frames still need smoke testing on target hardware.
