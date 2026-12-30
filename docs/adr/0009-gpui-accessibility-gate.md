# ADR-0009: GPUI Accessibility Gate

Status: Proposed; historical release/UI-completion gate, the project-owned AccessKit part
is superseded by ADR-0054
Date: 2026-08-28

> Later revision (2026-09-23): ADR-0054 makes the settings UI visual-first. The
> project-owned AccessKit tree/native bridge/action is no longer a UI completion or
> release gate; `gpui-kit` transitive semantics may remain, but they are not BongoCat's
> semantic contract.

## Context

The settings UI must expose recognizable labels, values, roles, errors and progress to the
macOS accessibility API. The manual smoke of `spikes/gpui-settings/` on macOS 26.5.2 can
identify the application, standard windows, title bar buttons and menus, but cannot
identify GPUI-drawn `Appearance`, `Theme`, model name input fields or `Refresh` controls.
Visible screenshots cannot replace accessibility tree evidence.

GPUI 0.2.2's public source and feature list provide no general accessibility API for
role/label/value on ordinary elements. Directly depending on private Zed UI crates,
modifying GPUI's private renderer, or faking the whole form with hidden native controls
would break the frozen dependency and UI boundaries.

## Decision

GPUI remains the current preferred settings UI, but stays provisional until the
accessibility gate passes:

- The formal UI crate and minimal product window are allowed, but no complete, releasable
  settings interface is implemented or claimed before the gate passes;
- Do not introduce GPUI private APIs, unmaintained forks or hidden-control workarounds;
- Use GPUI's public raw window handle to install the project-owned AccessKit semantic
  tree; macOS/Windows adapters are responsible only for system protocols, and the UI crate
  maintains the semantic snapshot;
- Accessibility actions must return to the GPUI main thread through bounded strongly typed
  channels; platform callbacks must not modify Entity or runtime directly;
- Visible controls and semantic nodes use the same UI state and must cover role,
  label/title, value, focus, selected, loading/error and supported actions;
- Only if GPUI still cannot provide basic semantics, start an Iced replacement spike.
  Iced is only a fallback for this gate and does not enter the product alongside GPUI.

As of this ADR's date, Iced 0.14.0's public crate features/source also show no general
accessibility API that directly satisfies role/label/value, so it is a candidate pending
verification, not a current go conclusion. Changing the UI framework's name does not by
itself mean the problem is solved.

## Gate

The following conditions are the historical acceptance definition before ADR-0054. Only
after they pass could this ADR be marked Accepted; the current completion and release gate
for the "project-owned AccessKit tree" has been retired by ADR-0054. At the time, the
requirements were:

1. The selected version's public API can provide stable role, label, value, error and
   progress nodes for the settings form;
2. The macOS AX tree can read theme selection, model name input, Refresh, error and
   loading states;
3. Windows UI Automation can read equivalent semantics;
4. Keyboard navigation, real IME, clipboard, scaling and window recreation regressions
   still pass;
5. The solution does not depend on private crates, unreviewed patches or platform-specific
   copies of business state.

If the above historical conditions still are not met before the full settings UI is
implemented, form an explicit `NO-GO` or `GO WITH CONDITIONS` decision and assign a
separate owner, deadline phase and fallback conditions for Iced or another follow-up
option. ADR-0011 allows other formal product modules to continue development. After
ADR-0054, the project-owned AX tree part no longer blocks the current visual-first UI.

## Evidence

- The GPUI version is pinned to crates.io `0.2.2`, see `spikes/gpui-settings/Cargo.toml`;
- On macOS the local machine read 8 project semantic nodes through the AppKit AX API and
  sent the Dark radio action back to GPUI through `accessibilityPerformPress`;
- Push run `33255204781`, job `99107586036` on commit `fd9ad85` used an out-of-process UI
  Automation client to read equivalent nodes and verified the Dark radio's
  selected/action loop through `SelectionItem.Select`;
- The 2026-08-30 macOS `.app` smoke read Reset's help text and verified that opening the
  confirmation dialog exposes only the modal `AlertDialog` subtree, initial Cancel focus,
  keyboard dismissal and semantic tree recovery; push run `33273470907`, job `99156013603`
  on commit `45b8dba` passed the Windows UI Automation dialog gate with the same
  implementation;
- The macOS `.app` delayed runtime probe observed `Runtime Ready · revision 1` ->
  `runtime probe failed` -> `Runtime Ready · revision 2` through AX value/invalid states;
  push run `33291750411`, job `99204478369` on commit `21ee8aa` and pull request run
  `33291751558`, job `99204481348` read loading, injected error, retry and revision 2
  recovery in sequence through Windows UI Automation. The runner-hosted UIA client does not
  provide the `AriaPropertiesProperty` property, so AccessKit's `busy=true` projection
  still cannot be verified from it; VoiceOver/Narrator operation and speech remain
  unverified;
- The dual-platform settings spike entered GPUI's platform event chain with native
  synthesized mouse-move and verified the Reset hitbox, 500ms tooltip delay/build and
  hover exit; physical pointer and VoiceOver/Narrator tooltip speech remain unverified;
- The Iced candidate version and feature list were obtained with `cargo info
  iced@0.14.0 --verbose`; source search found no general accessibility surface.
