# Cubism SDK Source and License Gate

Status: the development baseline is pinned and in the workspace; the final release checklist is still pending
Recorded: 2026-08-30

> This document records an engineering gate and is not legal advice. The final interpretation of the license, the determination of Expandable Application, and publication authorization can only be confirmed by Live2D or a qualified legal advisor.

## 1. Version Decision

The current local implementation uses **Cubism 5 SDK for Native R5** (`5-r.5`, 2026-04-02) as the pinned verification version. That version corresponds to Core `06.00.0001`.

| Item                     | Pinned source                                                                    | Pinned reference                                                                                           |
| ------------------------ | -------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| Native Framework         | [Live2D/CubismNativeFramework](https://github.com/Live2D/CubismNativeFramework) | tag `5-r.5`, commit `145155d2c5bdd8d23475cef9cc3ab46d3220190c`                                             |
| Native Samples           | [Live2D/CubismNativeSamples](https://github.com/Live2D/CubismNativeSamples)     | tag `5-r.5`, commit `b8024738f108e6003e4925193e8d5ec04cd18196`                                             |
| Core header and platform binaries | [Official Native SDK download page](https://www.live2d.com/en/sdk/download/native/) | `CubismSdkForNative-5-r.5.zip`; SHA-256 `7ff3a4bbc19c0a8728965aa522ab77eb11b252916453e68a8a78d3b71188bb12` |

Neither GitHub release carries a release asset. The Samples repository only commits the Core README, CHANGELOG, LICENSE and `RedistributableFiles.txt`, and explicitly states that the Core binaries are not in the repository. Core must not be filled in from third-party mirrors, old installers or unknown sources.

### 1.1 Local inspection evidence

On 2026-08-30, the repository's offline inspector and the pinned archive hash produced:

| Artifact                           | SHA-256                                                            |
| ---------------------------------- | ------------------------------------------------------------------ |
| `Core/include/Live2DCubismCore.h`  | `6f1802780d1eb36ff39705e0764f9eeed9b41c313a13ac155270c6f4ad51d53f` |
| Windows x64 `Live2DCubismCore.dll` | `d883c00d114fdf6cef61f439feb23e02d000fdf683e092803010470b80dfaf09` |
| Windows x64 import `.lib`          | `a033703a03d2f0ee201e5b54de7ee46c7fea3dcbd00fa904dfdf3242bb62797e` |
| macOS arm64 static library         | `318da4dcfb4ced7221f7ec1487541152dee8c5275059b74156768d66499f0238` |
| macOS x64 static library           | `288c0cb9ff03242c5ef043f601fa4dbbb6a238ebb8c45c7132bad7d51adb7dfd` |
| macOS universal dylib              | `d6b029354e47e81c1e063ad2de3cfc63bdd0b7bf3fe8dd079de17c2a4b43b27f` |

The first verification only extracted the macOS universal dylib to a temporary directory; `file`/`lipo` confirmed it contains both arm64 and x86_64, a dynamic call to `csmGetVersion()` returned `0x06000001`, and `csmGetLatestMocVersion()` returned `6`. An externally generated arm64 binding then completed 100 cycles of revive/model/update/array/drop for each of the three preset Mocs and `leaks` reported a 0-byte leak; see `core-r5-probe.md` for details. The maintainer later approved pinning the minimal Core/header subset and real target bindings needed for product development under `vendor/cubism/5-r.5` and `bongocat-live2d`; the full ZIP, Framework sources, temporary universal dylib and inspector JSON still do not enter the repository. Native Windows ABI, native macOS Intel verification and second-machine review remain unfinished.

The download page requires downloaders to first read and agree to the Live2D Proprietary Software License Agreement and the Live2D Open Software License Agreement, and states that downloading or starting the software constitutes agreement. Therefore AI, CI, bootstrap scripts and build scripts must not tick the agreements on the maintainer's behalf, bypass the download page or fetch the ZIP automatically.

## 2. Core Binary Matrix

R5 `Core/README.md` and `Core/RedistributableFiles.txt` give the following first-release-related capabilities:

| Rust target               | R5 Core artifact                                                                                       | Disposition                                                      |
| ------------------------- | ------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------- |
| `x86_64-pc-windows-msvc`  | `Core/dll/windows/x86_64/Live2DCubismCore.dll` and import `.lib`; plus MSVC 141/142/143 static variants | First-release candidate; verify DLL + import library first       |
| `i686-pc-windows-msvc`    | `Core/dll/windows/x86/` and MSVC 141/142/143 static variants; DLL calling convention is `__stdcall`    | **Outside product scope**; BongoCat does not build or ship x86   |
| `aarch64-pc-windows-msvc` | No desktop Windows ARM64 artifact; only an experimental UWP ARM64 DLL                                 | **Outside the final target set**; Windows on ARM uses x64 emulation, the UWP DLL is not a product Core |
| `aarch64-apple-darwin`    | `Core/lib/macos/arm64/libLive2DCubismCore.a`; plus macOS bundle/dylib                                  | First-release candidate; verify the architecture-specific static library first |
| `x86_64-apple-darwin`     | `Core/lib/macos/x86_64/libLive2DCubismCore.a`; plus macOS bundle/dylib                                 | First-release candidate; needs real Intel hardware and release-chain verification |

Only the Core files listed in `RedistributableFiles.txt` are redistribution candidates under the Proprietary Software License, and they must be distributed in the unmodified form provided by Live2D. BongoCat does not modify them, repackage them into another library format or reverse-generate source from the binaries. Before choosing static or dynamic linkage, ad-hoc signing, update replacement, crash symbols and license files in the final installer must also be verified; Developer ID notarization is not in product scope.

## 3. License Gate

### 3.1 Core and Framework are two separate license boundaries

- Cubism Core uses the Live2D Proprietary Software License.
- Native Framework and Native Samples are Live2D Cubism Components and use the Live2D Open Software License; it is not an MIT/Apache/BSD-style permissive license.
- The official `NOTICE.md` contains `©Live2D`. Release notices, end-user terms and trademark presentation must form an explicit list after release licensing is confirmed.

BongoCat's Rust source must not copy, translate or mechanically port the Framework C++ implementation and then assume it is published under the repository's Apache-2.0 license. Until a written Live2D answer or legal review defines the boundary, Framework source may only be used to identify behavior to verify, not as material for a direct port. If a pure Rust motion/expression/physics/pose implementation cannot be completed within the license boundary, work must stop and obtain a clear written conclusion; a long-lived C++ business bridge must not be introduced silently.

### 3.2 Expandable Application is a release blocker

The Proprietary Software License classifies derived applications that "use or generate an indefinite number of models by adding or combining files/data" as `Expandable Application`. BongoCat supports continuous user import of custom models, so engineering must conservatively treat the definition as applicable.

The agreement states:

- Before releasing an Expandable Application, prior application must be made to Live2D and approval obtained;
- After approval, a separate Publication License Agreement for the Expandable Application must be signed;
- The exemptions for general users, educational institutions and small entities with annual sales below 10 million yen do not apply to Expandable Applications;
- Live2D reserves the final determination right.

Therefore, until a written Live2D conclusion is obtained:

- Non-public local technical verification and product implementation may continue;
- No BongoCat installer containing Cubism Core/Framework may be published;
- "Open source", "free" or the current revenue level must not be treated as an automatic exemption;
- Publication authorization is an explicit blocking condition: no installer containing Cubism artifacts is distributed before a written conclusion.

When contacting Live2D, the maintainer should confirm in one request:

1. Whether BongoCat's arbitrary user model import is an Expandable Application;
2. Whether an Apache-2.0 open-source Rust application may call Core through the original C API;
3. Which specifications or Framework behavior may be used as implementation basis when independently implementing model3, motion, expression, physics and pose;
4. How Windows DLL/import library and macOS static library are published, signed and updated;
5. Which licenses, notices, end-user protection terms and attribution must ship with the source, installer and application UI;
6. Subject, fees, territory, distribution channels and version-update terms of the Publication License Agreement.

## 4. Controlled Acquisition

After legally obtaining the SDK, run this flow:

1. The maintainer personally reads and accepts the two agreements then in effect on the official page and downloads the pinned version; the current file is `CubismSdkForNative-5-r.5.zip`.
2. The complete ZIP is kept in a controlled development directory outside the repository, not committed to Git, not copied to CI cache or public artifacts.
3. Run `python3 tools/inspect-cubism-sdk.py /absolute/path/CubismSdkForNative-5-r.5.zip --expected-sha256 7ff3a4bbc19c0a8728965aa522ab77eb11b252916453e68a8a78d3b71188bb12`.
4. The first verification records the ZIP SHA-256, Core version and path/size/hash of each target file, and is rechecked by another maintainer or an independent machine.
5. The maintainer selects the minimal Core/header subset the product needs from the verified ZIP, keeps the original file bytes, and runs `tools/cubism-bindgen` using the header SHA-256 from the inspector report; the maintainer-approved bindings are pinned under `bongocat-live2d/src/sys` and are not regenerated at build time.
6. A second maintainer independently generates with the recorded bindgen/libclang/target configuration and compares the output/config hash, then runs the compile/link/ABI smoke for the corresponding Core; see `binding-generation.md`.
7. The current expected SHA-256 is written into this document; later runs use `--expected-sha256` to reject drift, and second-person or second-machine review remains pending.
8. The release stage then designs Core copying into the installer, notice generation and signing; build and CI stay offline by default.

The inspector only reads the ZIP central directory and the needed files and computes hashes; it does not extract files, accept licenses or use the network. It rejects path traversal, absolute paths, backslash paths, duplicate paths, symlinks, encrypted entries and abnormally expanded archives, and verifies that the key Framework files belong to the pinned R5 Git tree as described in `cubism-framework-behavior-sources.md`.

## 5. Evidence Still Required

The following items are not done and cannot be replaced by version/license documents:

- The current official ZIP SHA-256 is recorded; second-source review is still pending;
- A reproducible raw binding contract is established and real r.5 macOS/Windows target bindings are pinned in the product crate; macOS arm64 Core/model and Windows x64 Rust cross-check passed, but two-person review, native Windows x64 link/ABI and native macOS x64 ABI smoke are still missing;
- macOS arm64 completed real Core loading, version query, consistency/model/drawable/offscreen arrays for the three preset Mocs and 100-cycle destruction; Windows x64 and macOS x64 are still pending;
- An authorized model fixture containing non-zero r.5 offscreen/enhanced rendering data is missing;
- The basis for independent Rust implementations of motion, expression, physics and pose, and a written licensing conclusion;
- A written Live2D answer on BongoCat's Expandable Application and public release method;
- An audit of Core, license, notice, signing and updating in the final installer.

## 6. Sources

- [Cubism SDK for Native download](https://www.live2d.com/en/sdk/download/native/)
- [Live2D Proprietary Software License Agreement](https://www.live2d.com/eula/live2d-proprietary-software-license-agreement_en.html)
- [Live2D Open Software License Agreement](https://www.live2d.com/eula/live2d-open-software-license-agreement_en.html)
- [Cubism SDK Release License](https://www.live2d.com/en/sdk/license/)
- [Cubism Native Framework 5-r.5 release](https://github.com/Live2D/CubismNativeFramework/releases/tag/5-r.5)
- [Cubism Native Samples 5-r.5 release](https://github.com/Live2D/CubismNativeSamples/releases/tag/5-r.5)
