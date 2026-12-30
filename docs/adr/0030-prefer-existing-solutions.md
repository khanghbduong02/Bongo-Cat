# ADR-0030: Prefer Existing Solutions Before Implementing

Status: Accepted (2026-09-13)

## Background

The project already has rules for dependency versions, licenses and platform boundaries, but lacks an explicit order for how to implement new features. Some documents use "implement in-house" or "independent implementation" to describe platform capabilities, which makes contributors read that as in-house development by default. The Rust ecosystem, operating system APIs and the existing workspace already provide many production-proven capabilities; reimplementing them multiplies maintenance, security and compatibility costs.

This decision draws on the core idea of [Ponytail](https://github.com/DietrichGebert/ponytail): understand the problem and trace the real flow first, then choose the smallest feasible implementation along the reuse ladder; code, abstractions and dependencies should not be built ahead of unproven future needs.

## Decision

When implementing a new feature, stop at the first feasible option in this order:

1. Confirm the requirement really needs implementation and avoid work outside YAGNI.
2. Reuse an existing helper, contract, type or pattern in the repository.
3. Use the Rust standard library.
4. Use native operating system capabilities.
5. Use a dependency already installed in the workspace that meets the boundaries.
6. Research and directly adopt a mature, reliable, well-maintained third-party library or open source solution.
7. Only when existing solutions truly cannot meet the need, or their adoption cost is clearly higher than implementing in-house, write the smallest in-house implementation that meets the current need and keep one runnable verification.

Third-party solutions must still pass the repository's review for exact versions, licenses, targets, maintenance status, unsafe surface and replacement boundaries. Reuse must not create a second business runtime, bypass the strongly typed command/event/snapshot boundaries, or let third-party error, configuration or platform types enter the public API. If adopting a mature solution costs clearly more, the specific cost must be stated, rather than rejecting it merely to "reduce dependencies".

## Impact

- General capabilities use mature solutions by default; in-house code keeps only the adapter code required for product-specific semantics, reliability and platform ownership boundaries.
- New dependencies remain an explicit decision and are not exempt from version, license, security and maintainability checks just because of "prefer reuse".
- Existing implementations that already meet their contracts need not be rewritten just to follow this ADR; future additions or replacements are evaluated in this order.
- ADR-0029 switched the update implementation from an in-house stack to `self_update`, consistent with this ADR.

## Verification

- Code review checks whether a new feature explains its reuse/in-house choice, especially where an equivalent crate or platform capability already exists.
- A new dependency submission must include evidence for version, license, source, target and replacement boundary at the same time.
- When building a general mechanism in-house, the task record or ADR states the specific constraint existing solutions cannot meet or the clearly higher adoption cost.
