# ADR-0005: Cubism Core FFI Boundary

Status: Accepted, pending SDK and license validation
Date: 2026-08-28

## Context

BongoCat needs to load existing `.moc3` models. The official Cubism Core is provided as a platform binary, and the application must control its version, ownership, distribution and error boundaries.

## Decision

Call the official Cubism Core through a narrow Rust sys layer and build a safe Rust wrapper on top:

```text
Cubism Core binary -> raw bindings -> Moc/Model wrappers -> model evaluation
```

Raw pointers must not leave the wrapper. The Rust owner must guarantee the lifetime and destruction order of Moc, Model and backing buffers. BongoCat's motion, expression, physics, resource and state logic stays in Rust modules.

## Consequences

- The build manifest must record the SDK/Core version, source, hash, architecture and license.
- FFI callbacks do not perform blocking work, and panics must not cross the boundary.
- Model switching uses prepare/validate/commit; on failure the current model is kept.
- Compatibility problems are not bypassed by expanding a non-Rust bridge.

## Verification

Phase 0 uses three bundled models to validate moc/model lifetime, drawable data, motion, expression, physics/pose requirements and repeated destruction, and reaches an SDK distribution conclusion.
