# ADR-0020: GPUI Kit as the single dependency entry point

Status: Accepted (2026-09-04)

> Later revision (2026-09-24): ADR-0054 retired the project's own settings semantic bridge. Upstream has merged `SettingGroup::variant()`, but a crates.io release containing that capability and `Popover::arrow()` has not been published yet; the project currently depends directly on upstream's pinned revision `500852f449c05dc01920ec82f3ae2656a61d0387`, and no longer uses `[patch.crates-io]` or a maintainer fork. Once the matching release is published, return to a plain registry exact pin.

> Later revision (2026-09-28): upstream has published `gpui-kit v0.7.0`, and that release contains both
> `SettingGroup::variant()` and `Popover::arrow()`. Under the conditions set out in the previous note
> and in ADR-0056, the direct dependency returns to a crates.io exact pin `=0.7.0`; the
> `longbridge/gpui-kit` git source and its matching `deny.toml` allowance are removed as well. GPUI
> dependencies move up to `gpui-pre 0.3.7`.
>
> Later revision (2026-10-06): upgraded to the crates.io exact pin `=0.7.1`, and GPUI dependencies
> move up to `gpui-pre 0.3.8`. The project still depends on only one registry version, so this ADR's
> replacement boundary does not change.
>
> Later revision (2026-10-12): upgraded to the crates.io exact pin `=0.7.3`, and GPUI dependencies
> move up to `gpui-pre 0.3.9` (Zed snapshot `93d745668805029476e6d7fbb19652116fed51de`). The project
> still depends on only one registry version, so this ADR's replacement boundary does not change.

## Context

ADR-0019 composed Zed's git-source `gpui`, `gpui_platform`, and the GPUI Component development build
and assets directly. The application had to ensure by hand that types from the four sources agreed,
and the manifest, import, and upgrade boundaries were scattered. GPUI Kit then published `0.6.0` on
crates.io, offering one entry point for GPUI, platform, base, component, and assets.

## Decision

- The workspace depends directly only on `gpui-kit`, currently the crates.io exact pin `=0.7.3`, and
  commits the `Cargo.lock` produced by a full `cargo update`. It no longer declares `gpui`,
  `gpui_platform`, `gpui-component`, or a separate assets crate, and does not mix GPUI from other git
  sources.
- Code uses GPUI types from the `gpui_kit` root, and the corresponding layers from
  `gpui_kit::platform`, `gpui_kit::component`, and `gpui_kit::assets`; component initialisation calls
  `gpui_kit::init` everywhere.
- The currently pinned `gpui-kit` uses the Apache-2.0 licence. Its GPUI dependency is delivered
  through the crates.io `gpui-pre` sync packages; the current lockfile resolves to `0.3.9` (since
  v0.7.3, `gpui-kit` pins that family exactly at `=0.3.9`; `gpui-pre-reqwest` is still `0.12.15`),
  and the package metadata names Zed `gpui 0.2.2` revision `93d745668805029476e6d7fbb19652116fed51de`.
  The project therefore no longer overrides GPUI directly, but also does not misrecord that transitive
  package as the crates.io package name `gpui = 0.2.2`.
- 2026-09-19: `gpui-kit` is upgraded from `=0.6.1` to `=0.6.4` (the latest stable release of the
  v0.6.2 feature release and the v0.6.4 patch; no breaking API changes). The upgrade stays within
  `bongocat-ui` and `bongocat-app` and does not change this ADR's replacement boundary.
- 2026-09-22: `gpui-kit` is upgraded from `=0.6.4` to `=0.6.6` (the latest non-yanked stable release
  on crates.io; v0.6.5/v0.6.6 are patches: masked labels skip highlighting, and `gpui-pre` becomes an
  exact pin `=0.3.6`; no breaking API changes). Apart from `gpui-kit` itself, the lockfile's
  gpui-base/gpui-component/gpui-kit-assets `0.6.6` and `gpui-pre 0.3.6` (Zed snapshot
  `bcf6582ce3500df93a8a39366640173e6786cea6`, `zed-version` still `0.2.2`) had already been resolved
  by an earlier full `cargo update`, so this change has no diff there; v0.6.6's `=0.3.6` constraint
  matches the existing resolution. The upgrade stays within `bongocat-ui` and `bongocat-app` and does
  not change this ADR's replacement boundary.
- 2026-09-24: `cargo search gpui-kit --limit 1` and `cargo info gpui-kit` still report crates.io's
  latest stable release as `0.6.6`, but that release does not contain the upstream
  `SettingGroup::variant()` and `Popover::arrow()` merged later. The package metadata at upstream
  merge commit `500852f449c05dc01920ec82f3ae2656a61d0387` still says `0.6.5`, so this repository pins
  that exact full commit. In the lockfile, `gpui-kit`, `gpui-component`, `gpui-base`,
  `gpui-component-macros`, and `gpui-kit-assets` all share the same git source, while `gpui-pre`
  remains crates.io `0.3.6`.
- At the same revision, `Root` automatically mounts the dialog, sheet, and notification layers; the
  business root view drops the old `Root::render_*_layer` calls. `PopConfirm` forwards
  `Popover::arrow(bool)`, and model deletion confirmation enables an anchor-aligned arrow. Once the
  corresponding upstream release is published, this temporary git-source decision lapses
  automatically and the project returns to a crates.io exact pin.
- 2026-09-28: `gpui-kit v0.7.0` is published with both APIs above and `Root`'s automatic mounting
  behaviour, so the project returns to the crates.io exact pin `=0.7.0` and deletes the
  `longbridge/gpui-kit` git source and its `deny.toml` allowance. The five suite packages resolve
  uniformly to `0.7.0` in the lockfile, and the GPUI sync packages move to `gpui-pre 0.3.7` (v0.7.0
  pins that family exactly at `=0.3.7`). The project does not use the breaking changes named in the
  release notes — Chart/Plot, DatePicker/TimeField, Table, TextView headings, or the form/table/overlay
  primitive migration surface — so the source has zero changes; `Root` and `WindowExt` are still used
  directly by the business window entry point.
- 2026-10-06: `gpui-kit` is upgraded from `=0.7.0` to `=0.7.1` (crates.io's latest non-yanked stable
  release). The five suite packages move to `0.7.1`, and the GPUI sync packages move to `gpui-pre
  0.3.8` (v0.7.1 pins that family exactly at `=0.3.8`; this version includes continuation-indent API
  adaptation while preserving existing line-break behaviour). The two behaviour changes in the release
  notes — chart first-draw animation enabled by default, and Questionnaire confirming on single select
  — affect only components the project does not use; the new speech/ColorSelect and
  `RenderedText::source` are additive APIs as well. Fixes for IME candidate-window positioning,
  single-line clipping in inputs, disabled Radio, keyboard highlighting in menus, and CJK punctuation
  line breaking land on components the settings UI actually uses, so the source has zero changes. The
  workspace-wide `cargo update` also moves `rust-i18n-macro`/`rust-i18n-support` to 4.2.4, which no
  longer matched the `rust-i18n` runtime that `gpui-component` needs to expand `t!`, so the direct pin
  is raised from `=4.2.2` to `=4.2.4` (ADR-0012).
- 2026-10-12: `gpui-kit` is upgraded from `=0.7.1` to `=0.7.3` (crates.io's latest stable release;
  upstream's release notes state that v0.7.3 supersedes v0.7.2 and contains all of its changes). The
  five suite packages move to `0.7.3`, and the GPUI sync package family moves to `gpui-pre 0.3.9`
  (v0.7.3 pins that family exactly at `=0.3.9`). The lockfile consequently removes transitive
  dependencies that `gpui-pre` no longer needs — the `tracing-subscriber`/`sval`/`value-bag` family,
  `bindgen`/`clang-sys`/`cexpr`/`prettyplease`, `bzip2` and `libbz2-rs-sys`, `cgl`, `core-graphics2`,
  `core-video`, `io-surface`, `objc2-core-media`, `objc2-screen-capture-kit`,
  `async-compression`/`compression-*` — and adds the optional backend family `gpui-fast 0.1.7` and
  `similar` (needed by the `Diff` component) introduced in v0.7.3. `libbz2-rs-sys` is no longer in the
  dependency graph, so its `bzip2-1.0.6` exception in `deny.toml` is deleted as well (`cargo deny`
  reports it as an unmatched licence exception).
- v0.7.3's two behaviour changes land on components the project actually uses: `TextView` computes
  heading sizes from the inherited font size by default (0.7.1 used an absolute rem ladder relative to
  hard-coded `px(14.)`, so when the update window rendered the changelog with `.text_xs()`, its second
  level heading reached 21px), and paragraph spacing tightens from `1rem` to `0.75rem`; the settings
  list's horizontal padding moves inside list rows, so the focus ring is no longer clipped by the list.
  Both are visual changes and do not touch API migrations for project code — Dialog entrance
  animation, `TooltipDefaults`, DataTable `header_row_height`, Editor completion,
  `InputState::add_selection`, and the rest are unused by the project or purely additive, so the
  source has zero changes.
- `gpui-fast` is an optional feature added in v0.7.3. Enabling it replaces the whole GPUI
  implementation from `gpui-pre` with the wgpu-backed `gpui-fast`. This ADR does not enable it: a
  backend swap requires its own ADR, real-hardware evidence on both platforms, and regression checks
  for the settings window, IME, scaling, and window recreation; it must not arrive as a side effect of
  a dependency upgrade.
- GPUI Kit's default component/assets features cover the current settings window exactly. Optional
  features such as tree-sitter, decimal, inspector, and test-support are not enabled. Its native
  facade also brings in matching HTTP client and TLS transitive dependencies; none of those
  dependencies may enter BongoCat's business APIs.
- At the time, the project kept its AccessKit bridge, typed command/snapshot boundaries, and separate
  overlay boundary; `Application::new_inaccessible` is constructed through `gpui_kit::platform`.
  After ADR-0054 the project bridge is retired, and `new_inaccessible` remains only as a compatibility
  choice for disabling the GPUI adapter; it no longer forms BongoCat's accessibility contract.
- The replacement boundary is limited to the window entry points in `bongocat-ui` and `bongocat-app`.
  If upstream stops maintaining the library, changes its licence, or becomes incompatible with the
  GPUI version, only that UI boundary is replaced; GPUI Kit types do not spread into runtime, config,
  model, or renderer.

## Consequences

The manifest and Rust imports have a single version entry point, so the application and components
cannot resolve to two sets of GPUI types. As of 2026-09-28 the source is back on a crates.io exact pin,
the lockfile records registry checksums, and `deny.toml` no longer allows a GPUI Kit git repository.
The cost is that GPUI Kit manages the whole transitive version set as one unit, so an upgrade must be
a separate change that reruns the two-platform build, settings window, IME, accessibility, scaling,
window recreation, and shutdown smoke checks; after ADR-0054, "accessibility smoke" is no longer a
completion condition for the project's own UI. This ADR does not mark UI TODOs complete while they
still lack real-hardware evidence.
