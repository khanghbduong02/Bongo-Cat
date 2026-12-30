# ADR-0008: Application Identity and Isolated Storage Environments

Status: Accepted
Date: 2026-08-28

## Context

BongoCat needs a stable application identity, while development builds must not read,
overwrite or lock the user's production data. Legacy configuration fields and storage
layouts are no longer compatibility targets for the new application, so the new
configuration can directly use clear, consistent Rust domain naming.

Relying only on `debug_assertions` or mutable command-line arguments to choose the data
directory lets a wrong build access production data. Isolating only `config.json` is also
not enough: models, backups, logs, locks and other mutable files can still contaminate
each other.

## Decision

BongoCat's Bundle ID is fixed as:

```text
com.ayangweb.bongo-cat
```

Build artifacts carry an immutable `BuildEnvironment`:

```text
Development
Production
```

Cargo commands run directly in the workspace select Development by default; a Production
build/package must explicitly enable the `bongocat-app/production` Cargo feature.
Environment selection does not depend on process environment variables; after startup the
application cannot switch environments through CLI, environment variables or settings.
Packaging's `--environment` is validated as a product CLI option only and mapped to that
feature. The official startup API resolves the data root only from the current platform
and the compile-time environment; it does not accept a caller-supplied `StorageLayout` or
path. Process-level tests that need an isolated temporary root must explicitly enable
`storage-test-injection`; that capability does not enter the default product CLI/API, and
the combination of a Production build with that feature fails at compile time.

The persistent data root directory is:

| Platform | Development                                                         | Production                                                         |
| -------- | ------------------------------------------------------------------- | ------------------------------------------------------------------ |
| Windows  | `%APPDATA%\com.ayangweb.bongo-cat\development\`                     | `%APPDATA%\com.ayangweb.bongo-cat\production\`                     |
| macOS    | `~/Library/Application Support/com.ayangweb.bongo-cat/development/` | `~/Library/Application Support/com.ayangweb.bongo-cat/production/` |

Both environments use the same directory structure and schema:

```text
<data-root>/
  config.json
  window-state.json
  models/
  backups/
  logs/
  updates/
  locks/
```

Locks, single-instance naming, diagnostics and update channels must also include the
environment identity. No environment may probe, read or fall back to another environment's
directory.

BongoCat does not read or import legacy Tauri/Pinia configuration. Configuration JSON keys
use `snake_case` uniformly and are named from current product domain semantics; no legacy
field aliases are kept.

The initial version is brand new; the current complete `config.json` and
`window-state.json` both start with `schema_version: 1`. Before the first official
release, new fields directly change the current v1, keeping no development intermediate
structures and implementing no migration, legacy data conversion or historical version
compatibility checks. The parsing boundary keeps the version field and rejects non-v1
data, avoiding silent rewriting of unknown formats. Only after the first official release
do later versions use the actually released v1 as the baseline to design ordered,
idempotent migrations separately.

The domain name `window-state.json` explicitly limits it to recoverable window state for
settings and overlay; it cannot serve as a general application state container.
Development-time legacy paths are not first-version compatibility inputs; the product does
not read, migrate to or fall back to them.

## Alternatives Considered

- Cargo profiles and `debug_assertions` were rejected: both describe the Cargo profile,
  not the immutable product environment. A release Development smoke and a release
  Production package must remain distinguishable.
- Build-metadata crates such as `vergen`, `shadow-rs`, and `built` were rejected: they
  expose Git, Cargo, Rust, and system metadata, but they do not own or enforce BongoCat's
  mutually exclusive Development/Production data-root semantics. Adopting one would retain
  the current custom mapping and validation while adding a dependency and lockfile
  surface.
- `cfg_aliases` was rejected because it only aliases conditions; the project can express
  the two states directly with one Cargo feature and `cfg`.
- A build script that reads an environment variable was rejected in favor of Cargo's
  native feature resolution. Cargo now owns the selection path and feature propagation;
  the remaining explicit `compile_error!` represents the required product invariant that
  Production cannot include storage test injection.

## Consequences

- The first launch of BongoCat generates a fresh configuration for the current
  environment.
- Development builds can safely use synthetic data and custom models without affecting a
  production installation.
- Legacy configuration directories and fields remain only as historical behavior
  references and do not enter the production dependency graph or release artifacts.
- User models can still be added through the verified explicit import flow; they are not
  discovered or moved automatically from legacy configuration paths.
- Direct workspace Cargo commands default to Development; a Production build/package must
  explicitly enable `bongocat-app/production`.
- A Production build cannot carry storage-root injection capability; process-level tests
  that need an isolated temporary data root must use a separate Development test artifact
  and explicitly enable `storage-test-injection`.
- Old schemas or intermediate data produced during development must be deleted and
  regenerated; they are not product compatibility inputs.

## Verification

- Test the Windows/macOS path resolver for both Development and Production, asserting
  that the roots differ and their internal relative structure is identical.
- A direct workspace `cargo check` succeeds and compiles as Development; enabling the
  `production` feature compiles as Production, and the combination of Production with
  `storage-test-injection` must fail.
- The default product arguments reject the storage test entry point; CI proves that the
  Production + `storage-test-injection` build fails.
- Write different sentinels in the two environments and, after restart, read only each
  environment's own data.
- Verify that locks, logs, backups, model directories and update channels have no
  cross-environment access.
- Verify that the release artifact's Bundle ID is exactly `com.ayangweb.bongo-cat`.
- Scan release dependencies and runtime logs to confirm there is no legacy Tauri/Pinia
  configuration probing.
- Scan product code to confirm there is no schema migration, field alias or legacy
  structure conversion path.
