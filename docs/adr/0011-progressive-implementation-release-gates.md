# ADR-0011: Progressive Implementation With Release Gates

Status: Accepted
Date: 2026-08-30

> Later revision (2026-09-23): ADR-0033 retired Windows native ARM64, and Windows on ARM is now covered by x64 emulation; therefore the Windows ARM64 desktop Core release gate in this document is kept as historical record only.

## Context

Phase 0 has validated the core ownership model for the runtime, configuration isolation, GPUI settings window, native overlay and reconcilable input through independent spikes. The remaining evidence mainly depends on vendor authorization, the standard Cubism SDK, physical devices, assistive technology, target systems and a signing environment. Making all of this external evidence a precondition for creating the product workspace would block business modules that already have automated contracts from entering formal implementation.

The maintainer has supplied `CubismSdkForNative-5-r.5.zip` outside the repository and explicitly authorized local technical validation and formal product code development; public release authorization and on-device acceptance are deferred until the product is complete.

## Decision

The project uses progressive implementation and separates development gates from release gates:

- A formal Rust workspace may be created, and the runtime, configuration, models, UI, platform and renderer can be implemented step by step; each item must still satisfy its own automated tests and code boundaries.
- Unfinished Phase 0 items stay unchecked. Missing Cubism behavior, physical devices, accessibility, GPU, update signing and target system evidence cannot be replaced by compilation or synthetic tests.
- Cubism release authorization, the final SDK/binary manifest, Windows ARM64 desktop Core, the real-device matrix, update signing, update rollback and soak results are all stable release gates and no longer block local development without public distribution.
- This project has no macOS Developer ID or Windows code signing certificate. OS code signing and notarization are not stable release gates; macOS artifacts use ad-hoc signing and Windows ships an unsigned installer.
- The maintainer approved pinning the minimum Core, headers, generated bindings and preset models needed for feature development into `vendor/` and `resources/`, so local development and target ABI checks are reproducible. The complete SDK ZIP and Framework source do not enter the repository; public installers still verify attribution, redistribution scope and the final compliance checklist at the release stage.
- Product builds are offline by default and never download the SDK from an unpinned source. Without the local SDK, the workspace, tests and CI unrelated to Cubism must remain usable.
- The complete settings UI is still bound by the accessibility conditions of ADR-0009; the UI crate and minimal product window may be created, but failing interactions or accessibility must not be claimed as releasable features.

## Supplied SDK Disposition

The current local baseline is Cubism SDK for Native `5-r.5`, with archive SHA-256 `7ff3a4bbc19c0a8728965aa522ab77eb11b252916453e68a8a78d3b71188bb12` and Core version `06.00.0001`. It contains the Windows x64 and macOS arm64/x64 Core, and does not contain a desktop Windows ARM64 Core.

The previously supplied `CubismSdkMotionSyncPluginForNative-5-r.2.1.zip` is an optional MotionSync plugin with SHA-256 `26baaf30b0ebb26bc6253884aa61b010666e2ecc2491e3a7fff6d43eb64d6548`. It is not the standard Native SDK and cannot load `.moc3`; it is not in scope for the product.

## Consequences

Formal implementation can start from the validated runtime/config contracts without waiting for external testers or compliance processes. Release status must be decided separately; "the feature is implemented" does not mean "it may be publicly distributed". If later release verification, SDK ABI or on-device validation fails, the affected release targets stay blocked and the capability or target matrix is adjusted through a later ADR; artifacts with the wrong architecture or simulated results may not be used to bypass the gate.
