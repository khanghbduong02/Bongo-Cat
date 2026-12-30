# ADR-0021: Signed Update Manifest Trust Boundary

Status: Superseded by ADR-0029 (2026-09-13)

> Later revision (2026-09-23): this document has been superseded by ADR-0029 and then by
> ADR-0034. The current update targets are Windows x64, macOS aarch64, and macOS x64;
> native Windows ARM64 was retired by ADR-0033.

## Context

BongoCat lists automatic/manual updates as a launch feature, but the legacy updater uses an
HTTP endpoint, frontend-embedded credentials, and legacy payloads, and cannot enter the new
architecture. Before downloading and installing, an independent, offline-verifiable trust
boundary must exist; otherwise the network client, settings UI, and high-privilege installer
would each interpret version, target, hash, or signature on their own, producing inconsistent
security judgments.

Development and Production builds must not share a mutable channel either. Windows
supports only x64/ARM64, and macOS supports Intel/Apple Silicon; Windows ARM64 remains a
release blocker until official desktop Cubism Core is available, rather than being bypassed
by the update manifest.

## Decision

- Add a platform-independent `bongocat-update` crate that forbids `unsafe`. It only performs
  manifest, signature, version, target, and artifact integrity verification; it does not
  access the network, write files, launch installers, or hold runtime or UI state.
- Manifest v1 uses strict `snake_case` JSON and detached Ed25519 signatures. The client
  first strictly verifies the signature over the received raw manifest bytes and only then
  deserializes; unknown fields, non-v1 schema, payloads over 1 MiB, and invalid JSON are all
  rejected.
- The manifest always contains the Development/Production channel, a SemVer release, the
  minimum upgradeable version, a monotonic `release_sequence`, a Unix publish time, and 1 to
  8 artifacts. Each artifact carries its target triple, arch, HTTPS URL, byte length, and
  lower-case SHA-256; only the four established Windows/macOS target/arch combinations are
  accepted.
- The verifier is constructed from the immutable build environment, current target, current
  version, installed release sequence, and compile-time trusted public key set. Public keys
  are bound to a stable key ID, environment channel, and sequence validity window; unknown,
  cross-environment, duplicate, or out-of-rotation-window keys are rejected. Private keys
  never enter source code, build artifacts, or runtime configuration.
- A manifest sequence lower than the installed value, or a new version without a higher
  sequence, is treated as a downgrade attack. When the current version is below the
  manifest's minimum upgradeable version, in-place update is not attempted; the same or an
  older version only returns up-to-date and produces no install candidate.
- The highest verified sequence per environment is stored separately by
  `bongocat-update::UpdateSequenceStore` from the immutable `StorageLayout` as
  `updates/update-sequence.json` v1, not in the user config or window state transaction. The
  state always contains the channel and highest sequence; a same-directory lock serializes
  writers, and writes use same-directory atomic replacement followed by read-back
  verification. Unknown fields, non-v1, cross-environment, symlinks, corruption, or a lower
  sequence all fail closed, never resetting or overwriting existing state. Unix enforces
  `0700` when creating or reopening `updates/`; Windows keeps the user profile ACL as the
  equivalent privacy boundary.
- Successful verification only returns project-owned immutable `VerifiedUpdate`/
  `VerifiedArtifact` values with private fields and read-only accessors. Third-party URL,
  SemVer, signature, or digest types do not enter the public API. The download layer must
  verify exact length and SHA-256 while streaming into a `VerifiedArtifact`, and may not
  enter the install stage before that passes.
- `UpdateVerificationSession` creates the verifier and the current environment's sequence
  store as a pair: it reads the highest sequence on open and records a new sequence only
  after signature verification and strict manifest validation succeed; both `Available` and
  `UpToDate` count as successful verification and immediately update the session's rollback
  floor. A failed verification must not create or advance state; this session does not
  access the network, download, or launch an installer.
- The public schema and accept/reject fixtures live in `shared/update/`. The signed transport
  envelope, endpoint, download resume, OS package signing, installer privileges, and
  rollback belong to separate follow-up contracts.

## Dependencies and replacement boundaries

- `ed25519-dalek = 3.0.0` (BSD-3-Clause) provides pure-Rust Ed25519 strict signature
  verification; the default zeroize feature is disabled and only the fast tables required by
  the verifier are enabled. The maintenance repository is dalek-cryptography, Rust 1.85+.
- `sha2 = 0.11.0`, `semver = 1.0.28`, and `url = 2.5.8` are current stable versions, licensed
  MIT OR Apache-2.0, and support the project's Rust 1.97. They sit only at the digest,
  version, and HTTPS parsing boundaries respectively.
- `bongocat-config` is a platform-independent workspace dependency that only provides the
  immutable `StorageLayout` and `BuildEnvironment` used to anchor the update sequence under
  the current environment's `updates/` root; it does not expose configuration content,
  platform handles, or UI types to the update verifier.
- All these dependencies are wrapped by `bongocat-update`; if they stop being maintained,
  the implementation can be replaced without changing the app/runtime/UI public protocol.
  Manifest algorithm or field changes still need a new schema/ADR and cannot be silently
  replaced within v1.

## Verification

- Unit tests use fixed test private keys to cover valid signatures, tampering, environment
  mismatch, public key rotation windows, sequence downgrade, minimum version, target/arch
  mismatch, duplicate target, unknown fields, HTTP URL, artifact length/hash, and read
  failures.
- Draft 2020-12 gates validate the shared accept/reject fixtures; Rust tests sign and parse
  the same valid fixture to prevent schema/implementation drift.
- The full workspace runs format, strict Clippy, tests, and release check on macOS, Windows,
  and Ubuntu; dependency policy continues to cover licenses and registry sources.

## Follow-up boundaries

Next, establish the environment-bound endpoint and the 24-hour automatic/manual check
schedule, then implement bounded download, cancellation, temporary file cleanup, platform
installers, OS signature verification, and failure rollback. Without that evidence, update
functionality or a stable release cannot be claimed complete.
