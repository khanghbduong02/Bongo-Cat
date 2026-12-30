# ADR-0068: Settings window destruction and in-process navigation memory

Status: Accepted (2026-09-25)
Depends on: ADR-0002 (GPUI settings UI), ADR-0035 (update worker and update window)

## Background

The settings window used to hide on close: its root `Entity` and GPUI window stayed alive until the process exited. The update window used to be destroyed immediately on close. The two behaviors were inconsistent, and the rarely opened settings window kept window-level resources for a long time.

The settings window sidebar selection is stored in window-keyed state by the `gpui-kit` `Settings` component. When the window is destroyed, this state is released with it; without a bridge, the user would return to the first page every time they reopened settings.

## Decision

### 1. Settings and update windows are destroyed on close

- The settings window title bar close, the settings window toggle and explicit close paths all destroy the GPUI window;
- the update window keeps its existing destroy-on-close behavior;
- window destruction does not stop the runtime, input, audio, frame source, overlay or update worker;
- no window instance survives between two opens; the next open recreates the GPUI window, root `Entity` and component state;
- the coordinator retains the desired visibility of the Windows taskbar button: when the window does not exist it saves the intent first and applies it on the next creation, so a valid configuration change is not reported as a failure just because the settings window was destroyed.

### 2. Remember the settings sidebar page in-process

`ProductCoordinator` holds a `SettingsNavigationMemory`. It is the single in-process, non-persistent owner:

1. The settings page reports the current top-level page through the public render callback `SettingPage::title_suffix`;
2. the report only updates `SettingsNavigationMemory`, and navigation choices are not written to the configuration file or runtime snapshot;
3. a new settings window passes the page index from memory to `Settings::default_selected_index`;
4. restarting the application recreates the coordinator, and navigation returns to Appearance.

This uses the existing sidebar behavior of `gpui-kit` without copying or taking over the third-party `SettingsState`. Navigation memory covers top-level pages only; drafts, search terms and unfinished forms inside a page are still destroyed with the window and are not kept across windows.

### 3. Shutdown and window callbacks

Normal close UI cleanup happens before window destruction: it cancels shortcut capture, clears model drag-and-drop and requests a flush of pending settings. The shutdown order of the runtime, input and background workers is unchanged. The Windows GPUI 0.2.2 final `WM_DESTROY` compatibility exit path is still used only for the product owner shutdown phase after an explicit Quit; normal settings/update window destruction must be verified by native smoke on both platforms.

## Consequences

- Resources of the rarely opened settings window are no longer kept for a long time;
- update window behavior returns to its original immediate-destroy semantics;
- the settings window can still restore the last top-level sidebar page within the same process;
- an application restart does not restore UI navigation choices from an old process;
- window-level GPUI state is not kept across windows, avoiding accidentally carrying drafts, search terms and async operations into the next open.

## Verification

- The `SettingsNavigationMemory` contract covers defaults, page updates and in-process retention after clone;
- settings window smoke covers clearing the handle/window after close, reopening with a new instance and restoring the snapshot;
- native Windows/macOS smoke must still separately cover real title bar close, window destruction, recreation and sidebar page restoration;
- the two-platform shutdown order for explicit Quit and the GPUI `WM_DESTROY` compatibility gate remain unchanged.
