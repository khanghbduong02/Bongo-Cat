# Cubism Core R5 Probe

Status: macOS arm64 Core ABI passed; macOS x64 completed a Rosetta cross-ABI smoke; native Intel and other targets/renderers are still pending
Recorded: 2026-09-06

## 1. Scope

This record verifies that the official Cubism Native `5-r.5` Core outside the repository can be called directly from Rust raw bindings, and reads the Model arrays the renderer implementation needs. It does not verify Framework motion/physics evaluation, GPU drawing, other target ABIs or publication authorization.

The repository only commits its own `tools/cubism-core-probe/`. The official header, Core dylib, real generated bindings, extraction directory and build target all stay outside the repository and have not entered Git or CI artifacts.

## 2. Inputs

| Item                            | Value                                                              |
| ------------------------------- | ------------------------------------------------------------------ |
| SDK                             | `CubismSdkForNative-5-r.5.zip`                                     |
| Archive SHA-256                 | `7ff3a4bbc19c0a8728965aa522ab77eb11b252916453e68a8a78d3b71188bb12` |
| Core                            | `06.00.0001` (`csmGetVersion() == 0x06000001`)                     |
| Header SHA-256                  | `6f1802780d1eb36ff39705e0764f9eeed9b41c313a13ac155270c6f4ad51d53f` |
| Generated arm64 binding SHA-256 | `6cd53ddbb173d73a842b33a507c5c03c879adcb05a8c005730b58c1f0f061364` |
| macOS universal dylib SHA-256   | `d6b029354e47e81c1e063ad2de3cfc63bdd0b7bf3fe8dd079de17c2a4b43b27f` |
| Binding generator               | `bindgen 0.72.1`, config `cubism-core-r5-v1`                       |
| Binding config SHA-256          | `abacb15263ef79f17117551035d746d4ab1c336bcd398b61d0d26c01e12d9f77` |

The host is Apple Silicon, macOS `26.5.2 (25F84)`, Rust `1.97.1` (`aarch64-apple-darwin`), Xcode `26.6 (17F113)`, Apple clang `21.0.0 (clang-2100.1.1.101)`. The evidence source is the commit containing this document; old model files were read-only and the run did not modify models or the SDK.

## 3. Checked Boundary

For each model the probe:

1. Allocates Rust-owned memory with the 64-byte Moc and 16-byte Model alignment required by Core;
2. Checks Moc version/consistency, calls revive, model size, initialize and update;
3. Verifies parameter, part and drawable counts, IDs and their arrays are readable;
4. Verifies r.5 packed drawable blend mode, `csmGetRenderOrders`, parent/offscreen index, and offscreen count/blend/opacity/color/mask/flag arrays;
5. Verifies each drawable's vertex, UV, index and mask pointers and counts, and reads the canvas;
6. Clears dynamic flags and destroys Model memory and Moc memory in reverse Rust-owner order.

Every count is converted to a non-negative `usize` before slice construction; a non-zero count rejects a null pointer; all accumulation uses checked arithmetic; canvas, opacity and color data reject non-finite floats. Raw pointers do not leave a single `inspect_model` call.

## 4. Results

Each of the three preset Mocs runs `100` complete lifecycles, and each cycle's normalized observation must exactly equal the first cycle:

| Model    | Moc | Parameters | Parts | Drawables | Vertices | Indices | Mask refs | Offscreens |
| -------- | --: | ---------: | ----: | --------: | -------: | ------: | --------: | ---------: |
| standard |   3 |         37 |    10 |        21 |      224 |     780 |         5 |          0 |
| keyboard |   3 |         34 |    10 |        19 |      162 |     516 |         5 |          0 |
| gamepad  |   3 |         42 |    14 |        25 |      268 |     918 |         5 |          0 |

All three canvases are `612 x 354`, origin `306 x 177` and pixels-per-unit `354`; the base counts match the recorded historical Web Core observations. The old preset Mocs contain no r.5 offscreen, so this only proves the zero-length offscreen API path is correct and cannot replace an authorized fixture with enhanced rendering/offscreen data.

The release probe with the pinned external rpath ran the same 300 model lifecycles again under `leaks --atExit`, with the result `0 leaks for 0 total leaked bytes` and peak physical footprint `2624K`. This proves the CPU Moc/Model allocations of this probe are freed on that host; it does not prove future safe wrappers, GPU textures or renderers are leak-free.

## 5. Remaining Gates

- Repeat generation, compile/link, the three models and lifecycle/leak/handle smoke on Windows x64 with the corresponding DLL/import library;
- Repeat ABI and model verification on a native Intel macOS x64 host; arm64 results must not be used to infer it;
- Windows ARM64 is retired by ADR-0033 and no longer waits for a desktop Core; Windows on ARM uses the Windows x64 build, and the UWP artifact remains SDK inventory only;
- Obtain a legal fixture with r.5 offscreen/enhanced rendering and verify non-zero arrays;
- Implement and review the product `bongocat-live2d` safe owner, then wire in the D3D11/Metal renderers;
- Complete Framework behavior, publication authorization, notice, signing and distribution checklist.

## 6. macOS x64 Rosetta Cross-ABI Smoke

On 2026-09-06, the `x86_64-apple-darwin` standard library target was installed for the pinned Rust 1.97.1 on a macOS 26.5.2 Apple Silicon host. `file` confirmed the generated `bongocat_live2d-*` test executable is an x86_64 Mach-O, and it ran under `CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64'`. The product `bongocat-live2d` build script links the repository-pinned `Core/lib/macos/x86_64/libLive2DCubismCore.a` for that target.

The following release tests pass and Core returns `6.0.1`:

```text
cargo test --locked --target x86_64-apple-darwin -p bongocat-live2d --release \
  core::tests::preset_core_models_survive_repeated_load_update_and_drop_cycles --lib
cargo test --locked --target x86_64-apple-darwin -p bongocat-live2d --release \
  core::tests::all_preset_models_produce_stable_drawable_snapshots --lib
```

The first runs 100 load/update/drop cycles for each of the standard, keyboard and gamepad preset models; the second verifies all three produce stable drawable snapshots. Rosetta proves the cross-execution path of x86_64 code generation, static linking and Core/model ABI, but cannot prove Intel hardware, an Intel GPU renderer or resource behavior in an Intel environment. The native Intel gate in section 5 therefore remains unchanged.
