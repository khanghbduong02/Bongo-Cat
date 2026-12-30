# ADR-0051: Login startup is unavailable in development builds

Status: Accepted (2026-09-20)
Revision: ADR-0043 (only replaces its decision that "Development builds now support the startup item"); 2026-09-23 (the setting is presented as a fully disabled row)
Depends on: ADR-0008 (application identity and storage environments), ADR-0043 (startup item backend unified on auto-launch)

## Context

When ADR-0043 unified the two platforms' startup item backends on `auto-launch`, it included Development builds in the supported range: different `app_name` values (the macOS plist Label and Windows HKCU value name) isolated development and production registrations, so development builds could exercise the real registration lifecycle on the local machine. The contract therefore kept `StartupItemUnsupportedReason::BuildEnvironment`, but the backend never produced it (ADR-0043 originally: "kept as a contract variant with no current producer; the UI handling branch remains as a defensive path").

The facts that shape this ADR:

1. **A login item points at "the current executable", whose lifetime is longer than the process.** Login startup writes `current_exe()` into the operating system's startup configuration, and the system launches that path the next time the user logs in.
2. **A development build's executable is a build artifact, not an installed application.** It lives under Cargo's `target/`; `cargo build`, `cargo clean`, switching profiles, or simply deleting the directory replaces or removes it. A switch turned on in a development build leaves a login item pointing at a stale or missing binary, and no UI in the product can explain this.
3. **The contract already has a state prepared for this.** `Unsupported(BuildEnvironment)` and `SettingsStartupItemState::can_set_enabled()` already express "this build does not support this capability" as an immutable state, and the UI handling branch has always existed; it simply had no producer.
4. **The visible switch previously disagreed with the semantics it declared.** When there was no action to take (snapshot not ready, pending operation, unsupported platform), the accessibility node reported disabled while the visible switch could still be clicked and emit commands (users reported exactly this kind of "clickable but meaningless" control).

## Decision

### 1. The gate is in the application layer and keyed on the build environment

`bongocat-app`'s `system_startup_item_state()` and `system_set_startup_item_enabled()` report `SettingsStartupItemState::Unsupported(BuildEnvironment)` directly whenever `BUILD_ENVIRONMENT != Production`:

- The read direction returns `SettingsStartupItemStatus::State(Unsupported(BuildEnvironment))` without calling `bongocat-platform`, so a development build does not even query the system startup item.
- The write direction returns `Ok(Unsupported(BuildEnvironment))`. This is a no-op rather than an error: a switch that would send the command is already disabled, and a leftover window or scripted client should not receive a failure the user cannot resolve. Both directions return the same value, so a client cannot observe the capability changing between read and write.

The check is written as "is it Production" rather than "is it Development", so any future build environment is unavailable by default instead of gaining registration capability by default.

Choosing the application layer over the platform layer matches existing precedent: `update_check_available()` (development builds do not install release artifacts) likewise decides "does this build artifact have this capability" in `bongocat-app`, with `bongocat-update` used only as the capability implementation. `bongocat-platform` and its `auto-launch` backend, `StartupItemEnvironment`, both `app_name` values, and the opt-in lifecycle smoke all stay unchanged; the Production path continues to use them.

### 2. UI: the whole row is greyed out with the unified disabled style, and the reason stays visible

- `StartupItemPresentation` gains `disabled: bool`, true only for `Unsupported(BuildEnvironment)`; every other state (initializing, retryable, enabled, disabled, needs approval, login item missing, platform/system unsupported) is `false`.
- The visible setting is disabled as a whole row via `SettingItem::disabled(startup_item.disabled)` only when "this build simply does not offer the capability", matching the disabled presentation of items such as "hover hide delay". This is a different question from "can it be operated right now": the latter is answered by `action` and is still declared disabled / not clickable only by the accessibility node. Keeping the two separate is what lets a shipped build still present the row as normally available while its snapshot is not ready — exactly the boundary requested here.
- The row copy continues to reuse the catalog's existing `settings.application.startup.unsupported_build`; the development build's `description` stays as visible explanation, no longer attached to a Tooltip, and the `Switch` is no longer hand-written.

## Explicit non-goals

- **Do not delete `StartupItemEnvironment`, the Development `app_name`, or the opt-in smoke from the platform contract**: the Production path still needs them, and deleting them would remove the sole carrier of "environment isolation".
- **Do not block again in the platform layer**: the application layer is the only producer; a duplicate decision would create a second source of truth.
- **Do not add a new copy key for this state**: the catalog already has the same sentence, and a second wording would only risk drift.
- **Do not auto-clean**: do not scan for and remove historical `BongoCat Development` login items at startup. The product does not delete system configuration items it never wrote (ADR-0008's environment isolation principle); the user removes that item manually.

## Consequences

- Development builds no longer write the `BongoCat Development` login item. **An existing such item is not cleaned up automatically**: on macOS it is `~/Library/LaunchAgents/BongoCat Development.plist`, and on Windows it is the same-named value under HKCU Run. The local machine (macOS) was checked and the file does not exist, so there is no affected registration here.
- Development builds can no longer exercise the real registration lifecycle. That coverage is carried by the Production build's `--startup-item-smoke` (`main.rs`, which already requires `BUILD_ENVIRONMENT == Production`) and by CI.
- `StartupItemEnvironment::Development` still exists in the platform contract, but the production path no longer constructs it — the application layer passes down only `Production`. `bongocat-app`'s tests pin this difference.
- macOS 12 users and Windows users are unaffected: the gate looks only at the build environment, not at platform or OS version.
- The row's behavior in shipped builds is unchanged: it is disabled only when "the build does not offer the capability", and no state outside development builds greys it out. While initializing or with pending operations, the accessibility node still reports disabled / not clickable while the visible control stays available — exactly as before; this change only aligns the development build's full-row presentation.

## Residual risks and items to verify (not to be treated as confirmed)

1. **The full-row disabled style relies on gpui-kit's `SettingItem::disabled`, with no pixel-level screenshot assertion.** Current tests cover the presentation's `disabled` predicate and command/accessibility semantics; visual consistency follows gpui-kit's existing setting items.
2. **Not confirmed on real Windows hardware**: the local machine cannot run the `cfg(windows)` path. This change lives in the application and UI layers and does not change platform code.
3. **A historically registered development login item must be removed by the user manually**; the product provides no entry point and no prompt.
4. **The platform-side Development branch is now driven only by its own opt-in smoke**: `startup_item_native::startup_item_lifecycle_smoke_restores_original_state` still runs disabled → enabled → disabled on `StartupItemEnvironment::Development`, while the product path no longer reaches it. It is kept because the Production path needs the same backend construction and it still evidences that "environment-name isolation still holds"; the cost is that the only place in this repository where a Development registration can be observed is that `--ignored`-marked test case.

## Verification

Completed (2026-09-23, local macOS / aarch64):

- `bongocat-app`: `login_startup_is_gated_on_the_build_environment` asserts that `startup_item_available()` equals `BUILD_ENVIRONMENT == Production` (the same case holds under both the development and `--features production` feature sets); `a_development_build_reports_login_startup_as_unavailable` asserts that a development build's read returns `State(Unsupported(BuildEnvironment))` and both write directions, `true` and `false`, return `Ok(Unsupported(BuildEnvironment))` rather than an error.
- `bongocat-ui`: `the_startup_row_is_disabled_exactly_where_the_build_cannot_offer_it` asserts, across all platform states × `blocked`, that `disabled` is exactly "the build environment does not support it"; `a_development_build_disables_the_startup_row_with_visible_copy` pins the development build's visible copy (the original Chinese catalog text); `the_startup_row_stays_operable_in_every_actionable_state` asserts that all three actionable states a shipped build can produce are not disabled.
- The settings-window smoke's startup item assertions are unchanged (the accessibility node reports disabled/clickable/focusable based on `action == None`), and the visible row-level disabled rule is covered by the presentation cases above.

**Verification command**: `just check` (format, grouped Clippy, workspace tests, release check) passed.

**Not run**: visual screenshot confirmation of the greyed-out row, real Windows hardware.
