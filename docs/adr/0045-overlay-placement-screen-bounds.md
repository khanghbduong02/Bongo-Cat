# ADR-0045: Overlay placement constrained to screen bounds with delayed settle

Status: Accepted
Date: 2026-09-18
Supersedes: None (supersedes the work-area constraint behaviour established by `P6-KEEP-OVERLAY-IN-WORK-AREA`, which never had its own ADR)

> Later revision (2026-09-23): after ADR-0054 the project no longer maintains AccessKit label synchronisation; the current close-out for field renames is the English and Chinese copy, shared schema, fixtures, and visible controls.
>
> Later revision (2026-10-13): the statement below that "the overlay can cover the macOS menu bar while `always_on_top` is on" was not true at the time.
> `NSMainMenuWindowLevel` (24) is the same level as the menu bar, and at the same level the menu bar sits above application windows, so the part of a window dragged into the menu-bar area is invisible (issue #1155's report: "cannot move it to the very top of the screen"). The `always_on_top` level is changed to `NSStatusWindowLevel` (25). Measured evidence (`CGWindowListCopyWindowInfo` and calling `NSWindow.constrainFrameRect(_:to:)` directly): the menu bar is at 24, the Dock is at 20, and AppKit's `NSMenu` pop-up menu is at 101; `constrainFrameRect` only pushes the window's top edge to the top of `visibleFrame` when the level is lower than 24, and returns the rectangle unchanged at levels ≥ 24, so it was the level itself, not drag constraints, that was covering the window at the time.

## Context

The current v1 `overlay.keep_inside_work_area` constrains the overlay window to stay out of everything outside the work area: Windows uses `MONITORINFO.rcWork`, macOS uses `NSScreen.visibleFrame`, and the window origin is pulled back on creation, on settings/model rebuilds that need resource recreation, and on every frame tick. This produces two kinds of unexpected behaviour:

- The model window cannot cover the strip where the taskbar, Dock, and menu bar live. Obviously reasonable placements such as putting the cat above the taskbar are immediately pushed back into the work area.
- The pull-back runs on every frame tick, so as soon as a drag ends (both platforms' native drag loops block the frame source, so "ends" means the next frame) the window is pulled back to the nearest display. When the window sits at the seam between two adjacent displays, or actually overlaps the other display by a larger area, that pull-back steals the position the user just dragged to, which makes cross-display placement difficult.

## Decision

- The constrained area changes from "one display's work area" to **the union of all connected display rectangles**: Windows uses `EnumDisplayMonitors` + `MONITORINFO.rcMonitor`, macOS uses `NSScreen.frame`. Windows may cover the taskbar/Dock/menu bar, and negative coordinates remain valid.
- The test for "the window is fully shown" is **union coverage**, not "falls inside one display": a window that spans two displays but has every part on some display is a legal placement and is not corrected. A window is corrected only when it truly crosses the desktop boundary.
- The correction target is "the display with the largest overlap area with the window, or the nearest by centre distance when there is no overlap", keeping the window size unchanged; when the window is larger than the display, its origin is snapped to the display origin (same as the old behaviour).
- The correction runs **after a delay**: the window must stay still for `1s` (`PLACEMENT_SETTLE_DELAY`) before it is moved back inside a display, and any observed movement restarts the timer. Paths with no drag in flight — creation, scale/resource settings rebuilds, and model rebuilds — still settle immediately.
- The placement check may be cached for at most `500ms` (`PLACEMENT_INSPECTION_INTERVAL`) before it re-evaluates. This keeps a still window from enumerating displays every frame (macOS allocates, Windows enters the window manager), and still corrects display topology changes — including a window left outside the desktop after an external screen is unplugged — with no platform notification channel.
- The logic lives in the platform-independent `bongocat-overlay/src/placement` module; platform adapters only enumerate displays and read/write window rectangles. The decision and countdown can be tested without a GPU or native window.
- The field is renamed with its meaning: `overlay.keep_inside_work_area` → `overlay.keep_inside_screen`. The current v1 has not been released, so under §4.1 it is renamed directly with no alias, migration, or legacy-key compatibility. The English and Chinese copy, shared schema and fixtures, and AccessKit label synchronisation are updated together.

## Consequences

- Behaviour change: the taskbar, Dock, and menu-bar area are no longer forbidden; the window may rest on them.
- Behaviour change: after being dragged off the desktop, the window visibly stays put for a moment and only then returns inside a display automatically. This is the intended result of the delay and the prerequisite for usable cross-display dragging.
- The multi-display selection logic now exists in one place (previously macOS computed overlap itself in `bongocat-overlay`, while Windows deferred to `MonitorFromRect(MONITOR_DEFAULTTONEAREST)`); both have the same semantics, and the only remaining behavioural difference is the platform coordinate origin direction (AppKit bottom-left origin, Win32 top-left origin); the classification calculation is equivalent for both.
- Capability lost: the window is no longer guaranteed to avoid system bars; with `always_on_top` on, the overlay can cover the macOS menu bar. When "make way for the taskbar" is wanted, the user places the window themselves.
- A window larger than all displays can never be "fully shown"; the constraint only snaps it to the display origin and produces no further moves (a correction whose result equals the current rectangle is treated as nothing to do), so it does not call `SetWindowPos` every frame.
- The correction happens inside the frame tick: it does not run while the overlay is invisible or the frame source has stopped, and a hidden window keeps its position.
- Display hot-plug self-heals through the `500ms` periodic re-evaluation; there is no listener for `WM_DISPLAYCHANGE` / `NSApplicationDidChangeScreenParametersNotification`. The delay between a topology change and window correction is therefore at most "re-evaluation interval + settle delay". If faster response is needed later, add a platform notification instead of shortening those two constants.
- Unverified items: real mouse-drag feel on both platforms, real multi-display placement, and display hot-plug have not been verified on real hardware (the local machine is macOS single-display only, and on Windows the cross toolchain on this machine cannot build the overlay's C dependency).
