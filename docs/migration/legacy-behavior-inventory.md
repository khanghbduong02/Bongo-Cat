# Legacy Behavior Inventory

Status: feature scope and priorities are frozen
Baseline commit: `44f44bc`
Recorded: 2026-08-28

## Priorities

- `P0 launch`: required for the first Windows/macOS release; old defects may be fixed, but product capabilities must not silently disappear.
- `Not migrated`: kept only as behavior comparison or counter-examples; it does not enter the BongoCat product implementation.

The priority describes a product capability and does not promise to copy the old implementation. A behavior listed as `P0 launch` still has to pass a fixture, a platform contract, or on-device acceptance before compatibility can be claimed.

Revision (2026-09-16): main-window corner radius was raised from `P1 post-launch` to `P0 launch`. Maintainers asked the new version to support the old version's existing window corner-radius setting, so this capability enters the launch scope; this line also changes the open question from "consistency between native window edges and background resources" to "anti-aliased edges and multi-layer overlap", because the new version keeps the fragment-shader path that clips by percentage of window width and height and no longer introduces a native window-shape API.

Revision (2026-09-16): main-window hover-delay hiding was raised from `P1 post-launch` to `P0 launch`. Maintainers asked the new version to support the old version's existing "hide on mouse enter + hover delay" setting, so this capability enters the launch scope; the open question changes from "multi-display bounds and lost leave events" to "real-device fade-out feel and click-through timing", because the new version implements hiding as a window alpha fade plus temporary click-through, while the old version used DOM `opacity` plus `setIgnoreCursorEvents`; the visual feel and click-through timing of the two need a side-by-side check on real hardware.

Revision (2026-09-19): behavior shortcuts were raised from `P1 post-launch` to `P0 launch`. Maintainers asked the new version to keep the old version's behavior of "after a model loads, automatically assign a key chord to every motion and expression"; otherwise the shortcuts page stays entirely empty until the user records a shortcut, which is a silent loss of product capability. The layering, order and capacity of automatic assignment match the old version; the intentional difference is that an occupied chord is skipped instead of reused (the old version indexed by position, so after a user changed one entry it could issue an already-occupied chord again, and the whole configuration file becomes invalid because of duplicate chords), and application-level command bindings also count as occupied. The `shortcuts.model_behaviors_enabled` switch still defaults to `false`: assignments are still written to configuration and remain visible and editable on the page, but they do not enter the platform match table before the user enables them.

Revision (2026-09-21): the occupation scope of behavior shortcuts was narrowed to "same model + application-level command". Maintainer feedback: after switching models, only the current model's shortcuts should take effect, and each model should renumber from `Cmd+1` (macOS) / `Ctrl+1` rather than continuing after the previous model. The original implementation counted chords of every model in configuration as occupied, so the second activated model received a range starting at `Cmd+8`; the whole configuration (including inactive models) was also registered as global hotkeys, of which only the current model's half could ever trigger. Conflict checks are now scoped (unique within commands, unique within the same model, and model bindings must not conflict with commands); chords may be reused across models, and the platform table compiles only the current model's bindings; switching models rebuilds that table immediately, so the model being left occupies no chords anymore.

Revision (2026-09-21): each of the two gates follows its own group. The model-behavior shortcut switch moved from the "Interaction" page to the first row of the "Model behavior shortcuts" group on the shortcuts page and was renamed "Enable model behavior shortcuts"; application-level shortcuts gained their own gate "Enable window shortcuts" (`shortcuts.commands_enabled`, default `true`). Both switches expose a positive field directly (no negation) and carry only a title without a description. Defaults are unchanged: window shortcuts take effect by default, model-behavior shortcuts are off by default. Each gate only excludes its corresponding half from the platform match table; it does not clear or rewrite bindings. See ADR-0052.

Revision (2026-09-24): the behavior-inventory baseline `44f44bc`'s `src/pages/main/index.vue` applies `window.opacity / 100` to the root container that holds the background, the Live2D canvas and the key images, instead of changing each Live2D drawable separately. BongoCat therefore defines window presentation opacity as one alpha applied to the final surface; the platform implementation details still need on-device readback verification.

## Feature matrix

| Area          | Behavior                                                | Priority      | Source conclusion                                             | Open question                          |
| ------------- | ------------------------------------------------------- | ------------- | ------------------------------------------------------------- | -------------------------------------- |
| Main window   | Transparent, borderless, skips taskbar by default       | P0 launch     | Main window is transparent, undecorated, shadowless and skips the taskbar by default | Native alpha, taskbar and shadow       |
| Main window   | Show/hide, always-on-top, click-through                 | P0 launch     | Directly controlled by configuration, shortcuts and menu      | Layering, focus and recovery on both platforms |
| Main window   | Left-button drag                                        | P0 launch     | Window drag is invoked on main-window press                   | Temporary operation entry while click-through is on |
| Main window   | 10%-500% scale and 10%-100% opacity                     | P0 launch     | Changed in the settings page and by right-button drag; numeric entries are no longer duplicated in the tray/context menu | Logical size, Retina/DPI and gestures  |
| Main window   | Corner radius                                           | P0 launch     | The old version clipped content by percentage                 | Anti-aliased edges and multi-layer overlap |
| Main window   | Hover-delay hiding                                      | P0 launch     | Hides content and becomes temporarily click-through when the cursor enters; restores on leave | Real-device fade-out feel and click-through timing |
| Main window   | Keeps itself on screen                                  | P0 launch     | After move/resize, clamps to the bounds of the display holding the cursor | Display removal and negative-coordinate fallback |
| Window state  | Restores positions and sizes of the main and settings windows | P0 launch | The old version saves physical x/y/width/height for both windows | Stable display id and DPI changes      |
| Main menu     | Opens settings, shows/hides, click-through, always-on-top and hover-hide for the model window, available check-for-updates, and quit; tray and model-window context menu share one menu | P0 launch | Both entries reuse the same popup root and model-window group | Shared-menu layering, state and real-device clicks |
| Keyboard      | Key pictures are split by left/right key directories    | P0 launch     | Only the last pressed key per hand is kept                    | Confirm product semantics for multiple keys on one hand |
| Keyboard      | Unsupported F keys fall back to Fn; left/right modifiers fall back to the generic key | P0 launch | `key.replace(/F(\d+)/, 'Fn')`: `Fn.png` is the shared fallback image for F1–F24, **not the Fn key** (ADR-0049) | Closed: `Fn` keeps its original meaning, `Fn.png` is not renamed |
| Keyboard      | macOS bottom-left Globe key (Fn key)                    | P0 launch     | Old name `Function` (`rdev`'s `Key::Function`, keycode 63); reachable, but no known model provides that image | Closed: product name `Globe`, `Function` as last alias (ADR-0049); not verified on real hardware |
| Keyboard      | CapsLock fires briefly                                  | P0 launch     | Restored fixed 100ms automatic release                        | Closed: on macOS 27.0 this key is latched, physical release delivers no event, and the adapter synthesizes release (ADR-0004) |
| Keyboard      | A 3-second auto-release timer on every KeyDown          | Not migrated  | The old Windows fallback breaks long presses and cannot prove a real release | Replaced by KeyUp, reconcile and Reset |
| Mouse         | Left and right buttons drive dedicated model parameters | P0 launch     | Left maps to Left; the old version mapped every other button to Right | Independent semantics for middle and side buttons |
| Mouse         | Every non-Left button is treated as Right               | Not migrated  | Would map middle and side buttons incorrectly to right click | New protocol enumerates explicitly or ignores |
| Mouse         | Current-display normalized coordinates drive angle and eye-ball parameters | P0 launch | X/Y map to parameter range; Z uses X/Y product          | Mixed DPI, negative coordinates and bounds |
| Mouse         | Exponential position smoothing, ignore mouse and horizontal mirror | P0 launch | 60 FPS baseline decay is 0.75, converges when distance <0.5 | Deterministic tick and mirror fixture  |
| Gamepad       | Buttons, D-pad and trigger drive left/right key pictures | P0 launch     | Gamepad-mode on/off controls independent listening            | Dead-zone, disconnect reset and reconnect |
| Gamepad       | Both sticks display, press and XY parameters            | P0 launch     | Uses the `CatParamStick*` parameter family                    | Multiple-gamepad selection and profile differences |
| Live2D        | Loading model3, moc, texture and cdi                    | P0 launch     | The old version picks the first model3 in the directory       | New version must reject multiple entries and diagnose |
| Live2D        | Motion group/index, normal priority and lock group      | P0 launch     | Motions can be previewed and bound to shortcuts               | Priority, concurrency and stop semantics |
| Live2D        | Expression switching by index                           | P0 launch     | Expression bindings use model id + index                      | Stable resource id and model switching |
| Live2D        | Physics, pose, fade, EyeBlink and parameter updates     | P0 launch     | Bundled models have no physics/pose; custom models do include physics | Licensed real samples and Framework basis |
| Live2D        | Motion sound and maximum FPS                            | P0 launch     | Sound on by default, 60 FPS                                   | Audio backend, silent resources and hidden-state throttling |
| Models        | Three presets (standard, keyboard, gamepad) and custom models | P0 launch | Rebuilds presets and keeps custom entries on startup          | User-model schema, stable id and mode source |
| Models        | Directory selection, drag-and-drop, multi-select import and copy into the current environment's data root | P0 launch | The old version copies the selected directory directly        | Safe preflight, cancel and conflicts   |
| Models        | Ordinary packages determine input mode from `left-keys`/`right-keys` key images | P0 launch | The old version treats `East` as gamepad, otherwise right-keys as keyboard | ModelStore staging determination, reject failures and persist `input_mode` |
| Models        | Delete, switch, preset protection and reveal in file manager | P0 launch | Presets cannot be deleted; custom models can be deleted       | Prepare/commit and delete transaction  |
| Models        | Removing from the model list even when deletion fails   | Not migrated  | `finally` updates the list unconditionally, which can create disk/configuration inconsistency | Failure must keep the original model     |
| Shortcuts     | Show cat, open settings, mirror, click-through and always-on-top | P0 launch | Only executes on Pressed; on change, the old version unbinds the old value first | Conflict detection and transaction rollback |
| Behavior shortcuts | Automatic assignment of motion/expression chords and user editing of chords | P0 launch | After a model loads, chords are auto-assigned in layers of primary + Shift/Alt with number/letter keys; the old version had no switch | Closed: stable behavior id and conflict policy (ADR-0041/0042); layering and capacity in `shared/config/contract.md` |
| Tray          | Hideable tray/menu-bar icon and dynamic status menu     | P0 launch     | Menu is grouped into settings, model window, check for updates and quit | Recovery entry after hiding the icon  |
| System        | Taskbar icon and tray/menu-bar icon shown or hidden separately | P0 launch | Settings page stores taskbar/tray visibility separately        | Recovery path when both entries are hidden |
| System        | Launch at login, single instance, normal restart/quit and structured logs | P0 launch | Provided by Tauri plugins in the old version                  | Native failure states and shutdown     |
| Permissions   | Windows administrator status prompt                     | P0 launch     | Prompts to exit when not administrator, but the old version had no in-place elevation | No elevation by default and input differences in high-privilege apps |
| Permissions   | macOS Input Monitoring status, request and re-guidance  | P0 launch     | The old version handled only Input Monitoring, with no Accessibility flow | Denial, revocation, restart and TCC differences |
| Settings      | Hides when the settings page closes; can be recalled from tray/shortcut/single instance | P0 launch | CloseRequested is intercepted and hidden                       | GPUI window rebuild and focus         |
| Settings      | On first launch, initializes configuration, models, window restore and system locale in order | P0 launch | UI waits for window restore before showing                     | Degraded page on partial failure       |
| Settings      | Faithful reproduction of the old Vue/Ant Design page structure and visuals | Not migrated | The old layout is only evidence of feature entry points        | GPUI uses a new design system          |
| Updates       | Automatic/manual check, progress, install later and restart after install | P0 launch | Automatic check interval is 24 hours                           | HTTPS, signature, channel and rollback |
| Updates       | HTTP endpoint, embedded request credentials and old updater payload | Not migrated | Old configuration allowed insecure transport and the frontend carried a fixed access key | New protocol allows only HTTPS and signatures |
| Appearance    | system/light/dark and the five existing languages       | P0 launch     | First language comes from system locale, falls back to English when unsupported | GPUI fonts, input methods and layout   |
| Errors        | Failures in models, updates, files and shortcuts have user-visible feedback | P0 launch | The old version mostly showed unclassified string toasts/dialogs | Stable error code, retry and details   |
| Diagnostics   | Copy redacted app/platform information, open log directory and feedback link | P0 launch | The About page already has copy, logs and external-link entries | Content and privacy boundary of the redacted diagnostics bundle |
| Configuration | Read, probe, import or alias old Tauri/Pinia configuration | Not migrated | Only read-only archaeology fixtures are kept                    | Configuration schema starts at v1       |
| Configuration | Restore old physical-pixel coordinates and old model ids verbatim | Not migrated | Old state has no stable display id, and BongoCat does not import old configuration | New state uses logical coordinates and its own ids |
| Platform      | Linux windows, input, tray, installers and old conditional branches | Not migrated | Linux is only a separate post-launch capability evaluation      | Does not enter Windows/macOS launch scope |

Mode addendum (2026-09-25): the mode shown on a model card comes from strongly typed configuration/build facts. Mver conversion records the selected section; presets record a value derived from the stable preset id; ordinary packages are determined before import staging commits from `left-keys`/`right-keys` and gamepad-specific key names; if it cannot be determined, the import is rejected outright. This Badge is display metadata and does not mean this phase changed runtime input bindings.

## Main source evidence

- Windows, menus, input, gamepad, models, settings, system integration and release configuration: the corresponding implementation on the remote [`pre-refactor-tauri`](https://github.com/ayangweb/BongoCat/tree/pre-refactor-tauri) branch.

These paths pin static facts from the baseline commit; later changes to historical source do not automatically change this matrix. Any scope change must be explicitly reviewed and update this file.

## Scope counts

| Priority    | Count | Explanation                                  |
| ----------- | ----: | -------------------------------------------- |
| P0 launch   |    40 | Forms the shippable Windows/macOS product loop |
| Not migrated |    8 | Historical implementation defects, old technical details, or explicitly excluded platform capabilities |

The counts exist to prevent silent scope growth or shrinkage during implementation; they must be updated whenever matrix rows are split or merged.

Revision (2026-09-28): the diagnostics row was raised from `P1 post-launch` to `P0 launch`: redacted diagnostics bundle export and the About page entry are both implemented, and the privacy boundary is fixed by ADR-0016's diagnostics export contract. The priority legend and counts table no longer keep a `P1 post-launch` tier; counts are P0 `40` / Not migrated `8`, total 48.

Revision (2026-09-25): ordinary-model mode determination changed from "explicitly not migrated" to a P0 launch loop: ModelStore determines mode before staging commits from `left-keys`/`right-keys` and gamepad-specific key names; if it cannot be determined, the import is rejected outright, and resource rules no longer silently create records without a mode. Counts were adjusted accordingly to P0 `39` / P1 `1` / Not migrated `8`, total 48.

Revision (2026-09-25): the tray menu and the model-window context menu now reuse one shared menu tree. The menu keeps settings, model-window show/hide (checked means hidden) / click-through / always-on-top / hover-hide, available check-for-updates, and quit; both entry points display the same items, state and actions. Source, version, restart and duplicate scale/opacity entries were removed from the native menu and are handled by About, the settings page and right-button drag respectively; see ADR-0068.

Revision (2026-09-19): the counts table was aligned to the real matrix row count (P0 `38` / P1 `1` / Not migrated `9`, total 48). The earlier table's `P0 34 / P1 4` did not match the matrix contents and **already existed before this change**: matrix rows were added and removed many times after baseline `44f44bc`, and the counts table was not updated. The `Not migrated` column had always been right, showing the table was always counted row by row rather than using another rule. The net priority impact of this change was one row only (behavior shortcuts `P1 post-launch` → `P0 launch`).

## Confirmed behavior risks

1. On Windows, releasing automatically through a timer after KeyDown cannot prove the real key state, and long-press semantics depend on the delay.
2. Pressed-key images are mutually exclusive per "hand directory", not an arbitrary stack of multiple keys; fixtures must keep that product semantics or change it explicitly.
3. Model deletion still removes the entry from the list when file deletion fails; the new implementation must not copy that wrong behavior.
4. Model mode is inferred from right-keys contents, a heuristic protocol that needs explicit verification and diagnostics.
5. Current window state saves physical coordinates; restoring across DPI/display changes needs a new specification.
6. Current update, model and input errors mostly propagate as strings; the new runtime needs stable error codes.
7. The old updater allowed HTTP endpoints and put fixed request credentials in frontend source; BongoCat must not copy this.
8. Old settings pages, Tauri plugin APIs and Pinia field names are not a compatibility surface; they are kept only as evidence of feature entry points.
