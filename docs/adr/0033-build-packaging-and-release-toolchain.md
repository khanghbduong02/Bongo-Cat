# ADR-0033: Build, Packaging and Release Toolchain

Status: Accepted (2026-09-14)
Supersedes: the Windows target set of ADR-0010, the NSIS toolchain and wrapper boundary of ADR-0023

## Background

BongoCat's previous build system was maintained in-house:

| Component | Previous state |
| --- | --- |
| `justfile` | Branched on `os()` to call two platform scripts |
| `scripts/` | `build-macos.sh`, `package-macos.sh`, `build-windows.ps1`, `package-windows.ps1` |
| `windows/installer/BongoCat.nsi` | A self-maintained 56-line NSIS script |
| GitHub Actions | Only `ci.yml` (triggered by PRs); **no release workflow at all** |
| Version number | Only one source, `[workspace.package].version`, but macOS and Windows each parsed it again |

The problem with this system was not that it was "badly implemented"; it carried three responsibilities at once: compiling, packaging and releasing. Platform detection, architecture detection, directory layout, `Info.plist` injection, icon validation, provenance and NSIS invocation were all implemented by the project itself, so any change in a platform detail required changing project code. The Windows side also required the release machine to have `nsis-3.11-setup.exe` and `makensis.exe` preinstalled and injected through `BONGOCAT_NSIS_SETUP_PATH` / `BONGOCAT_MAKENSIS_PATH` — a build that "depends on personal machine state", not a project-level build.

The user stated the goal of this refactor explicitly: three release targets, project-level configuration, mature open-source tools, a thin `just` entry point, delete `scripts/`, the same system locally and in CI, and a single source for the version number. The user also stated explicitly that existing ADRs are reference material rather than constraints, and that when they conflict with the final goal, the goal wins.

### Release targets

- `x86_64-pc-windows-msvc` → NSIS installer (`.exe`)
- `x86_64-apple-darwin` → `.app` + `.dmg`
- `aarch64-apple-darwin` → `.app` + `.dmg`

Windows ARM64 **is no longer a product target**. Cubism Native R5 has no desktop ARM64 Core, and Windows' own x64 emulation can run x64 apps, so maintaining a native ARM64 target that cannot be verified end-to-end only adds cost and release risk. ADR-0010's ARM64 conclusion is void.

## Decision

### 1. `cargo-packager` as the only packaging tool, integrated as a library

Use `cargo-packager =0.11.8` (`default-features = false`, only `rustls-tls`, Apache-2.0 OR MIT), invoked as a **library** by the workspace member `crates/bongocat-packaging` through `cargo_packager::package()`.

- The packaging configuration is Rust source inside the repository, checked at compile time; there is no weakly typed configuration file.
- The version is pinned exactly by `Cargo.lock`; no developer has to `cargo install` a global tool.
- Local and CI execute the same crate, so the interface is naturally consistent.
- The packaging workflow is entirely owned by `cargo-packager`: bundle directory layout, `Info.plist` generation, resource copying, icon conversion (`.icns` / `.ico`), NSIS payload assembly and installer generation.

How `cargo-packager`'s key capabilities map to BongoCat:

| Requirement | `cargo-packager` capability |
| --- | --- |
| Windows x64 installer | `nsis`; `install_mode = currentUser` is the default |
| macOS `.app` | `app`; generates `Info.plist` automatically and merges the repository overlay |
| macOS `.dmg` | `dmg` (this project handles it as described in item 4 below) |
| Desktop GUI application | It is the packager used by desktop frameworks such as Tauri/Wry/Dioxus/egui |
| Resources and icons | `resources` (supports `src`/`target` mapping), `icons` |
| Signing | macOS `signing_identity`, notarization credentials; Windows `signtool` / custom signing commands |
| Cargo workspace | Consumes the cargo target directory and binary name directly |

### 2. Delete the in-house build and packaging scripts

- Delete `scripts/` (4 files, about 14 KB of shell / PowerShell).
- Delete `windows/installer/BongoCat.nsi` (replaced by `cargo-packager`'s template and `install-mode` configuration).
- `justfile` keeps only the unified entry point, with no platform detection, copying, packaging or version handling logic: `just build [--target ...] [--environment ...] [--formats ...]`.
- `BONGOCAT_NSIS_SETUP_PATH` / `BONGOCAT_MAKENSIS_PATH` and the MD5 pinning requirement for NSIS 3.11 are void together: the NSIS toolchain is fetched and cached automatically by `cargo-packager`.

### 3. Single source for the version number

`[workspace.package].version` is the only source. `bongocat-packaging` inherits that version, so Cargo resolves it before the packaging process starts; `--print-version` exposes the same value to the release pipeline, and the release workflow uses it to check that the tag matches the version, so there is no longer "one version in the scripts, another in CI".

### 4. `.dmg` is produced by the operating system's disk image tool (a deviation with an explicit exit condition)

> 2026-09-29 addendum: the Finder window layout and volume icon are decided by ADR-0075; this item only covers the fact that "the image is produced by the operating system's disk image tool" itself.

`cargo-packager` 0.11.8's DMG implementation relies on `create-dmg` at a fixed 2022 commit `28867ba`, and that script **cannot complete a DMG build** on current macOS. It uses

```text
hdiutil attach ... | grep -E '^/dev/' | sed 1q | awk '{print $1}'
```

to parse the mount result; `sed 1q` closes the pipe after reading the first line, `hdiutil` receives SIGPIPE and the mount transaction does not finish, and the script's subsequent `hdiutil detach <device>` reports `detach failed - No such file or directory`.

Measured on this machine (macOS 26.5, invoking the script with exactly the same arguments as `cargo-packager`):

- as-is: 3/3 failed;
- reading the full output of `hdiutil attach` before parsing: 3/3 succeeded.

The URL and revision of `create-dmg` are compile-time constants in `cargo-packager` and cannot be overridden by configuration; its `main` branch still pins the same revision, so there is no "switch to a supported version" path.

Final approach: `.app` is still produced by `cargo-packager` (bundle layout, `Info.plist`, resources, icons and signing all unchanged), and `bongocat-packaging` then wraps it into a DMG with macOS built-in tools: `ditto` stages the bundle, adds the `/Applications` drag target, `hdiutil create -format ULMO` compresses, and `codesign` signs. This is exactly what `create-dmg` wraps itself, just without its script layer.

The DMG compression format is `ULMO` (LZFSE) rather than the default `UDZO` (zlib). `UDZO`/`UDBZ` compress in fixed 64 KB chunks and cannot see the repeated preset model resources in the bundle; `ULMO` compresses the whole stream. On the same 2.0.0 arm64 bundle, measured with each format actually mounted and fully read back for verification (executable and three preset models present): `UDZO` 13,795,779 B, `UDBZ` 13,462,431 B, `ULFO` 13,082,584 B, `ULMO` 10,380,216 B, 24.8% smaller than `UDZO`. Mounting and fully reading the image averaged 0.68 s, versus 0.92 s for `UDZO`; a smaller image also installs faster; `UDBZ` reads faster (0.45 s) but is 23% larger. `ULMO` is Apple's read-only compressed format, supported far earlier than the product's declared macOS 12 minimum.

**Exit condition**: after `cargo-packager` switches to a `create-dmg` revision that works on current macOS, switch back to `PackageFormat::Dmg` and delete this code (the window layout and volume icon part is added by ADR-0075 and is deleted together under the same exit condition).

### 5. The release workflow is described by the project and built on native runners

Add `.github/workflows/app-release.yml`, running the same `just build` on native runners when a tag is pushed:

- `windows-latest` → `just build` (NSIS installer)
- `macos-latest` → `just build --target aarch64-apple-darwin` (`.app` + `.dmg`)
- `macos-26-intel` → `just build --target x86_64-apple-darwin` (`.app` + `.dmg`)

Both architectures are named explicitly with `--target`, so the artifact set does not depend on which architecture the runner happens to be. Runners are separated by target architecture; for the revision see "Split macOS legs across runners (2026-09-30, ADR-0078)" at the end.

## Alternatives

- **`cargo-dist` 0.32.0**: official GitHub Actions generation, archives and package-manager integration are strong, but its artifact model has **no `.app` or `.dmg`** — macOS only gets `tar.xz` archives, and installers are shell/PowerShell/Homebrew/NPM. BongoCat explicitly requires `.app` and `.dmg`; that is a hard blocker, not a preference difference. Its design center is "CI publishes archives", and it is also a poor fit for "a developer gets a `.dmg` with one local command".
- **Using the `cargo-packager` CLI directly**: requires `cargo install cargo-packager`, its version cannot be pinned with the repository, and putting configuration in `Packager.toml` weakens compile-time checking. The library form is strictly better.
- **Keeping the in-house scripts**: that is exactly what this change removes; they already made Windows packaging depend on NSIS paths preinstalled on the release machine.
- **Other Rust DMG build options**: crates.io has no mature DMG installer-builder crate (`apple-dmg` / `udif` are read/write libraries, not installer builders).
- **`tauri-bundler`**: the predecessor of `cargo-packager`, more deeply coupled to a desktop framework, with no extra benefit.

## Impact

- Part of the packaging behavior is decided by a third-party tool; the project no longer controls `Info.plist` and installer scripts line by line. Correspondingly, the repository keeps `macos/Info.plist` as an **overlay** that declares only the keys `cargo-packager` does not generate (`LSMultipleInstancesProhibited`, `NSPrincipalClass`); the remaining keys are generated by the tool, avoiding defining the same value in two places.
- The Windows install directory changes from `$LOCALAPPDATA\Programs\BongoCat` to `$LOCALAPPDATA\BongoCat` (`cargo-packager`'s currentUser layout); the registry is still written under HKCU. Before the first official release, there are no installed instances that need migration.
- `cargo-packager` hardcodes the Windows installer filename as `{main binary name}_{version}_{arch}-setup.exe` with no configurable option. Published asset names are a product decision, so after packaging `bongocat-packaging` renames the produced installer to `BongoCat_<version>_x64.exe` (`<version>` comes from `CARGO_PKG_VERSION`, architecture from `ReleaseTarget::architecture`, both resolved automatically from the build arguments). The rename affects only the file itself; the installer contents, `Info.plist` and bundle layout are still fully owned by `cargo-packager`.
- There is no longer an NSIS license page or a DMG EULA page (no `license-file` configured).
- **When this ADR was accepted it did not** produce updatable assets: the `self_update` approach at the time required archives named by target triple, rooted at `BongoCat.app/` on macOS and `bongocat-app.exe` on Windows, and `RELEASE_SIGNING_KEY` was still `None` (fail-closed). That is the historical state of this ADR, not the current implementation. The update scheme was later superseded by ADR-0034 with `cargo-packager-updater` + detached minisign, and `crates/bongocat-packaging` produces and signs the update payloads; the real release pipeline is still an unfinished release gate.

## Accepted residual risks

1. **`cargo-packager`'s NSIS plugin fetching**: `nsis-3.09.zip` and `nsis_tauri_utils.dll` have SHA-1 checks, but `NSIS-ApplicationID.zip` is only downloaded and not verified, and its source is `tauri-apps/binary-releases` rather than official SourceForge. The boundary ADR-0023 originally required — "official acquisition artifact + MD5 + `makensis /VERSION`" — is replaced with trust in `cargo-packager`'s own supply chain. This is an explicitly accepted downgrade and cannot be claimed to be equivalent.
2. **DMG appearance layout**: `cargo-packager`'s `create-dmg` path calls Finder AppleScript after mounting to arrange icons, which needs a one-time "control Finder automatically" permission; when `CI=true` it passes `--skip-jenkins` to skip that. This project no longer goes through that path and is therefore unaffected; if that path is restored later, unattended environments must be re-evaluated. This project's own window layout also does not go through Finder (ADR-0075 decision 1: write `.DS_Store` directly at build time), so this risk does not apply to the current implementation.
3. **`x86_64-apple-darwin` artifacts are not executed natively in CI**: CI cross-compiles and verifies the bundle structure of both architectures, but runs the app only on the host architecture. Runtime verification on a native Intel machine remains a separate gate.
4. **Windows end-to-end was not verified locally**: the Windows installer can only be verified on a Windows runner; no Windows build was run locally for this change.

## Verification

- `just build` locally (macOS 26.5 / aarch64) produces `BongoCat.app` and `BongoCat-<version>-aarch64.dmg`; `plutil` asserts bundle id, `LSMinimumSystemVersion`, `LSMultipleInstancesProhibited` and the version; `codesign --verify --deep --strict` passes; `.app` contains `Contents/Resources/models/{standard,keyboard,gamepad}` and `Contents/Resources/build-provenance.json`.
- `just build --target x86_64-apple-darwin` produces the x86_64 `.app` and `.dmg`.
- The contract tests under `tools/tests/` were changed to assert on the new packaging configuration: target set, artifact set, published Windows installer name, bundle id, minimum system version, version source, and target/naming consistency with `bongocat-update`.
- The release workflow verifies the tag with `just version`.

## Follow-ups

1. ~~Produce archives named by target triple for the update flow and connect `zipsign`/`RELEASE_SIGNING_KEY`.~~ Superseded by ADR-0034: update payloads are now the shared-manifest-referenced `BongoCat-<version>-<arch>.app.tar.gz` (`aarch64` / `x64`) and the NSIS installer, signed with detached minisign; `RELEASE_SIGNING_KEY` has the public key embedded. The real GitHub release and install path still needs end-to-end verification.
2. After `cargo-packager` fixes DMG, delete the deviation in item 4 of this project.
3. Install, upgrade, uninstall and rollback verification on a native Intel machine and on clean Windows 10 1903+ / Windows 11 profiles.
4. Report the `hdiutil` parsing defect to `create-dmg` / `cargo-packager`.

## Split macOS legs across runners (2026-09-30, ADR-0078)

Decision 5 of this ADR originally built both macOS architectures on the same `macos-latest`, on the grounds that SDK, toolchain and configuration were identical. After ADR-0078 added the macOS Input Monitoring guided panel, that premise no longer holds, and that section itself is revised here:

- The guided panel links a Swift static library, and the build script that produces it (`swift-rs`) takes the **host architecture** rather than the Rust target architecture and always treats macOS as non-cross-compilation. Therefore, building `x86_64-apple-darwin` on an arm64 runner links arm64 object files into the binary, and linking fails on undefined `_permission_flow_*` symbols; switching the runner to x64 makes the same problem appear on the `aarch64-apple-darwin` leg.
- Therefore each leg uses a runner with the same architecture as its target: Apple Silicon uses `macos-latest` (`macos-26-arm64`), and Intel uses `macos-26-intel` (also a macOS 26 x64 image). Both have the same macOS version, so Xcode and Swift toolchains still align and the original intent of "identical configuration" is preserved.
- `rustup target add ${{ matrix.triple }}` stays: it targets the toolchain pinned by `rust-toolchain.toml`, not cross-compilation — both legs now build their own runner's host target.
- Cost: on this machine, `just build --target x86_64-apple-darwin` on Apple Silicon still cannot produce the Intel artifact; Intel artifacts can only come from the release workflow or an Intel machine. To restore "one runner produces both packages", `swift-rs` needs to make `--arch` follow the Rust target (upstream repository `Brendonovich/swift-rs`), see ADR-0078's "Unfinished items".
- Item 3 of "Verification and known limitations" in this ADR (`x86_64-apple-darwin` artifacts are not run natively in CI) still holds: after the Intel leg moved to an x64 runner, the build and structure checks in CI both happen on the target architecture, but the app itself has still only run on the local (Apple Silicon) machine.

Addendum (2026-10-03, ADR-0078): the previous section's conclusion that "both have the same macOS version, so Xcode and Swift toolchains still align" now needs revision. v2.1.0 measurements show that an arm64 package built with the macOS 26 SDK gets SIGTRAP (SwiftUI AG assertion) on macOS 27 when the permission guide's "Open System Settings" is clicked, while the same source built with the macOS 27 SDK works. The release workflow therefore changed to: the Apple Silicon leg uses `xcode-27` (macOS 27 / Xcode 27.0 / SDK 27.0), and the Intel leg stays on `macos-26-intel` (macOS 27 is Apple Silicon only; Intel machines go no higher than macOS 26, which SDK 26.x matches). The two legs' Xcode major versions are no longer artificially aligned; "identical configuration" narrows to "native runners matching the target architecture".
