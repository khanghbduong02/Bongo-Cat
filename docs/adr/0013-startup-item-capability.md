# ADR-0013: Startup Item Capability and Environment Isolation

Status: Superseded by ADR-0043
Date: 2026-08-31

## Context

BongoCat supports macOS 12+, but `SMAppService.mainAppService` is only available on macOS 13+. Development and Production also use the same fixed Bundle ID; if a development build registers the main app login item directly, it overwrites the production startup item system state for the same user. Windows current-user startup items have no such Bundle ID restriction, but their names and target commands must still be isolated by build environment.

Startup is an optional platform capability; failure must not prevent the runtime, overlay or settings window from starting. The UI must distinguish disabled, enabled, stale path, awaiting system approval and unsupported in the current environment, instead of collapsing every case into one boolean.

## Decision

- The shared platform API uses the stable `StartupItemEnvironment`, `StartupItemState` and `StartupItemError`, and does not expose registry handles, Objective-C objects or third-party error types.
- Windows uses the current user's `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run`, with different value names for Development and Production. Enabling writes the quoted absolute path of the current executable and `--run-seconds 0`; status detection must distinguish an exact match from a stale value; disabling deletes only the current environment's value and does not read or modify the other environment.
- macOS 13+ Production `.app` uses `SMAppService.mainAppService`. The status mapping keeps not-registered, enabled, requires-approval and not-found; `not-found` is a pre-registration state that may explicitly try to register, and is not judged invalid early in the adapter or UI. Register/unregister errors return only stable anonymous codes upward.
- macOS 12 returns an explicit unsupported capability, and the rest of the app continues to run. It must not fall back to the deprecated `SMLoginItemSetEnabled`, write a LaunchAgent by hand, or modify the user login item database.
- macOS Development builds only report unsupported build environment and do not register or unregister `mainAppService`, so the Production system login item state is not changed. Real change smoke tests use a temporarily signed Production `.app` and an isolated test user/CI runner, and launch from a temporary unique install directory under `/Applications`, so LaunchServices and `SMAppService` validate the installed main application.
- Enabling and disabling can only be triggered by an explicit user command; normal startup only reads the status. Platform failure does not change configuration and does not block input/runtime/renderer.

## Consequences

- macOS 12 users can use the product's core features, but the settings page clearly shows that launch at login is unavailable.
- Development builds cannot directly exercise macOS registration changes; platform contract tests and Production bundle smoke tests cover it, and signed builds plus the real System Settings approval path still need testing before public release.
- A change in Windows installation location shows stale instead of falsely reporting enabled; enabling again atomically overwrites the current environment's value.
- Startup item state belongs to the platform snapshot, does not enter the configuration schema, and is not held by runtime animation state.

## Verification

- Pure contract tests cover every state/error code, environment naming and Windows command encoding.
- A Windows temporary current-user value smoke test covers disabled -> enabled -> stale -> disabled and ensures only the current environment's value is touched.
- The macOS 12 availability probe does not reference the missing class; macOS 13+ Production bundle smoke from a temporary install directory under `/Applications` covers status, register/unregister and requires-approval mapping, restores the original state at the end and unregisters/deletes the temporary bundle. Unregistering after a first `not-found` registration may normalize to `not-registered`, because neither leaves an enabled login item.
- After smoke on both platforms, run the full format, Clippy, workspace test and release check.
