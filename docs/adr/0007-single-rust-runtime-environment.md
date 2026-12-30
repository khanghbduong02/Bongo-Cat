# ADR-0007: Single Rust Runtime Environment

Status: Accepted
Date: 2026-08-28

## Context

BongoCat's input, pressed state, animation, current model and configuration coordination need a single source of truth. If the production application keeps multiple business runtimes at once, or copies facts between UI, input and model state over IPC, it multiplies timing, recovery, version-compatibility and shutdown risks.

The historical implementation is still used for behavior observation and model-resource compatibility evidence, but must not enter BongoCat's production execution path. Old configuration is kept only as archived archaeological samples and is not product input.

## Decision

The production application uses one Rust process and one business runtime owner. The GPUI settings UI, platform input services, Live2D evaluation, native overlay and system integration all belong to the same Rust application lifecycle and cooperate through strongly typed Rust commands, events and snapshots.

No second resident business runtime environment, cross-language shared business core, sidecar business process or IPC boundary for synchronizing core state may be introduced. The historical application serves only as behavior and resource reference; it does not start with the BongoCat production application and is not a feature fallback.

The official Cubism Core platform binary remains the narrow FFI exception defined by ADR-0005. It only provides model computation capability, does not become an independent business runtime and owns no application state.

If installation or updates must use a short-lived helper because of operating-system permissions, it needs separate threat modelling and an ADR during the system integration stage; the helper must use Rust, must not hold persistent business state, and must not change this ADR's single application runtime ownership.

## Consequences

- Pressed state, animation, current model and configuration coordination have only one mutable owner.
- Closing or rebuilding GPUI does not create a second copy of business state; the UI only sends commands and reads revisioned snapshots.
- Input callbacks, the renderer and platform services cannot bypass the runtime to maintain product state directly.
- Historical source, tags and samples are kept until the release switch; production packages contain no historical runtime, web assets or old-configuration reader.

## Verification

Phase 0 verifies that GPUI, input services, the runtime, the Cubism wrapper and the independent overlay can start, stop and rebuild in the prescribed order within one process. Phase 1 checks the release dependency tree and artifact contents to confirm there is no second business runtime, WebView or JavaScript runtime.
