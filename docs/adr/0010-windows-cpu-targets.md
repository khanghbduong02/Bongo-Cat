# ADR-0010: Windows CPU Targets

Status: Superseded by ADR-0033 (2026-09-14; Windows ARM64 is no longer a product target, only x64 remains)

## Context

BongoCat needs to define its Windows release architectures to avoid maintaining input, renderer, installer and update branches for targets that are no longer supported. The currently pinned Cubism 5 SDK for Native R5 provides desktop Windows x86/x64 Core, but no desktop Windows ARM64 Core; its experimental UWP ARM64 DLL cannot be used for Win32 desktop applications.

## Decision

Windows product targets include only:

- `x86_64-pc-windows-msvc`.

`i686-pc-windows-msvc` and `aarch64-pc-windows-msvc` are not BongoCat build, CI, installer, update or test targets. Historical x86 installers are kept only as behavioral and release archaeology evidence and create no compatibility promise.

Windows ARM64 was once kept as a product target; ADR-0033 has cancelled that target. The reason is not the secondary obstacle that "R5 lacks Core", but that it adds a native build to the product matrix that **cannot be validated end to end**: without an officially licensable desktop ARM64 Core, there is no real ABI, model and renderer evidence chain. Windows itself provides x64 emulation, and Windows on ARM devices run the x64 build normally, so maintaining an unvalidatable native ARM64 target only adds cost, CI surface and release risk.

## Consequences

- New target matrices, binding fixtures and release configurations must not add `i686-pc-windows-msvc` or `aarch64-pc-windows-msvc`.
- `[graph].targets` in `deny.toml`, `bongocat-update::UpdateTargetTriple` and the release pipeline must contain only `x86_64-pc-windows-msvc`; contract tests enforce that all three agree.
- Windows platform dependencies and the renderer are validated only on x64. Actual experience on ARM64 is covered through Windows x64 emulation, and there is no separate native ARM64 evidence requirement.

## Verification

- `tools/inspect-cubism-sdk.py` reports Windows ARM64 as `unsupported_by_r5` and i686 as `excluded_by_product`.
- `tools/cubism-bindgen` generates sys bindings only for the Windows x64 and macOS targets that are available in the current R5 and still in the product matrix; it rejects Windows ARM64 and i686.
- Phase 0 CI does not install or compile i686, and no longer installs or compiles Windows ARM64.
- `tools/tests/test_packaging_contract.py` asserts that the packaging tool's target set, `deny.toml` and `UpdateTargetTriple` agree and exclude ARM64.
