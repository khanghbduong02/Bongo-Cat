# ADR-0006: Linux Is a Post-Launch Evaluation

Status: Accepted
Date: 2026-08-28

## Context

BongoCat's launch targets are Windows and macOS. Linux transparent windows, window layering, global input, tray and desktop integration capabilities change with X11, Wayland, portals and compositors, so equivalent support cannot be inferred from Windows/macOS backend results.

At the same time, the runtime, configuration, models, animation and behavior fixtures themselves do not need to depend on a specific desktop system. The launch implementation should not unify platform backends for unvalidated Linux capabilities, nor should shared business types depend on Win32, AppKit or GPU handles.

## Decision

Linux is not in the launch support matrix and does not block Windows/macOS Phase 0, implementation or release.

Shared Rust crates stay platform-neutral: business interfaces use project-owned types, and platform capabilities are provided through adapters and capability reporting. Windows uses D3D11 and macOS uses Metal; launch does not pre-introduce unified window, input or GPU abstractions for Linux.

Linux is only evaluated after launch through a separate spike. The evaluation must cover X11 and Wayland separately, and it may conclude that some desktop environments, compositors or global input capabilities are unsupported. In particular, it must not promise global keyboard and mouse capture on Wayland equivalent to Windows Raw Input or macOS CGEventTap.

## Consequences

- Launch CI may run Linux `cargo check` on platform-independent crates, but that result does not mean Linux product support.
- New shared business APIs must not expose HWND, Objective-C objects, X11 handles, Wayland objects or backend-specific GPU types.
- A Linux backend can be added after launch without changing frozen input, configuration and model semantics.
- If Linux platform capabilities are insufficient, the product must explicitly degrade or limit its support scope, and must not silently drop input in place of capability reporting.

## Verification

Phase 1 CI runs a Linux compile check for shared crates. After launch, build an X11/Wayland capability matrix following the Linux backlog in TODO, and submit a separate support-decision ADR once global input, transparent overlays, rendering and system integration all meet the threshold.
