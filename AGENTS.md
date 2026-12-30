# BongoCat AI Working Agreement

Applies to the whole repository; before analysis, modification or verification, read this file and any `AGENTS.md` in deeper directories in full.

This file keeps only **long-lived constraints**. The sources of truth are divided as follows; when they conflict, point out the conflict and ask for confirmation instead of choosing yourself:

| Topic                                      | Source of truth                   |
| ------------------------------------------ | --------------------------------- |
| Target architecture                        | `docs/technical-design.md`        |
| Background and trade-offs of decisions    | `docs/adr/`                       |
| Dependency and tool checks                 | `deny.toml`, `tools/`, `justfile` |

## 1. Project facts

- Rust 2024 desktop application: GPUI settings UI + Product/Live2D runtime. Windows uses Raw Input, Win32 and D3D11; macOS uses CGEventTap, AppKit and Metal; shared schemas, resources and fixtures stay platform-neutral.
- Launch platforms are Windows 10 1903+ and macOS 12+; Linux is only evaluated after launch and does not block launch.
- Windows supports only `x86_64-pc-windows-msvc`; do not add i686 or `aarch64-pc-windows-msvc` builds, tests or installers; Windows on ARM uses x64 emulation.
- "Pure Rust" means all of the application's own code is Rust; the official Cubism Core platform binary is the only permitted vendor FFI exception, and business logic must not go into the SDK bridge.
- The Bundle ID is fixed as `com.ayangweb.bongo-cat`. Development and Production share data structures but use different storage roots; development builds must not read, write or lock production data.
- Do not introduce Tauri, WebView, Node.js, JavaScript or a second UI framework.

### 1.1 Single-repository plugin development and release

- This repository is the only source for the official plugins, plugin SDK, plugin packaging, signing tools and release workflows.
- `just dev`, `just dev-smoke` and `just plugin-tests` build the current host's artifacts directly from `plugins/` in this repository, and the workspace plugin packaging tool generates the development catalog.
- Plugins remain separate executable processes: they do not enter the application process and are not linked into the application binary; the application keeps only plugin protocol consumption, Plugin Center, installation and lifecycle, storage and overlay integration.
- Application Releases use `v*` tags and `releases/latest`; plugin Releases use `plugins-v*` tags and must be explicitly non-Latest. Plugin packages live in the corresponding immutable Release, and the production catalog always reads the signed `plugins.json` from the `plugin-catalog` branch.
- The plugin catalog, plugin signing keys and application update signing keys are independent of each other. The release order is fixed: build all platform plugins, verify packages and state, sign and verify the catalog, publish the non-Latest Release, re-download and verify, and finally update the `plugin-catalog` branch.
- Plugin versions and history are constrained by the Release assets in `plugins/release-state.json`. The first `plugins-v1.0.0` is built entirely from the current source; changing source without bumping the plugin version is not allowed, and immutable checks must not be relaxed.
- Plugin releases happen on `master`: update the plugin versions and the release dates in `plugins/CHANGELOG*.md` in order, give the commit the verbatim title `chore: release plugins-v<version>`, then create an annotated tag with the same name. The release commit contains only release metadata such as versions and revision dates; feature fixes must be committed separately first.
- Do not add plugin source or resources to the application bundle, and do not use the application update signing key for plugins. Without an explicit user request, do not commit, push, tag plugins, create plugin Releases or change signing configuration.

## 2. Task workflow

### 2.1 Implementation decision ladder (ADR-0030)

Take the first workable option in order: existing behavior already satisfies the need (YAGNI) → reuse an existing helper, contract, type or pattern in the repository → Rust standard library → operating-system native capability → dependency already installed in the workspace → researched mature third-party option → smallest amount of own code.

- Review third-party options under §6 for version, license, maintenance status, platform support, unsafe surface and replacement boundary.
- Reuse must not leak third-party types into the project's public API; do not reimplement existing general capabilities, and do not introduce unreliable or disproportionate dependencies.

### 2.2 Before starting

1. Check the current branch and `git status`, and preserve all user changes; run `git fetch` first to sync the upstream to the latest (see §10).
2. Identify the exit gates of the current task and the related ADRs; read the existing implementation and tests, and do not infer behavior from document titles. When user-visible behavior is involved, first apply §9.5 to decide whether this is an independent release change or continued refinement of an unreleased feature in the same PR.
3. Define the minimum delivery scope, platform scope and verification method; for cross-phase gates, complete the prerequisite spike first, otherwise report the blocker explicitly.

### 2.3 Implementation

1. Follow existing module boundaries and naming, and keep changes within the request and the current task; finish the smallest closed loop before expanding, and do not open several unverified subsystems at once.
2. Keep platform differences in platform adapters or `cfg` modules; do not spread them into runtime, model, config or UI.
3. For new dependencies, state purpose, maintenance status, license and replacement boundary.
4. Do not do unrelated refactoring or bulk formatting, do not overwrite uncommitted user changes, and do not touch unrelated lockfiles, generated files or asset metadata.

### 2.4 Before finishing

1. Run formatting, static checks, tests and platform smoke tests proportional to risk, per §9.
2. Recheck the normal, error, restart and shutdown paths, plus dependency direction, platform type leakage, `unsafe` scope and log privacy.
3. Claim completion only when the definition of done is fully met with evidence; when architecture, behavior protocol or exit conditions change, update the Technical Design and ADRs together.
4. The final report lists changes, verification commands and results, tests not run, known risks, the §9.5 CHANGELOG decision, local state the developer must delete manually per §3 (if any), and the next unfinished task. Documentation tasks do not need to claim that code tests were run.

## 3. Phases, versions and compatibility

Compatibility is judged by **whether a formal version has been released**, regardless of whether the code is already on `master`. The baseline is the latest formal version actually recorded in `CHANGELOG.md` and platform tags (such as `v2.3.1`): behavior and data present in that version and earlier count as "released", while `Unreleased` and everything after it count as "unreleased".

- **Released**: changing public behavior, protocol, configuration or data format of a released version must consider backward compatibility, handled per §3.2.
- **Unreleased**: unreleased features keep no compatibility logic even when already merged to `master`. Change or delete the original implementation directly; do not write migration branches, field aliases, serde default fallbacks, old-message compatibility, dual-path branches or "legacy data fallbacks" for historical implementations within the same version, and do not add "old → new" regression tests for them.
- **State the developer must handle manually during development** (local data, plugin packages, configuration, build artifacts, etc.): do not write compatibility code; state clearly in the final report "what to delete and why" so the developer can clean it up. When re-verifying install, uninstall or update flows, just delete local data and reinstall; no code needs special handling for these historical states.

### 3.1 Phase progression

- Advance one smallest closed loop at a time; a new capability gets an automated contract or ADR before implementation. ADR-0011 allows modules that have passed automated contracts and do not depend on missing external evidence to enter formal implementation first.
- Capabilities that have not passed their gates must not be claimed complete (Live2D, input reliability, dual-platform rendering, etc.); without written Cubism authorization, SDK distribution, real-device input/UI/GPU evidence, update signing, real Windows install/upgrade/uninstall and soak evidence, do not distribute installers containing restricted artifacts. OS code signing and notarization are not release gates.
- Do not batch-migrate historical features, do not pre-create empty crates for a tidy directory layout, and do not delete historical source or behavior comparisons without authorization.
- `config.json` and window state explicitly carry `schema_version: 1` and keep a single strict parse entry: anything other than 1 is explicitly rejected, never silently converted.
- Do not add compatibility, probing, field aliases, automatic import or directory fallbacks for the old Tauri/Pinia format, and do not write migration branches for intermediate development versions.
- Historical source is kept only on the protected remote branch `pre-refactor-tauri`, solely for behavior archaeology and model-compatibility reference, and is not reconnected to the working tree or dependency graph; the upstream reference implementation is [MMmmmoko/Bongo-Cat-Mver](https://github.com/MMmmmoko/Bongo-Cat-Mver), see `docs/migration/bongo-cat-mver-reference.md`. Conclusions must be proven by actual code, configuration or real-device behavior.

### 3.2 Configuration and data compatibility for released versions

Applies to configuration items, persisted data and state structures that §3 judges "released". Adding or modifying them requires that **existing data still reads and starts normally**. A new version must not make old data fail to read, fail to start or behave incorrectly because of configuration or data structure changes.

- New fields must be compatible with "old data has no such field": use `#[serde(default)]`, `Option<T>` or an equivalent default; **never** make a new field required, or old files fail to parse and fall into recovery or even fail to start.
- Before tightening value ranges or changing field semantics, enum members or ID generation rules, confirm old data is still valid; when truly incompatible, use a migration plan (ordered, idempotent, rollback on failure) with its own ADR, design, tests and release gate; do not directly corrupt existing data.
- After a structure change, update `Default`, `validate`, the generated JSON Schema (`just schema`), fixtures and manifests under `shared/config/`, and add a regression test for reading "old data → new code".
- The same principle applies to every persisted format: window state, logs, backups, model store and update manifest.
- The boundary is unchanged: non-1 `schema_version` is still explicitly rejected; ADR-0054's "latest valid backup → default configuration" is a fallback after a read failure, not a version migration.

## 4. Architecture boundaries

### 4.1 GPUI

- Handles only settings, model management, shortcuts, permissions, updates and diagnostics UI; does not drive the Live2D frame loop and does not use private GPUI renderer interfaces.
- `Entity` stores only temporary view state such as form drafts, selection and navigation; it does not hold pressed state, animation state, Cubism models or main-cat GPU resources.
- The UI requests runtime work through strongly typed commands and displays results from revisioned snapshots; executors do no blocking file, model-parsing or GPU work and hold no runtime write lock.

### 4.2 Runtime

- Runtime is the single source of truth for configuration, input, animation and current model state, with a single owner managing mutable business state.
- Command, InputEvent, RuntimeSnapshot and RenderSnapshot must be strongly typed; `set_value(path, any)`, weakly typed JSON business messages and string event protocols are forbidden.
- Time logic uses an injectable monotonic clock; wall-clock time must not drive animation or input delays.

### 4.3 Renderer and Overlay

- The main cat uses an independent native overlay (Windows D3D11, macOS Metal) and is not embedded in the GPUI renderer; the renderer consumes only immutable RenderSnapshot and does not read configuration, decide actions or access GPUI Entities.
- Overlay windows, GPU resources and frame sources must have explicit owners and destruction order.
- Shutdown order: block new frame ticks → stop input producers → confirm frame sources exit → stop runtime → flush configuration → stop audio and join → release renderer/GPU → destroy overlay → close GPUI.

### 4.4 Platform modules

- Shared business crates do not import Win32, Objective-C, GPUI or GPU handles; platform APIs are wrapped in `bongocat-platform` or explicit platform submodules, return stable project types and error codes, and never leak raw pointers or platform message structures.
- Main-thread affinity, COM apartments, run loops and callback lifetimes are documented as safety invariants on the wrapper.
- Do not compile Linux through cfg fallbacks, and `#[cfg(any(target_os = "macos", target_os = "windows"))]` and its reverse are forbidden; shared desktop code uses direct cfg, `test` or a single platform condition, enforced by `tools/tests/test_supported_platform_cfg.py`.

## 5. Input reliability

Issue #47's "stuck pressed after release" must be handled architecturally, not just by increasing animation timeouts.

- Key/button down/up, device connect/disconnect and commands go through reliable, ordered queues; overflow is observable, counted and triggers safe recovery, and edge events must never be silently dropped.
- Mouse movement and gamepad axes may be coalesced to the latest value, but must not block key/button releases; every pressed key must eventually be cleared by release, state reconciliation or Reset.
- Windows: Raw Input is the primary keyboard/mouse path; handle scan codes, E0/E1, left/right modifier keys and `RI_KEY_BREAK` correctly, reconcile the pressed set with `GetAsyncKeyState`; lock screen, sleep, device removal, input desktop changes and service restarts must Reset; low-level hooks are supplementary only and must not be the sole source of pressed state; regress PixPin `Ctrl+Alt+A`, Win+L, PrintScreen and UAC return.
- macOS: listen-only CGEventTap plus explicit TCC permission state; tap timeouts, disables, permission changes and session changes must be recoverable, and reconcile the pressed set with `CGEventSourceKeyState`; lock screen, sleep, fast user switching and tap rebuilds must Reset.

## 6. Cubism, FFI and dependencies

- Use the official Cubism Core platform binary and record version, source, hash, architecture and license; artifacts must come from the pinned baseline, and upgrading, replacing or adding them updates provenance, target ABI and model verification together.
- Raw bindings live only at the sys/wrapper boundary, and raw pointers must not leave safe wrappers; Rust owners guarantee the lifetime/destruction order of Moc, Model, buffers, textures and renderers; model switching uses prepare → validate → commit, and a failure keeps the current usable model.
- Model, motion, expression, physics, pose and mask behavior is verified by fixtures; do not claim Cubism compatibility is complete before the three preset model spikes pass, and do not add a long-lived non-Rust business bridge to bypass the go/no-go. Maintainers have authorized committing the pinned Cubism Core, headers, generated bindings and three preset models to `vendor/` and `resources/`; before public release, attribution, the redistribution list and final compliance review are still required.
- Business crates use `#![forbid(unsafe_code)]` by default; `unsafe` is allowed only at platform API, GPU and Cubism boundaries; state the caller's safety invariants before every non-trivial block, prefer small RAII wrappers, do not propagate raw handles/pointers or manual destruction; do not bypass the thread model with `unsafe impl Send/Sync`; FFI callbacks must not block and must not panic across FFI.
- crates.io dependencies are pinned exactly by default. Before adding or upgrading, check the latest non-yanked stable version with `cargo info <crate>` or the crates.io API, and do not deliberately choose an older version just to change less API; if the latest version does not support the established toolchain, target, license or safety boundary, record the blocking version, reason, upstream owner and unblock condition in the relevant Phase document, not only in a code comment.
- After modifying a manifest, run `cargo update` for the whole workspace to sync `Cargo.lock`; older versions kept due to upstream constraints must be explainable via `cargo tree --invert`. `version = "*"` and git dependencies without a pinned revision are forbidden.
- Do not depend on Zed application internal crates or private GPUI renderer interfaces; dependency audit covers only the formal workspace and offline tools, and historical Tauri workspace dependencies are not introduced. For system capabilities, first look for a mature crate that meets the boundary, then consider basic bindings such as `windows-rs` and `objc2`; third-party events, errors, configurations and platform types must not enter the project's public API.
- Do not write comments in `Cargo.toml`. Rationale, trade-offs, license judgments and pitfalls belong in ADRs or code comments; dependency files keep only the declarations themselves, and when truly necessary point to the relevant ADR number rather than explaining in place.
- When removing a feature, also remove its leftover unused dependencies and zero-call public methods, without hiding them behind comments or `#[allow]`; unused dependencies are not something `cargo clippy -D warnings` finds, so confirm with a repository-wide reference search before deleting.

### 6.1 Gamepad backend (`ayangweb/gilrs`)

- Fixes to the gamepad driver, mapping and backend lifecycle are **pushed directly to that fork's `master`** (auditable commits, linear history, `--ff-only` integration), and `bongocat-platform` keeps only strongly typed adapters; do not use `[patch]` or path dependencies to keep modifying third-party code in this repository long term. Temporary clones go inside the project directory (`~/Downloads` is protected by macOS TCC and non-interactive shells usually cannot enter it) and are deleted after verification.
- The pinned commit is defined by `Cargo.toml` and ADR-0066. Definition of done: pushed upstream, re-pinned exactly in this repository, `Cargo.lock` synced, `cargo deny check sources` passing, and re-testing **idle CPU** and control-path latency (whether `reset` ack and `shutdown` join still fit the existing timeout budget). Seeing events arrive is not enough.
- Evaluating a gamepad change must include an idle CPU re-test: the macOS IOHID worker once passed a null mode to `CFRunLoopRunInMode`, so CoreFoundation returned immediately without waiting and the idle backend occupied one CPU core; the regression test is `gilrs-core`'s `idle_backend_does_not_spin`.
- After updating the pinned commit, verify that `cargo tree --target x86_64-pc-windows-msvc -p bongocat-platform` shows only the single `windows` version from `Cargo.lock`; if necessary point `gilrs-core`'s dependency back to that version in the lock, and confirm with `cargo metadata --locked` that the lock needs no re-resolution.
## 7. Configuration, file safety and updates

- Configuration accepts only the current complete v1; JSON keys use `snake_case` and current product-domain names; evolution rules for released fields are in §3.2.
- Build artifacts carry a fixed Development/Production environment and the runtime cannot switch it; configuration, state, models, backups, logs, locks, single-instance naming and update channels are all isolated by environment.
- Writes use a temporary file in the same directory, flush and atomic replacement; on failure keep the original file and backup.
- When `config.json` is corrupted, follow "latest valid backup → default configuration"; with no backup, write and use the default configuration. Do not add a recovery window, recovery prompt, restore command, operational gate or "restart required" flow (ADR-0054); non-v1 still goes through the strict version entry.
- Model import prevents path traversal, symlink escape, absolute-path injection, zip bombs and silent overwrites; file-picker results are revalidated on the Rust side.
- Updates allow only HTTPS, verify version, target, arch and signature, and roll back on failure. Independent hash verification has no implementation today, and `update_checksum_mismatch` has no production path; restoring it requires a new ADR, and until then it must not be claimed as satisfied.
- Logs must not record real key sequences, the clipboard, user file contents or keys; logs and backups must have bounds on size, count and retention period.

## 8. GPUI Kit UI

The settings UI's only direct GPUI dependency is the crates.io `gpui-kit`, with the exact version defined by `Cargo.toml`; do not directly declare `gpui`, `gpui_platform`, `gpui-component` or a separate assets crate, and do not mix in a GPUI git source. Before development, consult [gpui-kit](https://github.com/longbridge/gpui-kit), the [component docs](https://gpui-kit.com/docs/components) and [docs.rs](https://docs.rs/gpui-kit/); do not rely on memory or guess APIs.

- Types are exported from the `gpui_kit` root; platform, components and assets use `gpui_kit::platform`, `gpui_kit::component` and `gpui_kit::assets` respectively; keep a thin wrapper only for special business behavior or when no equivalent primitive exists.
- Call `gpui_kit::init(cx)` before creating components; use `gpui_kit::component::Root` for the window root view; handle system appearance changes with `Theme::sync_system_appearance(Some(window), cx)`.
- Use `gpui_kit::component::notification::Notification` for brief feedback, fixed at the bottom-right with `Theme::global_mut(cx).notification.placement = Anchor::BottomRight`; `Root` already mounts the dialog, sheet and notification layers, so business root views must not render them again. Notifications must carry actionable context (for example, a shortcut conflict names the actual chord) and must not be replaced by temporary in-page error text.
- **All error messages reuse the existing global notification component**: publish `NotificationType::Error` through `Window::push_notification`; loading, installation, uninstallation, update, configuration, preview and background-run failures are no exception. In-page error bars, error placeholder text, custom error components or separate toasts/banners are forbidden; plugins themselves must not pass off ordinary `UiNode::Text` as an error message either, and must report typed errors for the host to notify. Normal loading, empty, paused states and a control's existing input constraints are not error messages.
- Error copy must be localized and name the source, operation and related object; plugin errors must say "plugin" and the plugin's name, and must not merely say "failed to load" or directly show internal errors, paths or protocol diagnostics. A polling failure notifies once per fault; after recovery, a later failure may notify again; explicit retries use a stable notification ID to replace the old message, batch operations merge failed items, and repeated spam or silently swallowed errors are forbidden.
- Read semantic colors through `ActiveTheme::theme()`; do not hard-code colors, font sizes, spacing, corner radii or control heights again; without an explicit product requirement, use component defaults and `Theme`.
- Common components: `Button::new(id).label(label)`, `Switch::new(id).checked(bool)`, `Checkbox::new(id).checked(bool)`, `Radio::new(id)`, `InputState::new(window, cx)` + `Input::new(&state)`, `NumberInput::new(&state)`, `Select`, `Slider`, `TabBar`, `Separator::horizontal()`, `Badge::new()`, `Progress`, `Icon`, `Tooltip`, `Dialog`, `Menu`.
- `Input`/`NumberInput` bind an `Entity<InputState>` and subscribe to `InputEvent` and `NumberInputEvent` respectively; ranges, steps and final validation come from the business schema, and component events must not bypass typed commands. Do not add error codes or localization copy for conditions the component already limits at its own input boundary.
- After migrating a component, delete unused direct GPUI dependencies, custom drawing and module exports, and record the migrated components, remaining special controls and official documentation basis in the relevant ADR.
- Visual-first contract (ADR-0054): do not maintain a screen-reader/AccessKit tree, accessibility bridge, hidden labels/actions or copy that exists only for assistive technology, and do not add a direct AccessKit dependency.
- The settings UI is quiet, compact and suited to repeated operation; icons express common tools and provide visible tooltips; controls cover hover, active, focus, disabled, loading and error; Development, Production and smoke use the same visible composition, and smoke changes only the driving method.
- Support light, dark and system themes and the existing localized languages; copy follows `docs/localization-copy-conventions.md` (an ellipsis is always a single `…`, enforced by `tools/validate-locales.py`).
- At 800x600, Windows 125/150/200% and macOS Retina, there must be no overlap, clipping or layout jump; pages must have real loading, empty, error, cancel and retry states, and must not fake completion with static placeholders.

## 9. Testing, building and documentation

### 9.1 Default verification

```text
just check          # fmt + clippy (all target/feature combinations) + workspace tests + release check
just test           # workspace tests only
```

`just check` covers `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` (`bongocat-app` runs separately per feature group), `cargo test --locked --workspace` and `cargo check --locked --workspace --release`. Platform features must run smoke tests on the matching platform (`just dev-smoke`, `just preview`, etc.); do not infer Windows Raw Input/D3D11 from a macOS build, nor infer macOS CGEventTap/Metal in reverse; tests that cannot run must state the reason and residual risk in the final report.

### 9.2 Building and packaging

`just` is the only build entry point, and the `build` recipe only forwards arguments to `crates/bongocat-packaging`; that crate is the single source of truth for product building, packaging and release.

```text
just build                                              # Production, host target, all artifacts
just build --target x86_64-apple-darwin                 # specific target
just build --environment development --formats app      # only the Development .app
just manifest target/package target/package/*.json      # merge per-target manifest fragments
just release-notes release-notes.md                    # compose release notes from both changelogs
just keygen ~/.bongocat/release.key                    # generate an update signing key pair once
just version                                            # single source of the product version
just schema                                             # generate the current JSON Schema from Rust types
```

- Do not reimplement platform decisions, directory copying, `Info.plist` injection, `.app`/`.dmg`/NSIS assembly or version parsing in the `Justfile`, CI or documentation; do not reintroduce `scripts/` or hand-maintained `.nsi` files.
- The version comes only from `[workspace.package].version`; platforms and artifact sets are declared by `crates/bongocat-packaging` and kept consistent with `tools/tests/test_packaging_contract.py`, `deny.toml` and `bongocat-update::UpdateTargetTriple`.
- Update payload assembly and signing belong to that crate; `SIGNING_PRIVATE_KEY` and `SIGNING_PRIVATE_KEY_PASSWORD` are the only injection points; when unset, signing is skipped, and the release workflow asserts that release builds are signed. Signing must be the last step; after signing, do not rename, recompress or strip; private keys must not enter source, artifacts or logs. Application and plugin public keys use `release-trust/app.pub` and `release-trust/plugin.pub` as versioned sources of truth, embedded as corresponding constants at compile time, and must not be read from configurable paths at runtime.
- Each `just build` writes only the current target's fragment (`<os>-<arch>.json`), and runtime requests only the shared `latest.json`; multi-target releases must run `just manifest` first; do not assemble manifest JSON in CI or scripts.
- For details and exit conditions see ADR-0033, ADR-0034 and `docs/update-signing-guide.md`.

### 9.3 Invariants and definition of done

- Stress tests report zero lost key/button edges; any pressed state is eventually cleared by release, reconcile or reset.
- The renderer does not block runtime, and mouse movement does not block release edges.
- A failed model load/switch does not break the current usable model; a configuration write or corruption recovery does not lose the usable configuration or user models of the current environment.
- Exit does not rely on force-kill; all workers join within their timeouts; an 8-hour soak shows no continuous memory, GPU, handle, thread or log growth.
- A scaffold is not a finished feature; compiling is not platform behavior complete; one model passing is not model compatibility complete; adding a timeout is not fixing issue #47; unverified update signing, permissions and rollback are not releasable. OS code signing and notarization are not release gates.

### 9.4 Documentation and acceptance

- Architecture decisions, constraint changes and go/no-go results are written to `docs/adr/`; benchmarks to `docs/benchmark/`; historical archaeology to `docs/migration/`.
- The Technical Design describes only the current target architecture: no historical routes, candidate comparisons or abandoned designs, and no re-inclusion of old configuration compatibility into product scope.
- Root user/contributor documentation is maintained in both English and Vietnamese: `README.md` / `README.vi-VN.md`, `CONTRIBUTING.md` / `CONTRIBUTING.vi-VN.md`, `CHANGELOG.md` / `CHANGELOG.vi-VN.md`; English files carry no language suffix, and editing one requires syncing the other.
- Public documentation explains only product behavior, user flows and necessary operations, and does not show internal codenames, migration narratives or unnecessary source filenames; development background lives in `AGENTS.md`, the Technical Design and ADRs, and public docs keep only the protected `pre-refactor-tauri` branch link. `CHANGELOG` is a user-facing release notice, not a development log; entry granularity and timing follow §9.5, and necessary replacement, migration, rewrite, default-behavior changes and upgrade notices are merged into the same PR summary entry.
- Repository-owned filenames and user documentation do not use names from the history-rewrite phase or synonymous internal qualifiers; the word `native` in ordinary copy is used only for operating-system native capabilities or the official Cubism Native product name; existing Rust types and API boundaries are not renamed as a side effect of documentation cleanup.
- Acceptance items in related ADRs are marked complete only after the definition of done is fully satisfied; partial completion states the status and remaining work, keeping dependencies and exit conditions.
- For the changelog section vocabulary, version headings and release commit rules see `docs/changelog-conventions.md`; when there is no matching next version heading, always write `Unreleased`, and do not create a version heading yourself.

### 9.5 CHANGELOG: at most one entry per PR

- **Treat the whole PR's final delivery as the unit, with at most one summary per language**, not one per commit, per conversation round, per sub-feature or per fix. With no PR yet, judge the feature branch as one pending PR; English and Vietnamese are translations of the same entry and do not count as two. Do not split one PR into multiple sections such as "Features / Interface / Bug Fixes" to record it repeatedly.
- **When to add:** only when an independent PR delivers a user-visible feature or changes released-version behavior, check the two changelogs together after the smallest closed loop is complete and before commit/push; when a record is needed, summarize the final result in one short entry. Pure internal refactors, tests, CI, formatting, comments, documentation, builds, dependency changes and unimplemented work are not written.
- **When not to change:** additions to an unreleased feature within the same PR, debugging, defect fixes, layout adjustments, copy polish, tests and review changes are all part of that feature's development and do not add entries or append details to an existing summary. Do not write a changelog entry just because the current round is "user-visible"; first confirm it is already covered by that PR's feature summary.
- **When to edit only the original entry:** only when the PR's existing summary is no longer accurate, or misses the core delivery or necessary upgrade notice, rewrite the same entry in place without adding a second entry or sub-list. Implementation process, fix details, test evidence and limitations go in the PR body, ADR or task report. Necessary upgrade-risk reminders stay in the same entry and are not omitted because of the "one entry" rule.
- **Review scope:** first read the whole diff of the PR against the target branch (default target `origin/master` when there is no PR), then include local uncommitted changes, and identify the PR's existing entries. Do not look only at `git log @{u}..HEAD`: entries already pushed to the feature branch still belong to the same PR, and a later commit does not justify another entry.
- **Recheck before delivery:** this PR contributes zero or one entry to each changelog, with matching content in the single most fitting section; when duplicated, merge and remove the resulting empty section. Do not change other PRs' entries or released-version history. The final report explicitly states "added one / rewrote the existing entry / skipped" and the reason.

## 10. Git and delivery

- Without an explicit user request, do not commit, push, open a PR, release or tag.
- The main branch is `master` (as defined by `origin/HEAD`). Except for release versions in §10.2, direct commits on `master` are forbidden; create a semantic branch `<type>/<short-topic>` for the actual change (such as `feat/settings-window`, `fix/input-release`, `docs/phase-0-plan`) and commit there; when already on another branch, follow the user's instruction, and ask first if none is given. Without being asked, do not create, delete, rename or switch branches, and do not reset, checkout, overwrite or format unrelated files.
- Commit messages must be based on the actual staged diff and follow Conventional Commits: `<type>: <summary>`, using `<type>(<scope>): <summary>` only when a scope has clear distinguishing value. Types are `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`; do not use `update`, `changes` or `misc`; summaries use a concise English imperative sentence without a final period, preferably at most 72 characters; incompatible changes add `!` and write `BREAKING CHANGE:` in the body. Check the staged diff before committing and exclude unstaged or unrelated changes.
- **The push order is fixed as "pull upstream first → resolve conflicts → verify → commit → push".** Run `git fetch` (and `git pull --ff-only` when needed) before writing code, and work on top of the latest upstream; if new remote commits appear before committing, merge the upstream changes and resolve conflicts before committing, and never leave merge commits such as `Merge remote-tracking branch 'origin/master' into <branch>`. After merging, rerun full verification on the final tree; do not reuse conclusions from before the merge.
- Resolve conflicts one by one by actual semantics; do not overwrite the other side's substantive changes with `checkout --ours/--theirs`, and confirm after resolving that the task's changes remain. If tests fail after merging, first determine whether this change introduced the failure (rerun it alone on a pure upstream commit); do not fix upstream's own failures on its behalf, report them truthfully and let the user decide.
- Before pushing, check the whole PR's CHANGELOG per §9.5, not just the commits about to be pushed; when the same PR already has an accurate summary and this is continued refinement, do not edit it. When an edit is needed, sync both changelogs, follow the existing section and copy style, commit first and then push, and write the decision into the final report.

### 10.1 Pushing code and PRs

When the user explicitly asks to **"push the code"**, the fixed order is: fetch → merge upstream → full verification → commit → push → **create a PR** → **switch back to the main branch**.

- When this repository is the main project (`ayangweb/BongoCat`) and not a fork, after pushing to a feature branch you **must** continue to create the corresponding Pull Request; do not stop after the push.
- When developing on a fork, follow the normal fork/upstream collaboration flow: push to the fork and open a PR to upstream; do not create a PR in this repository.
- After the push and PR creation are complete, `git switch` back to the main branch (default `master`), and do not leave the working tree on the development branch.
- The PR title follows the same Conventional Commits title, and the body explains the change, verification results, tests not run and known risks.
- Without an explicit request, do not tag or release.

### 10.2 Release versions

When the user explicitly asks to **"release a version"** (for example "release 2.2.0"), do it directly on `master` without creating a branch or PR, in the fixed order: fetch and confirm `master` matches upstream → change `[workspace.package].version` and run `cargo update --workspace` to sync `Cargo.lock` → change `## Unreleased` in both changelogs to `## <version> - <date>` → verify locally with `just release-notes` and `python3 -m unittest tools.tests.test_release_changelog_contract` → commit `chore: release v<version>` on `master` → create the annotated tag `v<version>` → run `git push origin master` and `git push origin v<version>` to trigger the release pipeline.

- The release commit contains only version-related changes such as the version number, `Cargo.lock` and changelog headings; feature changes must not be mixed in; see `docs/changelog-conventions.md` §3 for title and tag rules.
