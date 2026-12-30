# ADR-0003: Native Overlay Renderers

Status: Accepted, macOS validated; Windows pending Phase 0 validation
Date: 2026-08-28

## Context

The model window needs transparency, always-on-top, click-through, low latency, high DPI/Retina and a controllable GPU lifecycle. GPUI does not provide a stable public compositing interface for Live2D external textures on both platforms.

## Decision

The model window uses a standalone native overlay:

- Windows: Win32 + D3D11 + DXGI + DirectComposition/DWM.
- macOS: AppKit `NSPanel` + Metal + `CAMetalLayer`.

The renderer only consumes an immutable `RenderSnapshot` and does not access GPUI, configuration or the input service.

## Consequences

- The settings UI and real-time rendering have independent windows and frame loops.
- Both platforms implement GPU backends separately, but share model evaluation and the render contract.
- Launch does not force a unified GPU API for future Linux support.
- Windows, renderers and GPU objects must have clear owners and destruction order.

## Verification

The macOS spike validated transparent clear/present with `NSPanel` + `CAMetalLayer`, a window lifecycle independent of the GPUI renderer, and the show/hide/exit flow when the settings window and overlay exist together.

Windows Win32 + D3D11 has not been validated on a real Windows machine; macOS results cannot substitute for Windows conclusions. Cross-platform model drawing, a real frame source, device lost/swapchain recovery and 100 real window create/destroy cycles remain unfinished Phase 0 items.
