# ADR-0004: Reconcilable Input State

Status: Accepted, pending platform validation
Date: 2026-08-28

## Context

System shortcuts, lock screen, secure desktop, permission changes or input queue anomalies can cause the application to receive a press edge without receiving a release edge. Relying only on event pairing produces a permanent pressed state.

## Decision

Input state is maintained by three kinds of signals:

1. Low-latency press/release events.
2. System state reconciliation against the current pressed set.
3. Lifecycle `Reset` on lock screen, sleep, device removal, service restart and similar events.

Key/button edges use a reliable ordered queue. Mouse movement and gamepad axes use latest-value merging and must not block release edges.

Windows uses Raw Input as the primary path and reconciles with `GetAsyncKeyState`. macOS uses CGEventTap and reconciles with `CGEventSourceKeyState`.

The platform adapter schedules reconciliation with a monotonic clock: the default interval is `250 ms`, and the same locally pressed key must be missing from the system snapshot `2` consecutive times before a release is generated. A single query anomaly only increases that key's pending confirmation count; a later snapshot that confirms the key is still pressed resets the pending count. Normal `KeyUp` and lifecycle `Reset` clear pending state immediately, and `Reset` does not wait for the confirmation threshold; a clock rollback must not advance the reconciliation scheduling cursor. This policy is fixed by the platform-neutral state contract, and platforms only provide the candidate pressed set.

Elapsed time is not a fourth path. The early `input.keyboard.release_fallback_timeout_ms` key release timeout was removed: a key the user is still holding is indistinguishable in duration from a lost release event, and distinguishing them by duration amounts to translating one slow frame into a key the cat no longer trusts. Captured keyboard keys therefore have no timeout configuration, and the runtime does not maintain key deadlines or anonymous counters related to them.

The only exception is macOS CapsLock. That key is a latch key: real platform testing shows it only delivers "latch toggle" events and no physical release at all (see the FlagsChanged entry in Technical Design). Its physical release does not exist at the platform layer, so there is no "user still holding" state to distinguish. The platform synthesizes a release edge after a fixed `100 ms`, matching the product's established "brief trigger" semantics. This duration is key behavior itself, not timeout configuration; it does not enter the schema, is not exposed as a setting, and must not be generalized to any other key.

## Consequences

- A single lost release event does not permanently stick a key.
- Queue overflow must be observable and must not silently drop edges.
- A key whose `KeyUp` was lost can only be released by state reconciliation or lifecycle `Reset`; the upper bound on reconciliation latency is determined by the platform query period and confirmation count, and real-machine tests should separately measure latency under permission changes, lock screen and sleep recovery.
- The macOS CapsLock release is synthesized by the adapter; `CGEventSourceKeyState` reflects the latch state and cannot replace it. This synthetic edge travels the `InputSource::Capture` channel, so the runtime counts it as `captured_up`. This is a known and accepted precision loss, and platform counters do not claim the edge came from the system.
- The renderer does not query system keyboard state directly.

## Verification

Windows must cover PixPin `Ctrl+Alt+A`, Win+L, PrintScreen and the UAC return. Both platforms cover lock screen, sleep, device changes, service restart and input pressure tests.
