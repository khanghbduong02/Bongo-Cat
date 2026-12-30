# ADR-0019: gpui-component Design System

Status: Superseded by ADR-0020 (2026-09-04)

> Later revision (2026-09-23): besides supersession by ADR-0020's facade, ADR-0054 further retired the project AccessKit bridge; the component and semantic details in this document are historical evidence only.

## Background

The settings window needs theming, input and desktop controls compatible with the pinned `gpui 0.2.2`. The maintainer decided to replace the existing `guise-ui 1.5.3` with `gpui-component` and designated its official component documentation as the source of truth for the API.

## Decision

- The workspace uses GPUI Kit's official development version `gpui-component 0.5.2` at revision `c0946e6acdc9e2f984f317ef7f998ee2c79f1a87`, with unused optional features disabled; its license is Apache-2.0 and it depends on GPUI `0.2.2`. GPUI Kit's manifest uses the official Zed git source; the committed `Cargo.lock` pins the currently resolved GPUI revision `55c0cc36d18cf06c6c54f640a87ce83d09413ae4`, avoiding two copies of GPUI types in the component and the application; `gpui_platform` uses the same Zed source.
- The settings window calls `gpui_component::init` before creating components for the first time, uses the official `Root` as the window root view, and syncs `Theme` when the system appearance changes.
- This GPUI revision installs its own AccessKit adapter for windows by default, while the existing project bridge still carries the validated macOS AX/Windows UIA semantics and action contract. During the transition, all GPUI application entry points use `Application::new_inaccessible(gpui_platform::current_platform(false))`, disabling only the duplicate GPUI adapter, to avoid two `accesskit_macos` copies registering the same Objective-C class on one NSView and triggering abort; the project bridge continues to provide accessibility. After migrating to GPUI's native element-level semantics, the project bridge, direct AccessKit dependency and this compatibility constructor must all be deleted together, and the dual-platform accessibility gate rerun.
- Icon assets use the official `gpui-component-assets = 0.5.1` `Assets` (Lucide SVG), registered with GPUI via `Application::with_assets`; the application does not maintain duplicate `icons/*.svg` files.
- The UI uses the component library's `Settings`, `SettingPage`, `SettingGroup`, `SettingItem`, `SettingField`, plus `Button`, `Switch`, `Tag`, `Input` and `NumberInput`. Preference pages are managed by the official Settings sidebar, with SettingGroup used by responsibility inside a page; Settings' built-in search filters by SettingItem title, description and explicit keywords, page/group names are provided as keywords per ADR-0066, and business keywords are no longer stuffed into visible descriptions. `InputState` holds only edit state; `InputEvent`/`NumberInputEvent` convert into existing typed commands, and the runtime snapshot remains the source of truth for persisted state.
- `gpui-component 0.5.2` has no ordinary `Card` primitive; `HoverCard` is a hover preview component, not a content container. Settings groups use the official `GroupBoxVariant::Outline`, and complex content such as model management and diagnostics embeds through the official `SettingField::element`, without building a parallel settings framework.
- Third-party types do not enter the runtime, config or model public API. When maintenance stops or the GPUI version is incompatible, the replacement boundary stays inside `bongocat-ui` and the window initialization code.

## Impact

`gpui-component` offers a wider control set, but its transitive dependencies and build cost are higher than Guise. The lock file must be committed, and later upgrades continue to audit version, license, platform build and complete input/window smoke per the repository dependency rules. Dual-platform accessibility, scaling and real interaction evidence remain UI completion gates; this ADR does not mark those TODOs complete.
