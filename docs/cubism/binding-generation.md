# Cubism Core Raw Binding Generation

Status: generation contract pinned; real R5 target bindings are in the product crate
Recorded: 2026-08-30

## 1. Scope

`tools/cubism-bindgen` is an offline Rust tool that does not ship with the application. It only converts the pinned Cubism Core C header into raw Rust declarations; it does not load Core, create models, or contain motion, physics, rendering or other business logic.

The real R5 header and the bindings derived from it have been approved by the maintainer as the development baseline and pinned under `vendor/cubism/5-r.5` and `crates/bongocat-live2d/src/sys`. Generation remains an explicit offline maintenance operation and does not run in ordinary builds or CI; the full SDK ZIP and Framework source do not enter Git, CI cache, workflow artifacts, issues or releases.

## 2. Fixed Generator Contract

| Item                   | Fixed value                                                     |
| ---------------------- | --------------------------------------------------------------- |
| SDK release            | Cubism 5 SDK for Native R5 (`5-r.5`)                            |
| Core version           | `06.00.0001`                                                    |
| Header path inside SDK | `Core/include/Live2DCubismCore.h`                               |
| Generator              | `bindgen 0.72.1`                                                |
| Hash implementation    | `sha2 0.11.0`                                                   |
| Generated Rust target  | Rust `1.85`, edition 2024                                       |
| Symbol allowlist       | functions, types and variables matching `^csm[A-Za-z0-9_]*$`    |
| Formatter              | bindgen `prettyplease` feature from the same locked graph       |
| Output                 | `bindings.rs` and `provenance.json` in a new external directory |

Direct dependencies were checked against crates.io on 2026-08-29 and are exact-pinned in the tool's `Cargo.toml`/`Cargo.lock`. `bindgen` is maintained by the rust-bindgen project under BSD-3-Clause; `sha2` is maintained by RustCrypto under MIT OR Apache-2.0. Both are build-time tooling only and do not enter the application binary. The replacement boundary is the tool CLI and its two output files: a future generator can replace bindgen only after reproducing the same symbol/ABI contract and passing real Core smoke tests.

The generator disables recursive allowlisting, comments, layout tests and `Debug` derivation; merges extern blocks; sorts declarations semantically; uses `core`; and does not invoke an independently changing `rustfmt`. These options are hashed into the provenance as config revision `cubism-core-r5-v1`.

## 3. Target ABI Inputs

| Rust target              | Clang target             | Required ABI result  |
| ------------------------ | ------------------------ | -------------------- |
| `x86_64-pc-windows-msvc` | `x86_64-pc-windows-msvc` | C calling convention |
| `aarch64-apple-darwin`   | `arm64-apple-darwin`     | C calling convention |
| `x86_64-apple-darwin`    | `x86_64-apple-darwin`    | C calling convention |

`i686-pc-windows-msvc` is deliberately rejected because ADR-0033 excludes Windows x86 from BongoCat's supported targets. `aarch64-pc-windows-msvc` is also outside the final released target set: Windows on ARM runs the x64 build, and R5 has no desktop Windows ARM64 Core artifact. The generator therefore rejects that ABI until a future ADR reintroduces it; generating declarations alone would create a false impression that native ARM64 can be linked and released.

libclang is a parser input that bindgen discovers at runtime. Its full version is recorded in `provenance.json`; a real binding is accepted only after a second run with the recorded configuration produces the identical output hash. CI additionally runs the synthetic golden on its own libclang environment, so a parser change that alters output is visible rather than silently accepted.

## 4. Safety and Review Flow

The regeneration command requires:

- the header must be an absolute path named `Live2DCubismCore.h`;
- the 64-character header SHA-256 recorded by the offline SDK inspector must be supplied;
- the target must be one of the three explicit generation targets;
- the output must be a brand-new absolute staging directory; the product binding must not be overwritten before review completes.

The canonical header and staging output are checked before generation. The tool rejects an existing output directory, does not overwrite review evidence, and does not write source paths into the binding or provenance. Output is created only after the header hash, bindgen generation, required-symbol, allowlist and calling-convention checks all succeed.

Review requires all of the following before a generated file can be used locally:

1. Match archive/header hashes to the independently reviewed SDK inspection report.
2. Confirm the complete generated symbol inventory contains only approved `csm*` API.
3. Confirm C ABI and integer/pointer types for the matching target.
4. Repeat generation and compare binding/config hashes byte for byte.
5. Compile and link against the matching official Core artifact.
6. Query Core version, then run Moc/Model/drawable lifecycle smoke tests.

A generation result may update product source only after target ABI, symbol diff, safe wrapper and model smoke review. The final release checklist and real platform ABI evidence remain separate gates.

## 5. Synthetic Evidence

The committed header under `tools/cubism-bindgen/fixtures/` is authored test data, not an SDK-derived file. Three generated goldens verify:

- deterministic repeated output;
- the `csm*` allowlist excludes unrelated vendor declarations;
- required lifecycle and drawable symbols remain present;
- the standalone Core probe compiles and passes Clippy against synthetic bindings without an SDK;
- all three available product/R5 target intersections use the expected C ABI;
- each generated file compiles as Rust 2024 metadata for its matching target;
- generated-file changes fail CI until explicitly reviewed and refreshed.

Reproduce with:

```text
cargo fmt --manifest-path tools/cubism-bindgen/Cargo.toml -- --check
cargo clippy --manifest-path tools/cubism-bindgen/Cargo.toml --locked --all-targets --all-features -- -D warnings
cargo test --manifest-path tools/cubism-bindgen/Cargo.toml --locked
cargo run --manifest-path tools/cubism-bindgen/Cargo.toml --locked -- check-fixtures
cargo check --manifest-path tools/cubism-bindgen/Cargo.toml --locked --release
```

This proves the generation workflow. The real r.5 header SHA-256 is `6f1802780d1eb36ff39705e0764f9eeed9b41c313a13ac155270c6f4ad51d53f`; an external arm64 generation produced binding SHA-256 `6cd53ddbb173d73a842b33a507c5c03c879adcb05a8c005730b58c1f0f061364` and passed the macOS arm64 Core/model probe in `core-r5-probe.md`. Commit `57118ff` pinned the reviewed macOS arm64/x64 and Windows x64 bindings into the product crate, and the Windows x64 release cross-check passed. The synthetic contract now requires r.5's `csmGetRenderOrders`, drawable blend mode, part offscreen index and all offscreen arrays. The P0 raw-binding TODO stays open until second-person regeneration review and native Windows x64/macOS x64 ABI evidence are complete.
