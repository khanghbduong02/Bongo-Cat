# ADR-0031: Tray Icon and Menu Library Boundary

Status: Accepted (2026-09-13); 2026-09-14 added the Windows `set_tooltip` upstream defect and the tooltip creation-time invariant; 2026-09-25 accepted tray and overlay context-menu reuse (ADR-0068)

> Later revision (2026-09-23): ADR-0033 retired native Windows ARM64; the Windows x64/ARM64 cross-check mentioned in this document is only historical evidence, and the current Windows release target is x64 only.
>
> Later revision (2026-10-12): `tray-icon` is upgraded from `=0.25.0` to the exact crates.io pin `=0.26.1`, and
> `muda` from `=0.20.0` to `=0.21.2`. Both still disable default features, are still declared only under macOS/Windows targets,
> and still resolve to the same `muda` package; this ADR's replacement boundary and safety invariants are unchanged.
>
> - v0.26 deprecates `TrayIconBuilder::with_icon_as_template(bool)` (`#[deprecated(since = "0.26.0")]`) and replaces it with the macOS-only `with_icon_templated(icon)`, which sets the icon and marks it as a template in one call.
>   The adapter therefore calls `with_icon_templated` on macOS and `with_icon` on other platforms; the template semantics match the previous "first `with_icon`, then `with_icon_as_template(true)`".
> - Source review confirms the upstream defect "Windows `set_tooltip` always fails for icons registered with a fixed GUID" is **still unfixed** in `0.26.1`: `set_tooltip` still only sets `NIF_TIP` and then calls `NIM_MODIFY` directly, while `set_icon`, `set_tray_visible`, `register_tray_icon` and `remove_tray_icon` all call `apply_guid`.

## Background

Windows' `Shell_NotifyIcon`/`HMENU` and macOS' `NSStatusItem`/`NSMenu` were originally implemented separately, with about 690 lines of
platform code each maintaining hidden windows, menu handles, callbacks, the main thread and lifetimes. Both sides already share
`SystemMenuAction`, `SystemMenuError` and `SystemMenuPresentation`, but native owner behavior and
cleanup order still drift easily. The project needs to reduce duplicate platform code without changing the runtime/UI strongly typed boundary, while keeping
product behavior such as the Windows GUID, menu order, left-click opening Settings and right-click menus. The overlay context menu originally reused the tray's hidden window,
which makes the Windows menu owner disagree with the actual window and bypasses macOS's cross-platform menu API; this ADR therefore fixes the third-party boundaries for the tray and for menus separately.

## Research findings

Verified (2026-09-13, `cargo search`, `cargo info`, `cargo tree` and source reading):

- `tray-icon 0.25.0` (MIT OR Apache-2.0, Rust 1.90+) was the latest stable crates.io release that day, maintained by the Tauri
  project, supporting both macOS `NSStatusItem` and Windows `Shell_NotifyIcon`, with APIs for the icon, tooltip,
  menu, fixed GUID and visibility. The current toolchain is Rust 1.97.1, which satisfies its MSRV.
- `muda 0.20.0` (Apache-2.0 OR MIT, Rust 1.90+) was the latest stable crates.io release that day, maintained by the Tauri project;
  `Menu`/`MenuItem`/`CheckMenuItem` provide menu construction and dynamic text/state updates, and `ContextMenu` provides the right-click popup API for Windows
  HWND and macOS `NSView`. It has no settable menu title, so the existing
  `SystemMenuPresentation::title` no longer has a corresponding mutable-title API. `tray-icon 0.25.0` also depends on the same
  `muda 0.20.0` package to host the tray menu; the project declares `muda` directly to ensure the shared popup root uses the same third-party
  type and the same project owner, rather than relying on the third-party crate's re-export.
- `tray-icon`'s `TrayIcon`, `TrayIconEvent::receiver` and `muda::MenuEvent::receiver` are all implemented with process-level
  state and `Rc<RefCell<_>>`/static channels. A process can have only one long-lived `SystemMenu` business
  owner; hiding the icon only switches the platform representation and must not destroy and recreate the owner, or menu event consumers are lost.
- The Windows fixed GUID remains
  `123f3c6f-7d2a-4ca3-b8cb-9b1d1eaf2f10`. The library uses the GUID as the tray identity and restores registration after Explorer's
  `TaskbarCreated` broadcast; the app does not retry on its own or create a parallel icon.
- Both dependencies use `default-features = false`: `tray-icon` disables `libappindicator`, and `muda` disables
  the default `gtk3` and `libxdo`. They are declared only under macOS/Windows targets, so Linux does not pull in
  GTK/libappindicator system dependencies. Linux tray support is still evaluated separately under ADR-0006 and is not part of this decision.
- The Windows PNG asset comes from the maintainer-specified
  `https://raw.githubusercontent.com/ayangweb/BongoCat/refs/heads/master/src-tauri/assets/tray.png`,
  byte-for-byte verified as 256×256, 8-bit RGBA, non-interlaced PNG, SHA-256
  `65f3a1e71f60417916c0511945131c7341edbd46d037fa9e703014e6155434dd`. The existing macOS
  `tray-macos.png` is also fixed as 256×256, 8-bit RGBA, non-interlaced, SHA-256
  `9342c5f8138b03e492434133041264147b759e2309f1ed3b7fab2e0e51b5a99d` (redrawn 2026-10-12,
  see the "Later revision" note at the top).

## Decision

- The macOS and Windows status icon is managed uniformly by `bongocat-platform`'s private `system_menu_native` adapter:
  `tray-icon 0.26.1` is the native owner of the tray/menu bar icon, and the directly declared `muda 0.21.2` is the owner of the shared popup root
  and menu events; the old `system_menu_macos.rs`, `system_menu_windows.rs` and `tray-windows.ico` are retired.
- The adapter is the sole owner of `SystemMenu`, holding the `TrayIcon` long-term, one menu root shared by the tray and model window, the model-window
  submenu, all mutable menu items and the `muda` menu event receiver. `set_visible(false)` only changes the platform representation (macOS removes
  `NSStatusItem`, Windows keeps the registration and hides it); the menu owner and event channel are not destroyed, and showing again does not create a second
  business state.
- Windows uses the fixed GUID and `tray-windows.png`; macOS uses `tray-macos.png` marked as a template
  image. Both platforms share the same mapping from action id to the project's own `SystemMenuAction` when building the menu.
- Windows left-button release maps to `OpenSettings`, and the right button pops up the shared menu through `tray-icon`. On macOS, `tray-icon`
  pops up the same menu on both left and right clicks; the model window's right click also calls the same menu root. The menu is organized by app task as "Settings → model window
  submenu (hide model window, click-through, always on top, hide on mouse hover) → Update check when available → Quit"; the check state of hiding the model window
  means it is currently hidden, and there is no separate "Show model window" item; other model-window properties reuse the existing settings copy directly.
  An unavailable update entry is not created at construction time; both entries use the same action ids and the same event queue.
- The overlay context menu is shown by the adapter's `show_context_menu_for_window`, which gets the real Windows
  HWND or macOS content `NSView` from the overlay session and then calls the matching `muda::ContextMenu`; it must not borrow the tray's hidden HWND,
  and the overlay must not create a second owner itself.
- Third-party `tray_icon`/`muda` types, platform handles, errors and callbacks must not enter `bongocat-runtime`,
  `bongocat-ui` or the public protocol; the adapter exposes only the project's own `SystemMenu`, `SystemMenuAction`,
  `SystemMenuError` and `SystemMenuPresentation`.
- The new dependencies are pinned exactly as `tray-icon = "=0.26.1"` and `muda = "=0.21.2"`, both with default features disabled and
  declared only under macOS/Windows targets. The direct `muda` must resolve to the same package as the version `tray-icon` actually depends on, so menu types do not come from two versions; verify with `cargo tree` on upgrades.
- The PNG format contract is pinned by the `bongocat-app` build script and the `product_icon_contract` test: PNG signature,
  IHDR, dimensions, channel bit depth, RGBA, compression/filter methods and interlace field, without exposing `image` types as product API. The ADR
  records the byte hash as provenance and change-audit evidence, not as a runtime business check.
- `SystemMenuPresentation::title` is kept as a compatible input, but after migration it does not map to a native menu title; visible localized text, state and availability in the menu are still synchronized item by item. If the product later needs a mutable menu title, first confirm `muda`'s
  upstream API, and do not bypass the safety boundary to modify the library's internal `NSMenu` directly.

## Safety and lifecycle invariants

- Creating, updating, popping up and destroying menus on macOS all require `MainThreadMarker`; `set_presentation` also checks the main thread
  so AppKit is never touched on the wrong thread.
- Windows `show_context_menu_for_hwnd` needs a valid HWND inside an `unsafe` block. Right-clicking an app window passes the real overlay HWND held by the overlay session that covers the whole synchronous `TrackPopupMenu` lifetime; the
  tray's hidden window must not be used as a substitute owner. Menu tracking is a synchronous call; callers must not destroy the overlay or adapter inside a callback.
- macOS `show_context_menu_for_nsview` requires the main thread and a valid `NSView`. Right-clicking an app window passes the
  overlay panel's content view; the panel retains that view and the overlay session keeps it alive during the call, which returns only after the
  synchronous popup ends.
- The field order of `SystemMenu` ensures `tray_icon` is dropped before the menu items and root menu; an explicit shutdown first hides the icon and then stops input, runtime, config, GPU and overlay in the established product order. Creating a second
  `SystemMenu` in another thread or module is forbidden.
- The Windows adapter filters `TrayIconEvent` by its own stable `TrayIconId` and does not consume events from other owners; the menu event receiver is also polled only on the same app owner thread and converted into the strongly typed queue.
- `tray-icon 0.25.0`'s Windows `set_visible` sends `WM_USER_SHOW_TRAYICON` and ignores the failure result of
  `Shell_NotifyIconW(NIM_MODIFY)` inside the library, so it may return `Ok` for an already invalid shell registration;
  likewise, a failed initial `NIM_ADD` waits for `TaskbarCreated` to recover. The adapter's `Ok` cannot replace real tray
  visibility acceptance; before release, hiding, restoring, Explorer restart and the context menu must be verified on a real Windows 10 1903+ machine.
- `show_taskbar_icon` appears in three places at once: the settings snapshot published by runtime, the applied
  value recorded by the product, and the shell's **live** reading of the taskbar buttons of both product windows. Settings writes arrive in the three steps "native surface first, then config, then republish the snapshot",
  so the three **are supposed** to disagree between a write and the snapshot carrying it; the shell's visibility reading of `WS_EX_TOOLWINDOW` can also lag behind the window style the product already applied. Any
  check that asserts these three agree must be a bounded poll waiting for convergence, not a single sample — a single sample is exactly why the system menu smoke's startup assertion
  failed intermittently on the Windows runner (`startup taskbar visibility diverged`). The polling budget only bounds how long to wait and does not exempt the result: failing to converge within the budget is still a failure, and must report exactly which place did not converge. The decision logic lives in the platform-independent `taskbar_settle` so it can be unit-tested on any platform.
- `tray-icon 0.25.0`'s Windows `set_tooltip` always fails for icons registered with a fixed GUID: the
  `NIM_MODIFY` it sends has no `NIF_GUID`, while the shell ignores `uID` for icons identified by `guidItem` and requires every subsequent
  `Shell_NotifyIcon` call to carry the same GUID
  (<https://learn.microsoft.com/windows/win32/api/shellapi/ns-shellapi-notifyicondataw#troubleshooting>).
  Inside the library, `set_icon` and the internal `set_tray_visible` both call `apply_guid`; only `set_tooltip` misses it, an upstream
  defect. The upstream `dev` branch has the same issue, and `0.25.0` was the latest stable crates.io release, with no fixed version to upgrade to.
  Therefore `SystemMenuPresentation::tooltip` is a **creation-time input**: `start_with_presentation` writes it once through
  `with_tooltip` (that path's `NIM_ADD` carries `NIF_GUID` and works), and
  `set_presentation` must not call `set_tooltip` again. The current product copy `system_menu.title` is always `BongoCat` in the English and Chinese catalogs, so it does not change at runtime; if a future need arises to change the tooltip copy at runtime, the tray owner must be rebuilt with the GUID, or upstream must first be confirmed to have fixed the call.

## Verification

- `product_icon_contract` covers the container/dimensions/RGBA format of both PNGs, the build script verifies the assets before compiling, and the
  Windows RC embeds only the product ICO, no longer using the tray PNG/ICO as an executable icon group.
- `cargo check`, release build, full workspace fmt/clippy/test/check and the native dependency policy must pass for macOS/Windows targets.
- The macOS release system-menu smoke must verify the `tray-icon` tray owner, the `muda` popup root shared by tray and overlay context menus,
  strongly typed actions, visibility restore and shutdown; the existing smoke injects actions rather than popping up a real menu, so it cannot replace real menu popup verification.
- Before release, real Windows 10 1903+ and supported macOS machines must verify that the tray and overlay context menus show the same menu hierarchy, submenu expansion,
  cursor positioning, scaling/DPI, window layering, click-outside dismissal, action dispatch and shutdown; focus on confirming that both entries have the same
  menu item set, check states and action behavior. The Windows x64 cross-check can only prove compilation and boundaries, not tray registration, menu hierarchy,
  left-click opening Settings, recovery after an Explorer restart or Explorer interaction.
- The workspace's `Smoke Windows D3D11 product overlay` runs `--settings-window-open-smoke` and
  `--settings-window-smoke --models-page-smoke` on the real Windows runner and is the only regression source for the `set_tooltip` defect above: the 2026-09-14 job log showed `set_presentation` retrying every 50ms, accumulating 380 identical
  `StatusItemUpdateFailed` lines within 30 seconds. That job and each of its smoke steps must remain enabled; CI must not pass by skipping, ignoring errors or weakening assertions.
- The current environment has not run the real Windows smoke; Windows tray and context-menu behavior remain a release gate and must not be declared complete from cross-compile results.

## Replacement boundary

The only replacement points are `bongocat-platform`'s private `system_menu_native` adapter and the overlay's
`HasWindowHandle` implementation. Upgrading or replacing `tray-icon`/`muda` requires re-verifying: both still resolve to the same `muda`
package, the action projection and hierarchy of the popup root shared by tray and overlay, drop order of menu items/root, the Windows fixed GUID,
whether `set_tooltip` is fixed under GUID registration, left/right button behavior, the macOS template image and main-thread constraints, overlay
HWND/`NSView` lifetime, cursor positioning, restore after hiding, shutdown cleanup, dependency targets/features, Windows shell
failure semantics and PNG asset format. Nothing outside the adapter may depend on third-party tray/menu types.
