# ADR-0098: macOS application menu and window actions

Status: Accepted
Depends on: ADR-0068 (settings window destruction and in-process navigation memory)

## Decision

- The application layer installs the macOS top menu and shortcuts through the menu and action APIs exposed by GPUI Kit; it adds no dependency, global shortcut registration or AppKit window-management implementation.
- `⌘W` closes the current settings or update window; settings reuse `SettingsView::close` and the background product keeps running. `⌘Q` reuses `request_product_quit`, first committing pending settings and then performing product shutdown.
- Minimize, zoom, hide app, hide others and show all use framework-exposed operations; `⌘,` reuses the settings singleton entry. Window actions are deferred until event dispatch finishes, avoiding re-entrant borrows of the current window.
- The edit menu reuses existing component actions and does not duplicate input handling; menus and shortcuts share actions, and the text follows the product language.
- Existing Dock, application activation, reopen and window destruction rules are kept.

## Basis and verification

GPUI Kit 0.7.3 explicitly makes the application responsible for quit/close actions, and the macOS backend generates native menu shortcuts from the keymap.
Sources: [GPUI Kit](https://docs.rs/gpui-kit/0.7.3/src/gpui_kit/lib.rs.html),
[macOS menu backend](https://docs.rs/crate/gpui-pre-macos/0.3.9/source/src/platform.rs).

Acceptance covers localization, destroying and rebuilding the settings window after close, the background frame loop continuing to run, and real macOS menu, window shortcuts, text fields, dialogs and shortcut recording. Other platforms do not register these menus and bindings.

Eight-language validation, `just check`, `just dev-smoke` and 15 changelog/platform cfg contract tests have passed; on a real machine the Chinese menu, closing and hiding from the menu, `⌘W`, `⌘Q`, `⌘M`, `⌘H` and `⌘,` were verified, including the background continuing to run after close, reopening the window and minimizing and restoring normally. The smoke run emitted a Metal drawable warning but exited normally.
The update window, text-field edit menu, dialogs and shortcut recording still need complete manual acceptance.
