# ADR-0065: Runtime-Owned Random Model Behavior Scheduler

Status: Accepted (2026-09-25)

> Partially superseded by ADR-0072: `model.random_behavior.enabled` has changed to
> `model.random_behavior.mode` (`off` is one of its values), and the candidate set is no
> longer a fixed combined list of motions and expressions. The interval field,
> `RandomBehaviorSettings`, `Idle` priority, seed injection and admission gate decisions
> are unchanged and still valid.

## Context

Models declare both motions and expressions. The settings page needs an orthogonal switch
and time interval so users can enable periodic random playback without letting GPUI or the
renderer decide business behavior themselves. Both fields must enter the current v1
configuration, typed settings protocol and runtime, and cannot be UI-only drafts or have
the renderer read the configuration file.

## Decision

- `model.random_behavior.enabled` is the sole enable gate, default `false`;
  `model.random_behavior.interval_seconds` defaults to `30` and persists in the range
  `1..=3600`.
- `bongocat-runtime::RandomBehaviorSettings` is the runtime's only settings type.
  `SetRandomBehaviorSettings` carries a strongly typed command corresponding to the
  expected config revision and echoes it in `RuntimeSnapshot`; invalid intervals are
  rejected at both runtime and config boundaries.
- Runtime selects uniformly from the motions and expressions declared by the currently
  committed model index; this gives equal weight to the combined behavior list rather than
  first choosing motion at 50% and then expression at 50%. The first selection waits one
  full interval. Successful model switching, settings changes and re-enabling all re-anchor
  the timer; a long pause selects only once without catching up, and clock rollback does
  not create triggers in the past.
- Automatic motions use `Idle` priority and do not replace an in-progress `Normal` or
  `Force` product motion. Expressions still follow the existing expression fade-in,
  replacement and model commit cleanup semantics. An empty behavior list is a no-op.
- The selector is a fixed-seed PRNG internal to runtime; the production seed is used only
  for in-process variation, while tests can inject a seed and use `MonotonicClock` to get a
  repeatable sequence. Renderer, GPUI Entity and platform callbacks do not participate in
  selection.
- The runtime event sequence for automatic behavior is separate from the audio command
  sequence; all production audio commands use `MotionAudioClient`'s independent sequence
  allocator and complete allocation and enqueue under the same publish lock, preventing a
  high-bit event sequence from automatic behavior causing a product audio waiter to
  misjudge a low-sequence command as already complete.
- Automatic behavior and shutdown requests are ordered through the same admission gate:
  a shutdown request immediately records state and starts bounded waiting; accepted
  automatic side effects complete before the worker enters shutdown drain, and later
  requests cannot insert new random behavior. A non-zero motion fade from an explicit stop
  is treated as settled once the injected monotonic clock reaches the fade duration, even
  if the overlay is hidden and there is no next frame.
- The settings page places both fields in an independent Model behavior page (ADR-0066);
  the interval control is greyed out when the switch is off but keeps the saved value.
  Configuration writes still use the atomic, revision-checked settings service.

## Verification

- `bongocat-config` fixtures cover default round-trip and invalid intervals; protocol tests
  cover the typed command.
- Runtime scheduler unit tests cover fixed seed, interval waiting, disable/model-switch
  re-anchoring and clock rollback; another Core-backed runtime integration test verifies
  that a model actually produces a motion or expression after one interval. A fixed-seed
  Core-backed constructor remains follow-up test infrastructure; the production seed is not
  treated as reproducibility evidence.
- Audio/runtime regression tests cover independent audio sequence allocation, sequence
  wraparound comparison, overflow recovery preserving the model `Prepare`, logical
  settled state for hidden fades, and the shutdown admission barrier and non-blocking
  request; these tests do not replace dual-platform real-machine and long-soak evidence.
- Dual-platform real-machine observation, long random-sequence/clock-change soak and the
  official release gate are still needed; this ADR does not claim the scheduler scaffold
  as complete Live2D compatibility or platform release evidence.

## Consequences

Random behavior is no longer implicitly inherited from the third-party `easy-live2d`
helper or legacy configuration; v1 explicitly owns this product behavior. The
configuration is off initially and does not change the existing startup feel; after users
enable it, they must wait one full interval before seeing the first selection.
