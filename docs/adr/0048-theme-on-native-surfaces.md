# ADR-0048: Following the theme onto native surfaces

Status: Accepted (2026-09-18)
Depends on: ADR-0030 (reuse existing solutions first), ADR-0031 (tray icon boundary), ADR-0020 (GPUI Kit single dependency entry point)

## Background

1. **Product requirement**: the light/dark choice the user makes must apply to surfaces **the product does not draw itself** — window title bars, system dialogs, context menus, tray menus, file pickers. These surfaces are owned by the operating system, not by GPUI.
2. **Which surfaces can follow the application theme is decided by the platform, not the product**: on macOS, process-level `NSApplication.appearance` changes the whole inheritance chain (window → dialog → menu → panel) together; on Windows only window frames have an official API, and ComCtl32 dialogs, Win32 menus and shell file dialogs have **no** official interface to follow the application theme — at best they follow the **system** theme.
3. **Research conclusion: there is no ready-made crate that can be used directly.** The candidates checked one by one, with summaries:

   | Candidate | Why it cannot be used directly |
   | --- | --- |
   | `dark-light` | Only **detects** system appearance; sets nothing |
   | `tao` / `winit` | Full window libraries; introducing one replaces GPUI's window layer |
   | `muda::MenuTheme` | Upstream explicitly scopes it to menu bars, **not popups**; on Windows it is as good as absent |
   | `tray-icon` / `rfd` | No theme API |
   | `windows` / `objc2-app-kit` | Bindings, not solutions — but that is exactly the layer needed |
   | `winsafe` | A second Win32 abstraction layer for one window attribute is out of proportion |
   | Any `SetPreferredAppMode` wrapper crate | Does not exist on crates.io |

   All required capability is already in the dependency tree (`windows 0.62.2`, `objc2-app-kit 0.3.2`), so per the §3.1 ladder it stops at "installed dependencies + OS native capability", and **adds no third-party dependency**.
4. **The root cause is structural, not scattered bugs.** `bongocat-platform` previously had no theme entry point (`crates/bongocat-platform/src/theme.rs` did not exist), and the constructor signatures of `SystemMenu`, picker and prompt had no theme parameter. Theme knowledge therefore lived only in the UI layer while the native surface owners live in the platform layer — this is the structural reason for "many theme bugs and increasingly messy code".
5. **Current defects (with evidence; full list in the research document §4.2)**:

   - **B1 (P0 / Windows)** `cx.set_window_appearance` is a trait default no-op on Windows (`gpui-pre-0.3.5/src/platform.rs:235`; macOS has an override, the Windows backend has 0 overrides). When a user chooses dark on Windows, **no native surface changes**.
   - **B2 (P0 / macOS)** gpui's macOS override writes `NSApplication.setAppearance:` (process-level), while `update_window.rs` hardcodes `SettingsTheme::System`, whose `System` branch clears the override → **opening the update window clears the dark setting the settings window just applied**, and the next render sets it again (flicker).
   - **B3 (P1)** Three parallel synchronizations with different idempotency caches (`window/view_state.rs:4` has no cache, `update_window.rs` uses `applied_theme`, `window.rs`'s `apply_optimistic_component_theme` compares `cx.theme().mode` and `Theme::change(mode, None, cx)` refreshes no window).
   - **B4 (P1)** Switching back to `System` clears the override first and immediately reads `window.appearance()`, which returns a **cached field** updated only in `appearance_changed()`; the same frame still reads the pre-override value.
   - **B5 (P1)** Native dialogs and all 6 pickers have no `set_parent` (0 hits for `set_parent` across the repository).
   - **B6 (P2)** `bongocat-platform` has no theme entry point; native surfaces that should follow the theme have nowhere to connect.
6. **A scope fact**: the settings window has **no native title bar** on Windows — gpui sets only `WS_SYSMENU | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX` for `WindowKind::Normal`, never `WS_CAPTION`. So "title bar follows the theme" is a real requirement on macOS, while on Windows only the DWM border/rounded corners/shadow remain.

## Decisions

### 1. `bongocat-platform` adds a `theme` module as the single entry point for native theming

`crates/bongocat-platform/src/theme.rs` exposes four types and three functions:

```rust
pub enum AppTheme { Light, Dark }          // resolved value; System is never passed down
pub enum SystemAppearance { Light, Dark }  // current system appearance
pub enum NativeThemeError { .. }           // stable error code, does not enter config
pub fn apply_process_theme(theme: Option<AppTheme>) -> Result<(), _>
pub fn apply_theme(window: &impl HasWindowHandle, theme: Option<AppTheme>) -> Result<(), _>
pub fn init_native_theme() -> Result<(), _>
#[cfg(target_os = "macos")] pub fn system_appearance() -> SystemAppearance
```

`apply_process_theme` is the startup entry: `bongocat-app` reads the persisted `appearance.theme` before moving `Application` into the settings service, and calls it in the `gpui_application.run` main-thread callback before creating the overlay window. This way macOS's `NSApplication.appearance` takes effect before the model window and its context menu; the theme does not depend on whether the settings window was ever opened. Window-level `apply_theme` is still used for the Windows DWM window frame and for idempotent re-application after the settings/update windows are created. `apply_process_theme` is a no-op on Windows; system menus/dialogs/file dialogs are preset by `init_native_theme` to follow the system theme.

`AppTheme` is a **resolved** value: the caller decides what `System` means, and the platform layer never receives `System`, so two call sites cannot derive different answers.

### 2. `System` resolution is owned by the platform layer, with one resolution site in the whole crate

`SettingsTheme::System` no longer reads `window.appearance()`. On macOS it uses `bongocat_platform::system_appearance()` (`NSApplication.effectiveAppearance`); other platforms keep gpui's value (they never install an app-level override, so gpui's answer is the system value). This directly fixes B4: the platform layer queries the **currently effective** appearance, not a cache that waits for a callback to refresh.

Inside `bongocat-ui`, only `resolved_theme_mode(theme, window, cx)` performs this resolution; both the render path and the smoke assertions call it. **The smoke check previously derived its expected value independently with `component_theme_mode(theme, cx.window_appearance())`**, which is not the path the product actually takes; the smoke check's job is to prove what the product does, and deriving the expected value with its own second formula would only let the two drift quietly, so it now calls the product's own entry point.

**Why macOS does not reuse gpui's existing query (the §3.1 evaluation record)**: gpui's `App::window_appearance()` and `Platform::window_appearance()` (`gpui-pre-macos-0.3.5/src/platform.rs:718`) do already read `NSApplication.effectiveAppearance` live, so formally they would do. But their name mapping (`gpui-pre-macos-0.3.5/src/window_appearance.rs`) recognizes only `Aqua`, `DarkAqua`, `VibrantLight`, `VibrantDark`, and for everything else **prints to stdout and falls back to `Light`**. With macOS "Increase contrast" enabled, AppKit reports `AccessibilityHighContrastDarkAqua`, which gpui treats as light, so the product would draw a light UI on a dark system. This is a pre-existing gpui defect the product must not inherit, so this site is self-written (about 15 lines) instead of reused.

### 3. macOS: process-level `NSApplication.setAppearance:`

This is the only approach that covers all four surface rows. Setting it per window would leave menus and panels on the system theme, because `NSWindow.appearance` is not inherited by menus a window presents itself.

The `NSAppearanceName*` constants are written as string literals (`appearanceNamed:` and `-isEqualToString:` both compare content), avoiding an `unsafe` import for one constant. Dark detection accepts all three names `DarkAqua`, `VibrantDark` and `AccessibilityHighContrastDarkAqua`.

### 4. Windows: official API for window frames; other surfaces accept "follow the system theme"

- Window frame: `DwmSetWindowAttribute` + `DWMWA_USE_IMMERSIVE_DARK_MODE` (the only documented approach). When `theme = None` (follow system), re-derive the system appearance with the **same `UISettings` query gpui uses** and write the attribute explicitly — once written, the attribute no longer follows system preference automatically, and the write must share gpui's source, otherwise two writers overwrite each other. See "Correction (2026-09-18)" at the end.
- Dialogs / menus / file dialogs: **the product does not draw them**, so they accept following the system theme. To make them actually dark when the system is dark, the process calls the undocumented `SetPreferredAppMode` (`uxtheme.dll` ordinal 135) once before creating any window, with `PreferredAppMode::AllowDark` (= 1).

  Choosing `AllowDark` rather than `ForceDark` is deliberate: the contract for these surfaces is "follow the **system** theme", not "follow the application theme". Using `ForceDark` would show dark surfaces to users whose system is light, contradicting the boundary in item 4.

  The call site is in `main`, after `RunOptions::parse` and before any window, **once, and never undone**.

### 5. Apply the process-level theme first at startup

The global source of truth for the theme is the persisted `appearance.theme`, not the settings window lifecycle. Before creating the overlay, `bongocat-app` resolves that field and calls `bongocat_platform::apply_process_theme`: on macOS this directly sets `NSApplication.appearance`, so the model window and its context menu inherit the right appearance from the first frame; on Windows this entry enforces nothing at app level, and `init_native_theme` continues to let system-owned surfaces follow the system. The settings/update windows still call `apply_theme` when opened, but that is idempotent compensation, not a precondition for first effect.

### 6. Native theme failure is not fatal

Failures of `apply_theme` / `init_native_theme` always degrade to "that surface keeps the system appearance", which is each platform's documented fallback. The UI layer therefore discards the result with `let _ =`, reports no error, changes no config and does not block startup. Reason: the surfaces that can fail are exactly the ones that **could not follow the application theme anyway**; refusing to start or showing an error over an appearance switch is worse.

### 7. The update window carries the application appearance instead of hardcoding `System`

`UpdateView` adds an `appearance_theme` field, `open_update_window` adds a parameter of the same name, and `ProductCoordinator` caches it and keeps it in sync in the system menu poll. The update window's `observe_window_appearance` callback now reads `appearance_theme`: it reacts to system changes only when the current preference is `System`; a fixed preference has already been handed to the platform and must not change when the system changes. This fixes B2.

## Explicitly not done

- **No new third-party dependencies**: capability is already in `windows` / `objc2-app-kit`, see Background item 3.
- **Do not draw menus or dialogs ourselves**: that rewrites system controls and loses the platform's accessibility and input-method integration.
- **Do not use `muda::MenuTheme`**: upstream explicitly says it does not cover popups; using it would only make people think it is solved.
- **No Linux**: out of the initial release scope (ADR-0006); Linux branches of `apply` / `init` are **documented no-ops**, not TODO items.
- **No colors in the platform layer**: this module answers only "which appearance", not "what color".
- **No config fields for native surfaces**: `schema_version: 1` is unchanged; `appearance.theme` remains the only source.
- **Do not fix B5 (picker/prompt `set_parent`) here**: that is a modality ownership and UX defect, not a theme defect. On macOS a parentless dialog inherits `NSApp` appearance and already follows the application theme; on Windows it follows the system theme. Fixing it is a separate change.

## Residual risks and items to verify (must not be treated as confirmed)

1. **`SetPreferredAppMode` is an undocumented ordinal export.** Microsoft has never published a header or function name; the ordinal may be removed or change meaning in future Windows versions or patches. What is handled: resolved with `LOAD_LIBRARY_SEARCH_SYSTEM32` (preventing hijacking by a same-name DLL), result cached, and on absence it returns `NativeCallFailed` and silently degrades. **This does not prove consistent behavior across all supported Windows versions.**
2. **The Windows branch was verified only by compiling an isolated crate, not a real target build.** The workspace cannot cross-compile to `x86_64-pc-windows-msvc` (`libdeflate-sys`, from `oxipng`, needs a Windows C toolchain). The Windows branch was extracted and compiled by itself in an isolated crate at `/tmp/theme-win-check` (`raw-window-handle 0.6.2` + `windows 0.62.2`, same features), and both `cargo check` and `cargo clippy -- -D warnings` passed. **Types being correct does not mean runtime behavior is correct.**
3. **Neither platform was verified on a real machine.** Not confirmed on Windows that the dark DWM border and dark dialogs/menus/file dialogs actually work; not confirmed on macOS that title bars, dialogs, tray menus and file panels switch with the application theme.
4. **`NSApplication.appearance` has a wider reach than required.** It is process-level and affects surfaces the product does not list (for example everything AppKit draws itself). No side effects have been observed, but this is a "does more than asked" choice.
5. **Native surfaces on the update window / settings page lag.** When the settings page switches theme from the dropdown, `apply_optimistic_component_theme` changes only the component theme and does not touch native surfaces (that function has no `Window`); native surfaces update only after the config round trip + next snapshot poll. The lag is one poll cycle; eventual consistency. (After the correction, the **component half** of `System` resolves immediately on click — see correction item 2 at the end; the native window frame still lags one round trip, and that boundary is unchanged.)
6. **`AccessibilityHighContrastDarkAqua` appears only with increased contrast.** Treating it as dark is deliberate (see decision 2: gpui would treat it as light), but it has not been verified on a real machine with increased contrast + dark.
7. **`apply_theme` requires the main thread (macOS), but the UI layer discards the result.** Calling from a non-main thread returns `WrongThread` instead of panicking, and `system_appearance()` returns `Light` on non-main threads (a neutral fallback, not the real answer). Both are deliberate degradations, but `apply_native_theme` discards the return value with `let _ =`, so **a thread-model regression would appear as "the theme quietly stops working" with no signal**. Currently `apply_component_theme` is called only from render, so this path does not exist; making it diagnosable would need a fixed code under ADR-0017's bounded logging contract, not done here.
8. **This ADR covers only "which appearance", not colors.** Theme colors are not split into a separate crate; they are consolidated inside `bongocat-ui`.
9. **`apply_optimistic_component_theme` and `resolved_theme_mode` are still two functions.** The former serves only the single scenario "the user just clicked the dropdown and the config has not round-tripped yet", and has no `Window`, so it was not merged into the single entry point. B3's three parallel synchronizations have converged into two clearly separated responsibilities — "one resolution + one optimistic path" — but not into one.
10. **macOS's AppKit exit path does not return to `main`, so failures must be handled at a reachable boundary.** `App::quit()` goes through `msg_send![NSApplication, terminate:]` (`gpui-pre-macos-0.3.5/src/platform.rs:557-575`), and `NSApplication::run()` does not return; the trailing `Arc::try_unwrap(failures)` summary is forever unreachable on macOS. The smoke check used to record failures yet exit 0, fixed by TODO item 87: the app's own macOS exit path in `on_app_quit` first calls `begin_product_shutdown`, awaits the full `ProductShutdown::finish()`, then exits via `std::process::exit(product_failures_exit_code(&failures))` according to the final accumulator; failures produced inside `finish()` therefore propagate too. `exit_after_automated_smoke` remains only for the fallback path where AppKit terminates on its own and async shutdown cannot finish. Clean `--settings-window-smoke` exits 0; temporarily injecting `forced finish failure` inside `ProductShutdown::finish()` yields exit 1 and `product run failed: forced finish failure`; the probe has been reverted. **Remaining boundary**: when AppKit terminates on its own and the shutdown future has not finished, the fallback helper can see only failures recorded at call time; that path is still subject to OS termination timing.
11. **After converging to a single resolution entry point, smoke assertions can only verify "consistency", not "correctness".** The value the product sets and the value the smoke check expects come from the same `resolved_theme_mode`, so feeding a wrong resolution to both sides still passes (confirmed with mutation). Correctness of the resolution itself depends on the two documented APIs `NSApplication.effectiveAppearance` and `appearanceNamed:`, plus two invariant unit tests; there is no end-to-end correctness test.

## Postscript (2026-09-18): the startup permission dialog exception is fixed

The "alerts | application theme" row in this document covers only AppKit dialogs reached through the `NSApplication.appearance` inheritance chain. A real-machine screenshot on the day of landing showed the startup permission prompt still light while the app was dark: that prompt went through `rfd`'s parentless message box = `CFUserNotification`, which does not go through AppKit at all and is not on the inheritance chain — ADR-0048's implementation was not wrong; the prompt itself was not on the fixed path. Per ADR-0032 "Theme appearance correction (2026-09-18)" it was changed to a main-thread `NSAlert`, so this table now holds for all of the product's system dialogs.

## Correction (2026-09-18): `System` fallback on Windows is no longer a no-op, and the optimistic path covers `System`

Real-machine testing (Windows, fixed light → switch to "follow system" with a dark system) found two regressions, both caused by a wrong premise in this document, and both were fixed; the fix itself exposed a second-writer problem, corrected again the same day:

1. **The title bar no longer followed the system after a manual theme switch.** Root cause: once `DWMWA_USE_IMMERSIVE_DARK_MODE` is written explicitly (for example after choosing light), Windows draws the window frame with that value and **no longer follows system preference automatically**; first startup followed it only because the gpui backend queried the system appearance via WinRT `UISettings` when creating the window and wrote the correct value explicitly. Decision 4's original premise "do nothing when `theme = None`" therefore does not hold. Fix: on Windows, `apply` with `None` **re-derives the system appearance with the same `UISettings.GetColorValue(Foreground)` query gpui uses** (same API, same brightness formula) and writes the attribute explicitly; when WinRT is unavailable it falls back to the `AppsUseLightTheme` registry value, then to light (the documented fallback). While preference is `System`, a flip of system preference makes the settings window's `observe_window_appearance` callback call this entry again to re-derive. After writing, `SetWindowPos(SWP_FRAMECHANGED)` triggers a non-client repaint so real-time switching is immediately visible on visible windows.
2. **A light blank/flicker appeared at the moment of switching.** Root cause: `apply_optimistic_component_theme` previously worked only for fixed Light/Dark; the `System` branch left the component theme untouched, so the UI waited for the config round trip + snapshot to go dark (residual risk 5's lag, amplified into visible flicker on the most common path). Fix: the optimistic path now resolves `System` immediately too — on macOS clear the app-level override first and then resolve (same order as `apply_component_theme`, "native first, then resolve"; otherwise it reads the fixed value just cleared); on Windows there is no process-level override to clear, `apply_process_theme(None)` is a no-op, and the window frame is corrected by `apply_component_theme` after the round trip. On a failed request, the existing `applied_theme = None` resynchronization path guarantees rollback.
3. **Second correction: the follow-system query must share gpui's source.** The first fix derived the value from the `AppsUseLightTheme` registry value; real-machine testing found the title bar still light: gpui had already written dark via `UISettings` when creating the window, while the registry derivation produced light, so **the later registry result overwrote gpui's correct value**. When two writers disagree, the later one always wins, so "follow system" derivation must not have a second source of truth — now unified on the `UISettings` gpui uses, with the registry value only as a fallback when WinRT is unavailable.

Verification: `cargo check` / `cargo clippy -D warnings` (platform, ui, app) and `cargo test -p bongocat-platform -p bongocat-ui` (52 + 117 passed) are all green; real-machine Windows switching from light → follow system (dark) title bar and flicker-free behavior remain to be retested.

## Verification

Completed (2026-09-18, local macOS arm64, pinned toolchain 1.97.1):

- `just check` six gates all green: `cargo fmt --all -- --check`; three strict Clippy runs (workspace excluding app, app `storage-test-injection`, app `production`); `cargo test --locked --workspace` **749 passed / 0 failed**; `cargo check --locked --workspace --release`.
- `cargo check --locked --workspace --all-targets` passes, and `bongocat-platform` / `bongocat-ui` / `bongocat-app` have no warnings.
- Windows branch cross-compilation: `cargo check --target x86_64-pc-windows-msvc` and `cargo clippy --target x86_64-pc-windows-msvc -- -D warnings` in `/tmp/theme-win-check` both pass (confirmed the file was actually compiled by temporarily injecting `compile_error!`, then reverted).
- `crates/bongocat-platform/src/theme.rs` unit tests: `error_codes_are_stable_and_unique` (4 error codes unique with the `native_theme_` prefix), `only_dark_reports_itself_as_dark`.
- `crates/bongocat-ui` adds 2 invariant tests (117 total):
  `only_the_system_choice_lets_the_system_decide` asserts that a fixed preference resolves to the same mode for all four system appearances `Light`/`Dark`/`VibrantLight`/`VibrantDark`, and that only `System` may follow the system; `the_native_and_component_halves_pin_together` asserts that `pinned_native_theme` and `pinned_theme_mode` are pinned or unpinned together. Both were verified to have teeth with **mutation testing**: changing `pinned_theme_mode(SettingsTheme::Light)` to return `Dark` fails both tests, then reverted.
- Dependency feature changes recorded with purpose: `objc2-app-kit` adds `NSAppearance`, `windows` adds `Win32_Graphics_Dwm`.
- **Theme global startup path tested**: `--run-seconds 4 --hidden-model-switch-smoke` (settings window not opened) exits 0; the model overlay starts normally and completes the hidden model switch; at startup `apply_process_theme` is called before overlay creation, so the model window and its context menu no longer depend on the settings window.
- **macOS runtime smoke (`just dev-smoke` = `--run-seconds 4 --settings-window-smoke`) ran and exited 0**: settings window opened, accessibility bridge attached, `show_general_page_for_smoke` ran `apply_component_theme` → `apply_native_theme` → `NSApplication.setAppearance` / `effectiveAppearance` on the main thread, with no panic, no `WrongThread`, and normal shutdown. Exit 0 now has basic failure-propagation guarantees: automated smoke recording a failure before quit exits 1.
- **Exit-code mutation verification**: injecting `forced smoke failure` in the smoke branch on 2026-09-18 gave exit 1; injecting `forced finish failure` inside `ProductShutdown::finish()` on 2026-09-23 gave exit 1 from the same `--settings-window-smoke` command with stderr `product run failed: forced finish failure`; both reverted and each gave clean smoke exit 0. This proves the app's own exit path has teeth in the final shutdown stage too.
- **Theme assertion strength is still limited**: `resolved_theme_mode` is called by both the product path and the smoke check's expected value, so the smoke check verifies consistency; the resolution itself is constrained by the documented macOS `effectiveAppearance`/`appearanceNamed:` APIs and invariant unit tests, not by end-to-end visual theme verification.

**Not run**: real-machine theme switching on both platforms (visual confirmation of light/dark title bars/dialogs/tray menus/file panels); measured Windows DWM dark border and dark dialogs/menus/file dialogs; `SetPreferredAppMode` behavior across Windows 10 1903 / 11 versions; follow behavior after the system theme changes while running; increased-contrast + dark combination; macOS exit-code timing when AppKit terminates on its own and the shutdown future has not finished.
