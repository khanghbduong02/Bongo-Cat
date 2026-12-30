# ADR-0026: Update Helper Replacement Boundary

Status: Superseded by ADR-0029 (2026-09-13)

## Background

ADR-0021 through ADR-0025 already constrain the manifest, artifact URL, download and staging to immutable, verified project types. They do not authorize a network worker, GPUI or installer to write into running product files. Leaving this boundary implicit in a later helper would let path substitution, partial replacement, privilege expansion and rollback downgrades bypass the existing signing and anti-rollback conclusions.

## Threat Model

- Untrusted input includes the update endpoint, manifest transport, artifact bytes, staging directory contents, product directory contents, environment variables, the current working directory, and user-modifiable registry/launch arguments.
- Trusted input includes only the environment compiled into the current app, target/arch, trust key, current installation root, and the release identity, exact length, digest and staging file passed through the VerifiedArtifact read-only accessor. Private keys, endpoint configuration and arbitrary user configuration do not enter the helper.
- The helper runs with the same permissions as the app, under the current user; it must not request elevation, install a service/driver, write to HKLM, modify another user's profile, or use Development/Production user data directories as product replacement source/target.
- An app/helper/staging file replaced, deleted or locked by an attacker must fail closed and keep the known working product, rather than retrying another path or launching an unknown binary.

## Decision

- The update helper is an independent, platform-scoped Rust owner, not part of bongocat-update, runtime or GPUI. It starts only after the app has completed the shutdown coordinator's steps: stop frame tick, input, runtime, config flush, audio/renderer/overlay release; the app must wait for the helper acknowledgement or report the update as not installed. The helper does not accept raw URLs, manifests, targets, versions, install directories or shell command-line replacement requests.
- The installation root passed by the caller must equal the platform-fixed current-user product root. On Windows this is `$LOCALAPPDATA\Programs\BongoCat`, and on macOS it is the current signed `.app` bundle; the helper re-resolves the root before writing, rejects reparse points/symlinks/non-directories and any payload whose target/arch does not match the current one. It never derives the installation path from StorageLayout's config, state, models, backups, logs or updates root.
- The helper accepts only the single staging file completed by the same-environment UpdateDownloadCoordinator, rechecks regular-file identity, ownership, absence of links, exact byte length and SHA-256, and performs the corresponding OS package signature/integrity verification. Each unpacked product file must stay in a private same-volume work directory; links, absolute paths, path traversal and any existing uninstaller are rejected; archive entries may not be written directly into the product root.
- Replacement uses prepare -> validate -> commit: first create a fresh private candidate directory on the same volume as the product root, validate the candidate's target/arch, required resources, OS signature and executable launchability; then atomically rename the current root to a unique rollback directory and atomically rename the candidate to the current root. No prepare/validate/commit failure may delete the current root. After commit, a launch failure, health timeout or explicit failure acknowledgement must atomically restore the rollback directory within the same helper invocation; the rollback directory is deleted only after a success acknowledgement.
- Only one helper is allowed per installation root at a time. Lost lock/pid ownership, a parent process that has not exited, a timeout, an unexpected child process or an ambiguous recovery state all stop replacement and keep a diagnosable anonymous failure code. The next launch may recover one of the two fixed sibling roots, current/rollback, only after verifying its signature and target; it must not guess, merge or scan other directories.
- The helper does not use the network, parse JSON, check for updates, or log URLs, paths, keys, artifact content or signing material. Logs record only the stable replacement phase/error code, environment, target and release sequence; retention follows the application diagnostics contract. The Windows NSIS installer remains for initial/explicit per-user packaging only and does not become a background update executor.

## Verification

- Platform contract tests cover rejection of raw input, root/staging link substitution, path traversal, cross-environment, cross-target, invalid signature, concurrent helper, parent alive, prepare failure, atomic commit failure, launch/health failure rollback and cleanup after success.
- Windows 10 1903+ and Windows 11 verify lock, upgrade, rollback, no leftovers after uninstall and Development/Production data preservation under a non-administrator profile; macOS 12+ verifies the ad-hoc signed bundle, quarantine, rollback and data preservation. Developer ID notarization and Authenticode are out of product scope.
- Power-loss/kill fault injection restarts at every prepare/rename/acknowledgement point and asserts that only a complete verified current or rollback product ever starts, and that user data is never deleted.

## Later Boundaries

This ADR does not implement the helper, OS signature verification, archive format, health protocol, endpoint, public key or release hosting. Each implementation needs independent platform code, automated tests and on-device evidence; until the verification above passes, update installation and stable release may still not be claimed complete.
