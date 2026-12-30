# ADR-0001: Single Rust Application

Status: Accepted
Date: 2026-08-28

## Context

BongoCat needs to implement settings UI, real-time input, animation, model management, windows, rendering and system integration consistently on Windows and macOS, while keeping direct control over platform APIs.

## Decision

All of BongoCat's own application code uses the Rust 2024 edition and is organized in one Cargo workspace. Business modules cooperate through strongly typed Rust interfaces; platform differences go into explicit platform adapters.

The official Cubism Core platform binary is the only permitted vendor FFI exception. That exception only provides model computation capability and does not carry BongoCat business logic.

## Consequences

- State, configuration, models and behavior are implemented only once.
- Windows/macOS windows, input and GPU backends are still implemented separately.
- Platform handles, raw pointers and `unsafe` cannot enter shared business modules.
- Linux can be evaluated after launch by adding a platform/renderer backend.

## Verification

Phase 0 must prove that GPUI, the standalone overlay, the input service and the Cubism wrapper can start and stop reliably within the same application lifecycle.
