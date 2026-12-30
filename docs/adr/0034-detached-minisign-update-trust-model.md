# ADR-0034: Detached Minisign Update Trust Model

Status: Accepted (2026-09-14; the manifest shape in §3 was revised the same day, see the revision note in that section)
Supersedes: the update library and signing parts of ADR-0029 (the original text remains as historical record)

## Context

ADR-0029 replaced the update stack with `self_update 1.3.0`, whose trust model is a zipsign ed25519 **archive-embedded** signature.
After the change, two problems surfaced. Both are "missing capabilities" rather than "implementation defects", and both were confirmed by reading the source:

1. **zipsign can only sign `.zip` and `.tar.gz` files.** `self_update`'s `detect_archive()` decides the
   archive type by extension. A bare `.exe` or `.dmg` falls into `ArchiveKind::Plain(None)`, and `verify_signature()` directly returns
   `Error::NoSignatures`. The update artifact the product publishes on Windows is exactly that NSIS installer `.exe`.
   Once `verifying_keys` is non-empty, **Windows verification must fail**; without configured keys, nothing is verified.
2. **`self_update`'s replacement semantics do not fit system installers.** Upstream `src/lib.rs:302` states explicitly that
   system installers such as `.deb` / `.msi` are outside replace-and-verify semantics and callers must pass them to
   `dpkg -i` / `msiexec /i` themselves. The same applies to the NSIS `.exe`: using an installer to replace `bongocat-app.exe` semantically
   means replacing the application itself with an installer. zipsign would force Windows to build its own
   "download → verify signature → run installer silently → restart" orchestration.

At the same time, maintainers fixed the artifact shape: macOS is `.dmg` + `.app.tar.gz`, Windows is only `.exe`, and
each platform adds only one `.sig`, with no other files. This is exactly Tauri's detached minisign signature model.

The complete record of the research process and conclusions is in `docs/update-signing-guide.md` (explanatory document, not normative).

## Research conclusions

Verified (2026-09-14, by reading `cargo-packager 0.11.8`, `cargo-packager-updater 0.2.3` and
`minisign 0.7.9` source, without performing any real signing or real update):

- **The signing side is already in the dependency graph.** `cargo-packager 0.11.8` exposes `pub mod sign`:
  `generate_key`, `save_keypair`, `sign_file`, `sign_file_with_secret_key`, `SigningConfig`;
  its `minisign 0.7.9` is already brought in by `cargo-packager`. **The signing tool and artifacts come from the same crate**,
  so there is no "two tools evolving separately" drift surface.
- **`cargo-packager-updater 0.2.3` is the consumer side from the same project**, covering the full chain from manifest fetch → version comparison →
  download → signature verification → install, and **it includes the Windows install step**: `UpdateFormat::Nsis` uses
  PowerShell `Start-Process` to run the downloaded installer, then calls `std::process::exit(0)`;
  `UpdateFormat::App` replaces the whole macOS bundle. This is the half ADR-0029 was missing.
- **Signature verification happens before installation.** `Update::download()` calls
  `verify_signature(...)` right after reading the payload, and `install()` only accepts verified bytes. On failure it returns and never enters install.
- **The manifest has two shapes** (`RemoteReleaseData`, `#[serde(untagged)]`): *dynamic* (top-level
  `url`/`signature`/`format`, one manifest per target) and *static* (`platforms` map,
  keyed by `<os>-<arch>`). The dynamic shape has no per-platform entry, so **it cannot report a target miss**.
- **`WindowsConfig { install_mode: Quiet }` → NSIS arguments `["/S", "/R"]`**; `installer_args: None`
  adds no arguments. `/S` is silent, `/R` asks the installer to restart the application after it finishes — the Windows path depends on it because the library
  calls `exit(0)` itself.
- **`SigningConfig.private_key` is base64 text, not a path** (`decode_private_key` base64-decodes first and then parses the minisign `SecretKeyBox`),
  so a CI secret can be passed in whole without writing it to disk first.
- **minisign and zipsign are cryptographically incompatible**: minisign pre-hashes with BLAKE2b-512 and compares an 8-byte key ID,
  while zipsign uses SHA-512. Changing the model changes the trust model, not just the wrapper.
- **`Config.pubkey` is a single `String`**: verification supports only **one** public key, with no multi-key any-of semantics.

## Decision

### 1. Replace `self_update` with `cargo-packager-updater`, keeping the external contract of `bongocat-update`

Use `cargo-packager-updater =0.2.3` (`default-features = false`, only `rustls-tls`).
The public surface of `bongocat-update` is unchanged: `ReleaseConfiguration`, `ReleaseChannel`,
`UpdateTargetTriple`, `UpdateRuntime::{check, install, restart}`, `UpdateError`,
`UpdateOutcome`, 14 stable error codes and 10 anonymous counters. (The error-code catalog grew to 14 on 2026-09-15: `ReleaseFetchFailed` originally covered both "cannot fetch release information" and "fetched but cannot parse"; ADR-0035 split these into two codes. The new code is backward compatible; see "Results of the first run against the real endpoint" in that ADR.)

The library's `Error` (`#[non_exhaustive]`), `Config`, `semver::Version` and `Url` are all mapped to project-owned types
and do not appear in `diagnostics.rs` or the app/UI protocol; unrecognized library variants degrade to
`update_internal_failed`, and library text never enters diagnostics exports.

### 2. Trust model: detached minisign signatures, fail closed when the key is missing

`RELEASE_SIGNING_KEY: Option<&str>` holds **base64 minisign public-key box text** (that is,
the contents of the `.pub` file written by `cargo packager signer generate-key`). The versioned file
`release-trust/app.pub` is the single source of truth and is embedded at compile time with `include_str!`
(key ID `DF5E2C9D255DD85E`), so `UpdateRuntime::is_available()` can be true in Production builds.
If the public-key file is missing, empty, or whitespace-only, the build or runtime gate fails and never silently accepts unsigned payloads; runtime returns
`update_signature_key_missing` **before making any request**, and the system menu does not show
"Check for updates" without a valid public key.

This gate is a deliberate second line of defense. The library fails on an empty `pubkey` by failing to decode (`Error::Base64` /
`Minisign`), so it is fail-closed rather than the fail-open `self_update` recorded in ADR-0029; but the project keeps
its own gate because it produces a stable, path-free error code instead of a library error.

### 3. One shared manifest, static shape

Runtime requests `releases/latest/download/latest.json`, and the manifest uses the library's **static** shape: top-level
`version` plus a `platforms` map keyed by `<os>-<arch>`, each entry containing `url`, `signature`, `format`.

`crates/bongocat-packaging` still **writes one fragment per target** (`<os>-<arch>.json`), because each build
job can only declare the payload it produces; before release, the same tool merges fragments into
`latest.json` with `--merge-manifests`. Merging lives in the packaging tool rather than CI for the same reason as packaging itself: the manifest shape and asset names must be owned in
one place, and the workflow only calls the tool.

Platform key spelling must match the library's `get_updater_target()` / `get_updater_arch()` — `macos`, not
`darwin`, and `aarch64`, not `arm64`. The fragment's file name is that key, and merging validates that it belongs to a published target;
a misspelled file name fails the release instead of producing an entry no host can match.

> **Revision (2026-09-14, same day):** This section originally decided "one manifest per target, dynamic shape", to
> avoid cross-job merging. The product requires a fixed check address of `.../releases/latest/download/latest.json`, and under a single
> file name three jobs would overwrite each other, leaving every platform with the same payload. Therefore it must change to a shared manifest + merge.
> The platform gate consequently returns to the manifest: `UpdateErrorCode::NoMatchingAsset` becomes reachable again (it is hit when a release omits a
> platform key). The fragment shape is unchanged; it is only demoted from "manifest read by runtime" to "merge input".

### 4. Update payload: bundle archive on macOS, published installer reused on Windows

| target | update payload | signature |
| --- | --- | --- |
| `aarch64-apple-darwin` / `x86_64-apple-darwin` | `BongoCat-<version>-<arch>.app.tar.gz` (`aarch64` / `x64`), archive root `BongoCat.app/` | `.app.tar.gz.sig` |
| `x86_64-pc-windows-msvc` | published NSIS installer `BongoCat_<version>_x64.exe` | `.exe.sig` |

The macOS archive is produced by `crates/bongocat-packaging` from the finished `.app` with `tar` + `flate2`;
`follow_symlinks(false)` keeps symlinks inside the bundle. The library drops the archive root entry under `UpdateFormat::App`
and installs the rest under the bundle path, so the archive root **must** be `BongoCat.app/`.

- Addendum (2026-09-28): the target triple was removed from the payload name. The macOS payload used to be called
  `BongoCat-<version>-aarch64-apple-darwin.app.tar.gz`; it is now
  `BongoCat-<version>-aarch64.app.tar.gz` (Intel side is `x64`). Removing the platform suffix weakens none of this ADR's
  conclusions: the payload is named by the manifest URL, the library does not match by asset name, so naming only has to be stable and readable;
  the file can only appear on the platform it belongs to, repeating the platform name tells the reader nothing, and the extension already separates it from the Windows
  installer. The Homebrew tap cask reads the name from the same `url` line, so it needs no separate sync.

`.dmg` is **not** an update payload: it is the manual install path (drag into `/Applications`), and the library cannot install it.

### 5. Signing happens inside `crates/bongocat-packaging` and is the last step

The signing key is injected through `SIGNING_PRIVATE_KEY` / `SIGNING_PRIVATE_KEY_PASSWORD`,
the same shape as the existing `BONGOCAT_MACOS_SIGNING_IDENTITY` — **a credential injection point, not a hidden build step**.
When unset, signing is skipped, so local builds produce only the bundle and installer, not update assets.

The key pair is generated once by the **same entry point**: `just keygen <file>` (`crates/bongocat-packaging`'s
`--generate-signing-key`). It calls `generate_key` / `save_keypair` in the same exactly pinned `cargo-packager`,
so no global `cargo install` is required; after generation it explicitly restricts the private key to `0600` and prints the public-key
line for `release-trust/app.pub`. Generation is an offline operational action and does not run in CI.

The release workflow conversely **asserts** that the production build was signed: the job fails directly if the secret is not configured,
and after packaging it verifies that the payload, `.sig` and manifest exist and have the right shape. This removes silent failures such as
"publishing a batch of artifacts nobody can update from".

Ordering matters: signing must happen last, because the minisign signature covers the exact released bytes; renaming, recompressing, or
`strip`ping after signing invalidates it. Manifest URLs are therefore written after signing (the payload file names are already fixed).

### 6. Retire `self_update`-specific capability tests and pin the real signing/verification pair instead

`archive_layout_capability.rs`, `local_install_rehearsal.rs` and
`multi_file_install_capability.rs` pinned `self_update`'s `Extract` / `MoveAll` /
`backends::custom` primitives, and retire together with that library.

The replacement `release_manifest_capability.rs` runs a loopback HTTP server with
**both `cargo_packager::sign::sign_file` (the signer used in production) and `cargo-packager-updater` (the verifier the app actually
runs)** together, covering: the shared manifest and its `<os>-<arch>` platform-key lookup, tampered payloads,
payloads signed with an unknown key, an empty public key, and (on macOS) whole-bundle replacement.

Cross-crate manifest shape consistency is not checked by regex-matching source; instead, `crates/bongocat-packaging`'s merge tests
feed **the `latest.json` it writes into the update library's own read type** (`cargo-packager-updater` as a dev dependency),
so a shape mismatch fails here rather than on a user's machine. `tools/tests/test_update_release_contract.py`
covers the other half: asset names and platform keys must match what runtime declares.

### 7. GitHub proxy fallback for the update source (added 2026-09-15)

Direct GitHub access is unstable in some regions, so an update run tries proxy sources in a fixed order when requesting the shared manifest
(`<proxy>/https://github.com/.../releases/latest/download/latest.json`):

1. `https://cdn.gh-proxy.org`
2. `https://v6.gh-proxy.org`
3. `https://axisnow.gh-proxy.org`
4. `https://v4.gh-proxy.org`
5. `https://gh-proxy.org`
6. The official GitHub source (fallback, no prefix)

A source is **usable** by the same rule the library uses for an endpoint: the request returns a success status **and** the body can be
deserialized by the update library as a manifest for this release pipeline (the static shape in §3). A timeout, network error, HTTP error, or
unparseable content moves on to the next source; if all fail, the last error is reported and the error-code catalog is unchanged.
`NoMatchingAsset` (manifest readable but has no entry for this platform) does not trigger fallback — all sources serve the same
release assets, changing source cannot change the answer, and that diagnostic must reach the user unchanged.

A successful proxy applies across the whole update: `cargo-packager-updater 0.2.3`'s `Update.download_url` is a public
field, and runtime rewrites the official GitHub URL from the manifest to
`<proxy>/<official-url>` before downloading; the rewrite only applies to URLs with an HTTPS scheme and the host `github.com`,
so already-proxied URLs (whose host is the proxy) are not prefixed again, and non-GitHub URLs are untouched. A run where the official source
succeeds performs no rewrite. `release_page_url` (the page for manually reading the changelog) is not part of transport and
is not rewritten.

A single manifest request has its own 30-second bound (`UPDATE_MANIFEST_REQUEST_TIMEOUT`), below the payload
transfer bound of 1800 seconds (`UPDATE_REQUEST_TIMEOUT`): sources are tried serially, and a black-hole connection that used
the transfer-level timeout would block every later source for 30 minutes. Once a source succeeds, the timeout is restored
to the transfer-level bound on `Update.timeout` before downloading.

The trust model is unaffected (§2): a proxy only forwards with a URL prefix. It can stall a run, return a stale or forged
manifest, or point downloads elsewhere, but it cannot forge a minisign signature, so tampered content never reaches the install step;
the "old but validly signed" downgrade risk is the existing risk in §Open verification item 5, and proxying does not change it. This fallback is pinned by
unit tests in `runtime.rs` (proxy list order and literals, exact proxy endpoint shape,
per-source attempts / stop at first usable / official fallback / report last error when all fail, `NoMatchingAsset` short-circuit, download URL
rewrite idempotence and scope, timeout bounds). Windows and macOS run the same platform-independent code.

## Superseded capabilities and losses

The capabilities retired in ADR-0021 / ADR-0022 / ADR-0025 / ADR-0026 follow ADR-0029's record (detached manifest
signature, manifest v1 strict schema and 1 MiB limit, `https_only` / no redirects / 15s deadline /
accept 200 only / no transparent compression, standalone update helper, `updates/` directory 0700 and atomic writes).
Relative to ADR-0029, this implementation change adds the following losses, recorded here so they are not mistaken for still valid later:

| capability | state at ADR-0029 | current state |
| --- | --- | --- |
| archive integrity check (`checksums` feature, using per-asset sha256 published by GitHub) | present, though upstream states it is only an integrity check and cannot replace signing | **no replacement**. `UpdateErrorCode::ChecksumMismatch` has no producing path (`diagnostics.rs` notes this) |
| per-platform asset matching (`asset_for` matches asset names by triple) | present | **no replacement**. Platform selection is now by `<os>-<arch>` key in the manifest rather than by asset name; `UpdateErrorCode::NoMatchingAsset` therefore remains reachable (hit when a release omits a platform key) |
| public-key rotation window | **no replacement** (zipsign at least had any-of multi-key semantics) | **weaker**. `Config.pubkey` is a single public key, with no key ID allowlist and no expiry concept |
| monotonic `release_sequence` anti-downgrade | **no replacement**, semver comparison only | same, unchanged |
| archive-embedded signature (signature travels with the artifact, no extra asset) | present | changed to a **detached** `.sig`: one extra file per signed artifact (exactly the shape maintainers requested) |

Two more behaviors are decided by the library, not chosen by the project, and are recorded here too:

- The library calls `minisign-verify`'s `verify(data, signature, allow_legacy = true)`, so it **accepts both**
  minisign legacy (non-prehashed) signatures and not only the prehashed signatures produced by `cargo-packager`.
  This is a wider acceptance surface than `allow_legacy = false`.
- Before verifying, it `read_to_end`s the entire payload into memory. The current payload size (around a hundred MB) is acceptable, but this is
  a resident-memory path that grows with the artifact.

## Accepted residual risks

- **The Windows install path was not verified on this machine.** This machine is macOS. `install_mode = Quiet`'s
  `/S` silent switch, `/R` restart semantics, and the feasibility of "installer replaces in-use files" all come from reading source,
  and have not run on real Windows. Per-user NSIS installation needs no elevation, which matches the premise of `Quiet`.
- **The CI secret for the release private key and the real release pipeline are not yet verified.** The client already embeds the public key
  (`DF5E2C9D255DD85E`), but the repository cannot know whether `SIGNING_PRIVATE_KEY` /
  `SIGNING_PRIVATE_KEY_PASSWORD` are set on GitHub. When unset, the release workflow actively fails at
  "Require the update signing key"; this is deliberate: publishing without a usable key is
  worse than a failed release. Real signing, upload, download, and installation still require a complete release to confirm.
- **minisign private keys have no passphrase protection by default.** `generate_key(Some(String::new()))` produces a private key as plaintext
  base64; `SigningConfig.password` only matters if a passphrase was set at generation time. Offline backup, permissions
  (`0600`) and rotation of keys remain operational responsibilities, not code guarantees.
- **Signing and verification have never run on a real release.** All evidence comes from loopback fixtures and source reading.
- **Manifest merging is a project-owned step added here.** The update library only consumes one manifest and offers no merge; the shared
  `latest.json` is generated by `crates/bongocat-packaging --merge-manifests`. It is project code, so its correctness
  (version consistency, valid platform keys, duplicate-key rejection) is guaranteed by project tests, not upstream.

## Verification

Completed (2026-09-14, this machine macOS 26.5 / aarch64):

- `cargo fmt --all --check` passes.
- `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` has zero warnings.
- `cargo test --locked -p bongocat-update`: 17 unit tests + 8 `release_manifest_capability`
  tests pass, including shared manifest naming, platform-key lookup, and target-independent endpoint assertions.
- `cargo test --locked -p bongocat-packaging`: 12 unit tests pass, including the merged output being successfully deserialized by the update library's own read
  type, and rejection of version mismatch / invalid platform keys / empty input.
- `python3 -m unittest discover -s tools/tests` all passes, including the manifest asset-name consistency contract and
  the dependency-policy target consistency contract.
- End-to-end smoke: ran `just manifest` with three fragments; the produced `latest.json` contains `version` and three
  `platforms` keys, with Windows entry `nsis` and macOS entries `app`.
- Dependency graph: `self_update`, `zipsign-api`, `ureq`, `sha2`, `semver` have been removed from workspace dependencies and
  `Cargo.lock`; the obsolete `ed25519-dalek` declaration was deleted too. `cargo update` has no pending changes.
- Signer and verifier interoperability is pinned by actual runs in `release_manifest_capability.rs` (**real key pair generated,
  real signing, real verification**, just over loopback instead of GitHub).

## Open verification items (must not be treated as confirmed)

1. **Real release pipeline**: downloading, verifying, and installing from a real GitHub Release has not run.
   - Addendum (2026-09-15): **manifest fetching has now run against the real endpoint**. The conclusion is that the endpoint is occupied by an old artifact —
     `releases/latest/download/latest.json` returns 200, but its content is an old Tauri version's updater manifest
     (platform keys `darwin-*`, entries missing the `format` this library requires, signature from a Tauri private key), so the client fails deserialization before
     platform lookup. Download, verification, and installation still have not run; there is no usable new-pipeline release online yet. Investigation details, diagnostic granularity fixes,
     and new capability tests from this are in ADR-0035's "Results of the first run against the real endpoint".
2. **Windows**: silent installer install, `/R` restart, replacing in-use executables, and rollback on install failure have not been tested on real hardware.
3. **`.app` uses ad-hoc codesign**: the project has no Developer ID signing certificate, and signing and notarization are not
   release gates. The update archive directly contains the final ad-hoc signed bundle.
4. **Key rotation**: under the single-public-key model, changing keys first requires publishing a version that "knows the new key"; otherwise the update chain for installed users
   breaks. The rotation process has not been designed.
5. **Downgrade attack**: still only semver comparison. The manifest is protected by HTTPS, but an attacker who can replace the manifest
   can point the client at an **old yet validly signed** payload.
6. **Memory use**: the library reads the entire payload into memory before verifying; peak memory for large artifacts has not been measured.

## Follow-up boundaries

This ADR does not implement an endpoint configuration UI, public-key injection automation, an update worker, update UI, or failed-startup recovery.
Until open verification items 1 and 2 are done, update functionality or a stable release must not be called complete.
