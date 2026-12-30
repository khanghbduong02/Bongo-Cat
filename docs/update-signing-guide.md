# Desktop Application Update Signing: A Primer

> **Document nature: explanatory notes, not a normative source of truth.**
> This document only explains concepts and records research conclusions; it does not define the target architecture.
> Normative facts remain governed by `docs/technical-design.md` and `docs/adr/`.
> If a conclusion here is to become a project convention, it must first be written as an ADR (see §6.3).
>
> ---
>
> **Status update (2026-09-14): the conclusions in this document have landed.**
>
> The recommended option B (detached minisign signatures) in §0.3 has been adopted and implemented;
> the normative record is **`docs/adr/0034-detached-minisign-update-trust-model.md`**: the update
> library changed to `cargo-packager-updater 0.2.3`, the signing side calls
> `cargo_packager::sign` from `crates/bongocat-packaging`, the macOS payload is `.app.tar.gz`,
> the Windows payload reuses the NSIS installer, and each has its own `.sig`. The check address is
> `https://github.com/khanghbduong02/Bongo-Cat/releases/latest/download/latest.json`: **one shared
> manifest** (`platforms` maps each target's payload by `<os>-<arch>`), assembled before release by
> merging the `<os>-<arch>.json` fragments each build job writes with `just manifest`.
>
> Therefore, **wherever the text below describes "`self_update` + zipsign embedded signatures" as
> "the repository's current implementation", it refers to the ADR-0029 state at the time of writing
> (the morning of 2026-09-14), which is now retired**. §2.2, §4.1, §4.2, §5.2 and §5.3 are technical
> records of that state, kept as decision rationale and historical comparison; they no longer describe
> the current state.
> The implementation steps in §6.2 have been carried out; items completed in the §7 checklist can be
> matched to their implementation in §6.2.
> Items still unverified are governed by ADR-0034's "items to verify" — several entries in §8 here
> are covered by the loopback capability tests in `release_manifest_capability.rs` (real key pair,
> real signature, real signature verification).
>
> **Status update (2026-09-28): the macOS payload name dropped the target triple.**
> At the time of writing, the text assumed payloads must contain the full triple; that was a
> requirement of `self_update`'s `Release::asset_for`, which matched assets by asset name. That
> library has been replaced by `cargo-packager-updater`; payload URLs come from the manifest and are
> not matched by name. The payload names are therefore now
> `BongoCat-<version>-aarch64.app.tar.gz` / `BongoCat-<version>-x64.app.tar.gz`.
> The §5.2 requirement that "the asset name must contain the full triple" **was retired with the old
> library** and is kept in the body only as historical comparison.

Date written: 2026-09-14. Every "confirmed" conclusion comes from reading source code on this
machine; **no real signing or real update was ever executed at the time**; unverified items are
listed in §8.

---

## 0. Conclusions first

### 0.1 Your artifact shape does not match the repository's current state

The artifacts you describe are: macOS = `.dmg` + `.app.tar.gz`, Windows = a single `.exe`, with one
`.sig` per platform. That is **Tauri's model** (detached minisign signatures). At the time of
writing, this repository's implementation was **`self_update` + zipsign embedded signatures**
(ADR-0029, now retired); the two are incompatible. Three hard facts verified at the time:

| Finding | Evidence (local source) |
| --- | --- |
| Bare `.exe` and `.dmg` **cannot** be signed by zipsign, nor pass verification | `self_update`'s `detect_archive()`: only `.zip` and `.tar.gz` have an archive kind; **every other extension (including `.exe`/`.dmg`) falls into `ArchiveKind::Plain(None)`**; `verify_signature()` returns `Error::NoSignatures` directly for anything that is not zip/tar.gz |
| zipsign **does not produce** a `.sig` file; the signature is written inside the archive | The `zipsign-api` tar implementation base64-encodes the signature block and writes it as an **appended gzip member comment**; the zip implementation **prepends** the signature block to the archive. No separate signature file exists |
| `cargo-packager` (the packaging tool you already use) **already has** Tauri-style minisign `.sig` support | `pub mod sign` exposes `generate_key` / `sign_file` / `sign_outputs` / `SigningConfig`; `minisign 0.7` is already in its dependencies |

### 0.2 Using `.exe` on Windows is a guaranteed failure of the current implementation

Even setting signature format aside: `self_update`'s installation semantics are **replace yourself with
the download** (single-file mode replaces `bongocat-app.exe`; bundle mode swaps the whole `.app`).
Using an NSIS installer to replace `bongocat-app.exe` is semantically replacing the application itself
with an installer. Upstream states this plainly (`self_update-1.3.0/src/lib.rs:302`):

> `.deb` / `.msi` packages are a different shape entirely — hand the downloaded file to
> `dpkg -i` / `msiexec /i` yourself; the crate's replace-and-verify semantics do not apply
> to a system installer.

So "Windows has only one `.exe`" is equivalent to "Windows must do its own 'download → verify →
run the installer silently' flow". `self_update` does not provide that path; it must be orchestrated
by hand.

### 0.3 Recommendation (adopted on 2026-09-14; see ADR-0034)

**Use `cargo-packager`'s minisign signing (producer side) + `minisign-verify` (consumer side)**,
because it satisfies both your artifact constraints and the project rule of "do not reimplement a
generic mechanism": the signing tool is already in the dependency graph, `.app.tar.gz` and `.sig`
are produced by the existing tool, and no new toolchain is needed. The cost is writing a new ADR to
supersede the signing portion of ADR-0029, and implementing the "run the installer" installation
step separately on Windows.

> During implementation, the second cost turned out smaller than expected: the consumer side did
> not need to be built from scratch. **`cargo-packager-updater` belongs to the same project as
> `cargo-packager`**, and it provides `UpdateFormat::Nsis` (runs the downloaded installer) and
> `UpdateFormat::App` (swaps the whole macOS bundle), so the "run the installer" step does not need
> project code. The final plan switched the entire chain to `cargo-packager-updater` instead of
> attaching a minisign hook to `self_update`.

If you do not want to change the verification model, then option A (keep zipsign) applies: near-zero
cost on macOS, **but Windows must add a payload archive file**, which conflicts with your "do not
introduce other files" constraint. See §6 for details.

---

## 1. Cryptography basics

### 1.1 What auto-updates must defend against

The user installs a binary you published. An attacker has several realistic entry points:

1. **Network man-in-the-middle**: modify the download (HTTPS already blocks most of this, but CDNs,
   mirrors, enterprise proxies and mistakenly trusted certificates can still fail).
2. **Poisoned distribution channel**: a GitHub Release asset is replaced, or an account is stolen
   and publishes a malicious release.
3. **Downgrade attack**: force the client back to an older version with known vulnerabilities.
4. **Local file replacement**: an already-downloaded temporary file on the user's machine is changed.

Signing mainly addresses the "content was swapped but looks the same" side of 1 and 2. It **cannot**
defend against: your private key being stolen, OS code signing being bypassed, or a user deliberately
installing something you did not sign.

### 1.2 Hash (digest)

A hash function (such as SHA-256, SHA-512, BLAKE2b) compresses data of any length into a fixed-length
fingerprint:

- **One-way**: you cannot derive the original from the fingerprint.
- **Collision-resistant**: it is extremely hard to find two different pieces of data with the same
  fingerprint.
- **Avalanche effect**: changing one byte changes the fingerprint completely.

A hash only provides **integrity** (whether the data was changed); it does **not** provide
authenticity. The reason is direct: an attacker who changes the file can also change the fingerprint
file to match. So "I only publish a SHA-256" is not enough to prove that you published it.

### 1.3 Why signatures are required instead of hashes

A digital signature binds **integrity** and **identity** together: a signature is produced with a
**private key only you hold**, and **anyone can verify it with the public key**. An attacker can
change the file, but cannot produce a new signature — because they do not have the private key.

That is exactly the half a hash cannot do.

### 1.4 Asymmetric keys and Ed25519

- A key pair: a **private key** (secret, used to sign) + a **public key** (public, used to verify).
- The public key is **not** "derived backwards" from the private key; the two are generated as a
  mathematical pair. So even if the public key is everywhere, the private key does not leak.
- **Ed25519** is the current default choice for desktop application signing: a signature is 64
  bytes, a public key 32 bytes, a private key a 32-byte seed; implementations are small, fast, and
  free of the parameter-choice traps of RSA/ECDSA (wrong curve, nonce reuse leaking the private
  key, etc.).

In practice, Ed25519 private keys are often stored as a **64-byte keypair** (32-byte seed + 32-byte
public key). The zipsign used by this repository reads a 64-byte keypair
(`SigningKey::from_keypair_bytes`), while the public key file is a bare 32 bytes.

### 1.5 Prehashing: why `Ed25519ph` and `BLAKE2b` appear

Ed25519 as originally defined is "sign the entire message". Files can be hundreds of MB, and
streaming reads cannot keep the whole message in memory. RFC 8032 therefore defines **`Ed25519ph`**:
hash the message once, then sign the hash (`ph` = prehash), using a domain-separation prefix to avoid
confusion with other uses.

Different projects choose different prehash algorithms, **which is the root cause of the two
signature formats being incompatible**:

| Scheme | Prehash | Notes |
| --- | --- | --- |
| zipsign (current at the time of writing) | **SHA-512** | Signature bytes hard-code the magic `\x0c\x04\x01` + `ed25519ph` + `\x00\x00` |
| minisign (Tauri / cargo-packager) | **BLAKE2b-512** | The signature structure carries `sig_alg = prehashed` |

Both are "Ed25519 + prehash", but the prehash and the envelope differ, **so their signature files
cannot recognize each other**.

### 1.6 Trust root: the public key must ship with the binary

This is the most easily overlooked yet most critical point in the whole mechanism:

> **The verification public key must be embedded in the client binary (a compile-time constant) and
> must never be fetched from the network.**

If you fetch the public key from the network, an attacker only needs to replace the public key too,
and signature verification becomes self-justifying. This repository's application public key file is
`release-trust/app.pub`, compiled into `RELEASE_SIGNING_KEY` in
`crates/bongocat-update/src/runtime/mod.rs` via `include_str!`; the plugin public key likewise comes
from `release-trust/plugin.pub`. The files are versioned build inputs, not runtime configuration.

Corollary: **rotating keys requires first shipping a version that recognizes both the old and new
keys**. Otherwise users on old versions cannot verify the new signatures and the update chain breaks
permanently. This is the source of the key-rotation constraint in §3.3.

### 1.7 Key IDs, multiple keys and "any-of" semantics

Real projects rotate keys, so verification must be able to accept multiple public keys. The two
schemes differ:

- **zipsign**: `verifying_keys(&[key1, key2])` with **any-of** semantics — an archive can carry
  multiple signatures, and matching any one passes. This naturally supports a rotation window.
- **minisign**: the signature structure carries an 8-byte **key ID**; verification **compares the
  key ID first**, and a mismatch fails directly with `UnexpectedKeyId` (confirmed in
  `minisign-verify-0.2.5` source). So passing the wrong public key is an **explicit error**, not a
  silent pass.

The value of the key ID is better error diagnosis: logs can distinguish "wrong key" from "content
was changed".

### 1.8 Context binding: signatures can be bound to a file name

zipsign's signature calculation signs the **file name** as the Ed25519ph `context` (`self_update`
passes the downloaded file's `file_name()`; the `zipsign` CLI also defaults `-c/--context` to the
file name).

The practical consequence: **a zipsign-signed archive cannot be verified after renaming**. This
constraint directly determines the order of "naming" and "signing" in CI (§5.1).

minisign puts the file name in the `trusted comment` (`timestamp:...\tfile:<name>`) and has a second
"global signature" over that comment. However, **whether the client compares the file name depends
on the verification implementation**: `minisign-verify 0.2.5`'s `PublicKey::verify()` only checks the
key ID + content prehash + Ed25519 signature and **does not compare** the `file:` field. So a renamed
minisign file technically still verifies (at the cost of losing filename binding as a weak
protection). Even so, "name first, then sign" should still be observed to avoid future traps.

### 1.9 Update signing ≠ operating system code signing

This is the easiest thing for newcomers to confuse. They are two independent mechanisms, each
defending its own layer:

| | Update signing (the subject of this document) | OS code signing |
| --- | --- | --- |
| macOS | zipsign / minisign | `codesign` + Gatekeeper notarization |
| Windows | zipsign / minisign | Authenticode (triggered by `cargo-packager` via `sign_command` / certificate) |
| Defends against | Update content not published by you | Untrusted binary origin, tampering, SmartScreen/Gatekeeper failures |
| Who verifies | Your own application | The operating system |

This repository treats only update signing as a release gate. The project has no macOS Developer ID
or Windows code signing certificate; macOS uses ad-hoc signing, Windows ships an unsigned installer,
and neither Developer ID notarization nor Authenticode is a release gate.

---

## 2. Two ready-made schemes

### 2.1 Comparison

| | zipsign (implementation at ADR-0029, retired) | minisign (Tauri / cargo-packager) |
| --- | --- | --- |
| Library | `zipsign-api 0.2.1` (pulled in via `self_update`'s `signatures` feature) | Producer `minisign 0.7.9`; consumer `minisign-verify 0.2.5` |
| Prehash | SHA-512 | BLAKE2b-512 |
| Signature location | **Inside the archive** (embedded) | **Separate `.sig` file** (detached) |
| Supported carriers | Only `.zip` and `.tar.gz` | **Any file** (bare `.exe`, `.dmg` included) |
| Produces extra files | **No** | **Yes**, +1 `.sig` per signed file |
| File name binding | **Strong** (as signature context) | Weak (in the trusted comment; the client may not compare) |
| Multi-key semantics | any-of | key ID match + single-key verification |
| License | MIT OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | minisign: MIT; minisign-verify: MIT |

### 2.2 Quick reference: which artifacts can be signed

`self_update` determines the archive kind by extension, so whether zipsign can sign something is
entirely determined by the file name:

| Artifact | `detect_archive()` result | Can zipsign sign it |
| --- | --- | --- |
| `BongoCat-1.1.0-aarch64.app.tar.gz` | `Tar(Gz)` | ✅ |
| `BongoCat-1.1.0-...app.zip` | `Zip` | ✅ |
| `BongoCat-1.1.0-aarch64.dmg` | `Plain(None)` | ❌ `NoSignatures` |
| `BongoCat_1.1.0_x64.exe` | `Plain(None)` | ❌ `NoSignatures` |

On top of that: **`.dmg` should not be an update artifact anyway**. It is the manual installation
path (drag into `/Applications`), and `self_update` has no ability to install a dmg. Tauri also
does not use dmg for updates. An update artifact must be "the application itself": a `.app` archive
on macOS, an installer or the application itself on Windows.

### 2.3 What cargo-packager can already do (confirmed by reading its source)

`cargo-packager 0.11.8` publicly exports `pub mod sign`; the key APIs are:

```rust
// Generate a key (returns base64-encoded public and private key strings)
cargo_packager::sign::generate_key(Some(String::new()))?;   // empty password = no prompt

// Write the key pair to disk: <path> and <path>.pub
cargo_packager::sign::save_keypair(&keypair, path, force)?;

// Sign a single file, producing <file>.sig
cargo_packager::sign::sign_file(&SigningConfig { private_key, password }, path)?;

// Sign a whole batch of artifacts; directories are first archived as <dir>.tar.gz, then signed
cargo_packager::sign::sign_outputs(&signing_config, &mut packages)?;

// Package + sign in one step
cargo_packager::package_and_sign(&config, &signing_config)?;
```

Two verified details map directly to your needs:

1. **A directory is automatically archived as `BongoCat.app.tar.gz`**
   (`with_additional_extension("tar.gz")`), and **the archive root is `BongoCat.app/`** — because
   internally it uses `append_dir_all(filename, src_dir)` instead of flattening the contents. This
   is exactly the layout the update library's bundle mode requires. After implementation, this
   layout is pinned jointly by `the_bundle_archive_roots_at_the_bundle_directory` in
   `crates/bongocat-packaging` and `installing_replaces_the_configured_bundle` in
   `crates/bongocat-update/tests/release_manifest_capability.rs` (the former
   `archive_layout_capability.rs` that pinned it was removed when `self_update` was retired).
2. **The `.sig` content** is a base64-encoded minisign signature box; `sig_alg` is always
   `prehashed`; the trusted comment looks like `timestamp:<unix>\tfile:<file name>`; the untrusted
   comment is `signature from cargo-packager secret key`.

---

## 3. Requirement 1: generating signing keys and managing secure storage

### 3.1 Generation

**zipsign (the scheme at the time of writing)** — requires `cargo install zipsign`:

```sh
zipsign gen-key priv.key pub.key      # generate a key pair
zipsign gen-key -e priv.key pub.key   # derive only the public key from an existing private key
```

Artifact shape (confirmed by reading `zipsign-api` source):

- `priv.key` = **64 bytes binary** (Ed25519 keypair = seed‖public)
- `pub.key` = **32 bytes binary**

Note: it is **raw binary**, not base64 text. That means you must base64-encode it yourself before
storing it in GitHub Secrets and decode it again in CI. An extra manual step, and an extra error
point.

**minisign (adopted)** — already in the dependency tooling, and **no global install is needed**:

```sh
# This project's entry point (recommended): generated with the exactly pinned cargo-packager;
# the output is already chmod 600
just keygen ~/.bongocat/release.key
```

It is equivalent to `crates/bongocat-packaging --generate-signing-key <file>` and to calling
`cargo_packager::sign::{generate_key, save_keypair}` directly. The passphrase is supplied via
`SIGNING_PRIVATE_KEY_PASSWORD` (the same variable used to unlock the private key when signing); if
no passphrase is set, it generates an unencrypted private key and prints a warning.

`just keygen` **has no password argument**, and that is deliberate: passing a passphrase on the
command line enters shell history and may appear in the process list. To generate a passphrase-
protected key pair interactively, run this in the current `zsh`:

```sh
read -rs "SIGNING_PRIVATE_KEY_PASSWORD?Signing key password: "
echo
export SIGNING_PRIVATE_KEY_PASSWORD

just keygen ~/.bongocat/release.key

unset SIGNING_PRIVATE_KEY_PASSWORD
```

`read -s` does not echo input; `-r` keeps backslashes literal. If the shell is bash, the equivalent
is:

```bash
read -rsp 'Signing key password: ' SIGNING_PRIVATE_KEY_PASSWORD
echo
export SIGNING_PRIVATE_KEY_PASSWORD

just keygen ~/.bongocat/release.key

unset SIGNING_PRIVATE_KEY_PASSWORD
```

Do not write `SIGNING_PRIVATE_KEY_PASSWORD='...' just keygen ...`: although it works, the passphrase
enters shell history. After generation, put the private key file contents into the
`SIGNING_PRIVATE_KEY` secret and the same passphrase into the `SIGNING_PRIVATE_KEY_PASSWORD` secret;
both must exist together.

Artifact shape (**measured locally**, 2026-09-14):

- `<file>`: private key, **single-line base64 text**, 348 bytes, permissions `0600` (the tool
  explicitly tightens it; `save_keypair` itself writes according to umask, which would be 644 under
  a default account)
- `<file>.pub`: public key, **single-line base64 text**, 152 bytes, `0644`
- The tool also prints the public key line, which can be written directly into
  `release-trust/app.pub`

Because it is plain text, it can be pasted into a CI secret as a whole, with no extra encoding step.

> If you insist on the upstream CLI: after
> `cargo install cargo-packager --version 0.11.8 --locked`, run
> `cargo packager signer generate-key --path <file>`. Its options are `--path`, `--password` (or
> the environment variable `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`), `--force`, `--ci`; without
> `--path` it only prints the key pair to the log, **which in CI writes the private key straight
> into the log**. This project does not use that path because it requires a globally installed
> binary matching the lockfile version, whereas `just keygen` uses the same pin.
>
> Tauri's equivalent command is `tauri signer generate -w ~/.tauri/myapp.key`, producing the same
> format (base64 minisign keys) and supporting a passphrase for the private key.

### 3.2 Getting it into CI (the real difficulty of this requirement)

**The private key must never enter the repository.** Three iron rules:

1. **Not in source, not in build artifacts, not in logs.** Checklist: `git log -S` cannot find it;
   a grep of build output cannot find it; error messages do not print the private key contents.
2. **Injected only via CI secrets.** In GitHub Actions, pass `secrets.SIGNING_PRIVATE_KEY` (and
   `secrets.SIGNING_PRIVATE_KEY_PASSWORD` for the passphrase) to the packaging step's environment
   variables. Note a point Tauri's documentation stresses: **`.env` files do not work**; they must be
   real environment variables. The variable names are fixed in
   `crates/bongocat-packaging/src/main.rs` as `SIGNING_PRIVATE_KEY` /
   `SIGNING_PRIVATE_KEY_PASSWORD`.
3. **Local development never signs.** Signing happens only in the release pipeline; a local
   `just build` without a private key must **skip signing** (not succeed with an empty key — that is
   the worst case, see §4.4).

The concrete form (now implemented in `.github/workflows/app-release.yml`):

```yaml
# Added to .github/workflows/app-release.yml
- name: Sign the update artifacts
  env:
    SIGNING_PRIVATE_KEY: ${{ secrets.SIGNING_PRIVATE_KEY }}
  run: just build            # the packaging tool signs only when this variable is present
```

This matches the existing pattern in `crates/bongocat-packaging/src/main.rs`: it already has a
precedent for a single credential injection point — `BONGOCAT_MACOS_SIGNING_IDENTITY` (line 103).
The update signing key should be designed the same way: **one environment-variable injection point,
skip when unset, and CI must be able to assert that a release build was definitely signed**.

### 3.3 Permissions, backup, rotation, loss

| Concern | Practice |
| --- | --- |
| File permissions | `chmod 600` immediately after generation (`zipsign gen-key` and `cargo-packager`'s `save_keypair` both write using the default umask, possibly 644) |
| Passphrase protection | minisign can encrypt the private key (`generate_encrypted_keypair`), with the passphrase stored in its own secret; `SigningConfig.password`. zipsign private keys have **no** passphrase protection |
| Backup | Keep at least one offline backup. **Losing the private key = installed users never receive updates again** (because the verification public key is burned into the old binary) |
| Rotation | First write **both** old and new public keys into the client and ship it; once users have upgraded, sign with the new private key. zipsign's any-of supports this naturally; minisign needs the client to support a list of multiple keys |
| Leak response | Rotate keys + ship a "revocation notice version". There is no other way — that is exactly the cost of "you must ship a dual-key version first" |
| One key or several | Recommended: **one release key covering both platforms** (same release channel, same threat model), reducing the management surface. Per-platform keys only make sense when release authority really belongs to different people |

### 3.4 Where this repository stands

The application public key lives at `release-trust/app.pub`, embedded at compile time by
`RELEASE_SIGNING_KEY` in `crates/bongocat-update/src/runtime/mod.rs`. The plugin public key lives at
`release-trust/plugin.pub`, embedded by `PLUGIN_RELEASE_SIGNING_KEY`. Both files are source-level
facts of truth and must not be read at runtime from a user-writable configuration directory.

**The implemented shape** (ADR-0034): the text of a base64 minisign public key box, i.e. the content
of the `.pub` file written by `cargo packager signer generate-key`. The repository now embeds the
release public key, with key ID `DF5E2C9D255DD85E`, so Production runtime's
`UpdateRuntime::is_available()` is true and the system menu can show the update entry:

```rust
pub const RELEASE_SIGNING_KEY: Option<&str> =
    Some(include_str!("../../../../release-trust/app.pub"));
```

**The public key is not a secret** and may be committed to the repository normally; only the private
key and its passphrase must stay outside the repository. At runtime, `None`, an empty string and
whitespace-only values are rejected, returning `update_signature_key_missing` before constructing
the update library instance; targeted tests in `runtime/mod.rs` pin both the configured-public-key
path and the whitespace fail-closed path. The real GitHub release chain is not yet verified, so it
cannot be claimed that release signing is end-to-end usable yet (see ADR-0034 item to verify 1).

---

## 4. Requirement 2: the complete signature-verification flow during an update check

### 4.1 `self_update`'s complete verification chain (order confirmed from source)

```
fetch release list → choose asset → download → ┌ 1. checksum (explicitly passed digest)
                             ├ 2. release digest (sha256 published by the GitHub API for the asset)
                             ├ 3. signature (zipsign, using the built-in key set)
                             ├ 4. verify_archive hook (the closure you inject)
                             ├ extract
                             ├ 5. verify_binary hook (run the new binary as a smoke test)
                             └ replace and install
```

Item 2 deserves a note: GitHub publishes a `sha256:<hex>` for each Release asset, and `self_update`
**verifies it automatically by default** with the `checksums` feature. But upstream states plainly
that this is a **pure integrity check** — after an attacker replaces an asset, GitHub recomputes the
digest, so it **cannot replace a signature**.

Items 4 and 5 are two **public hooks** whose signature type is a plain closure:

```rust
pub fn verify_archive(&mut self, verify: impl Fn(&std::path::Path) -> crate::Result<()> + Send + Sync + 'static)
pub fn verify_binary(&mut self,  verify: impl Fn(&std::path::Path) -> crate::Result<()> + Send + Sync + 'static)
```

Upstream documentation explicitly lists **detached signature verification that the crate itself
does not support** as a use of `verify_archive`. **This is the key entry point for wiring minisign
into the existing pipeline** — without abandoning `self_update`'s download/extract/replace engine.

### 4.2 zipsign's verification steps (implementation at the time of writing)

1. Determine the archive kind by extension; anything other than `.zip` / `.tar.gz` →
   `Error::NoSignatures`.
2. Locate the signature block in the archive: tar.gz reads the **appended gzip member comment**;
   zip reads the **prepended data**.
3. Check the magic header `\x0c\x04\x01` + `ed25519ph` + `\x00\x00` and read the signature count
   (u16 LE).
4. Using the **file name** as context, compute a SHA-512 prehash over the archive content **before
   the signature block**.
5. Run `verify_prehashed_strict` for every public key × every signature; **any one match passes**
   (any-of).
6. If none match → `Error::Signature` → mapped to `update_signature_invalid`.

### 4.3 minisign's verification steps (the recommended scheme)

1. Read `<artifact>.sig` and base64-decode it to get the minisign signature structure.
2. Compare the signature's **key ID** with the built-in public key's key ID; mismatch →
   `UnexpectedKeyId`.
3. Compute a **BLAKE2b-512** prehash over the artifact contents.
4. Verify the prehash with the public key using Ed25519.
5. If it passes, continue extracting/installing; otherwise reject.

(`minisign-verify 0.2.5`: `PublicKey::verify(data, &signature, allow_legacy=false)`.
`allow_legacy=false` is the right value — it rejects old minisign non-prehashed signatures and
matches `cargo-packager`'s `prehashed` output.)

### 4.4 A trap that must be designed away: fail-open

This is the most important practical warning in this document.

The first line of logic in `self_update::verify_signature()` is:

```rust
if keys.is_empty() {
    return Ok(());      // ← silently skip verification
}
```

**An empty key set = verification passes = an unsigned artifact gets installed, with no error
reported.** Any wrapper that "passes the key list straight through" will hit this trap.

This repository already compensates correctly: when `RELEASE_SIGNING_KEY` is missing, empty or
whitespace-only, runtime returns `update_signature_key_missing` **before making any network
request** (the gate is in `updater()` in `runtime/mod.rs`, pinned by targeted tests). The repository
currently embeds the release public key, so this rejection path only fires for unconfigured builds
or test inputs.

Any replacement implementation must preserve this property. The design principle in one sentence:
**"verification cannot succeed" must mean "reject the update", not "skip verification".**

> Implementation result (2026-09-14): the new library is already fail-closed on this point —
> `verify_signature` base64-decodes the public key and then calls `PublicKey::decode`; an empty
> string cannot decode to a public key and directly yields `Error::Minisign`, with no silent pass.
> But **it happens after the download**: `check()` only parses the manifest, so an empty public key
> still gets an update offer first, and the failure lands in `download()` (exactly the shape
> asserted by `an_empty_public_key_cannot_verify_a_payload` in `release_manifest_capability.rs`).
>
> The project **still keeps its own gate**, for the same reason: it returns a stable, path-free
> `update_signature_key_missing` before constructing the update library instance, rather than a
> library error that needs mapping, and it makes no request first. The two are defense in depth,
> not duplicate implementations.

### 4.5 Other verification principles

- **Verify first, use later**: signature verification must happen **before** extraction and
  replacement (`self_update`'s order already satisfies this).
- **Always fail-closed**: no failure in any step may leave "half an installed new version".
- **Stable error codes**: the 14 error codes in `crates/bongocat-update/src/diagnostics.rs` are the
  diagnostics export contract (ADR-0016 / ADR-0027); a replacement implementation may only collapse
  onto existing codes and must not leak third-party error text.
- **Downgrade protection**: ADR-0029 records that the zipsign model **has no** monotonic
  `release_sequence`, so downgrade attacks are no longer detected and only semver is compared. This
  is something to consider restoring when replacing the implementation.

---

## 5. Requirement 3: how the update distribution stage plugs in and checks signatures

### 5.1 Order: name → sign → merge → upload

The key constraint comes from §1.8: the signature is bound to the content (including the file name).
So the correct order in the pipeline is:

```
compile → package (.app / .dmg / .exe)
     → macOS: ad-hoc codesign
     → generate update archive (macOS: .app.tar.gz; Windows: reuse .exe)
     → rename to the official name
     → sign (produce .sig)
     → write this target's manifest fragment (<os>-<arch>.json)
     → each target uploads its own build artifact
     → before release, merge fragments into the shared latest.json (just manifest)
     → upload the Release
```

Three hard rules:

1. **Signing must be the last step.** Any byte change after signing (recompressing, renaming,
   `strip`) invalidates the signature. For zipsign, renaming **always** invalidates it (the file
   name is the signature context).
2. **The `.app` inside the archive must finish ad-hoc codesign first.** Do not modify the bundle
   after the archive is created, or the update payload signature becomes invalid.
3. **Naming and signing have a strict order.** Fix the name first, then sign.

> Current status (2026-09-14): merging happens **after** signing, but only touches the manifest —
> it assembles the already-signed `url`/`signature`/`format` of each target into one document
> without touching any signed payload bytes, so it does not break the three rules above. Merging is
> done by `crates/bongocat-packaging --merge-manifests` (`just manifest`); CI only calls the tool.

### 5.2 Asset naming requirements (determines whether the client can find them)

> Current status (2026-09-28): this section describes Tauri `self_update`'s asset matching rules,
> retired with Tauri. The current runtime uses `cargo-packager-updater`; payloads are looked up by
> **platform key** in `latest.json` (`macos-aarch64` / `macos-x86_64` / `windows-x86_64`), **no
> longer matched by asset name**, so the asset name neither needs nor should carry a target triple.
> The naming rule is now: one architecture marker per target (Rust target architecture, i.e.
> `aarch64` / `x64`), shared by the disk image and the archive for that target. It is defined in one
> place: `ReleaseTarget::architecture`. The original `self_update` analysis is kept below for
> archaeology.

`self_update`'s `Release::asset_for` first matches asset names by **full target triple**, then falls
back to `arch` + `os` markers (`arch` = the triple's first segment, `os` ∈ `darwin`/`windows`/…).
Note that **`bin_name` does not participate in asset name matching**.

So asset names **must include the full target triple**, for example:

```
BongoCat-1.1.0-aarch64-apple-darwin.app.tar.gz
BongoCat-1.1.0-x86_64-apple-darwin.app.tar.gz
BongoCat_1.1.0_x64.exe                      ← existing name, no triple
```

⚠️ The last line is a real problem: the existing Windows installer name
`BongoCat_<version>_x64.exe` contains only `x64`, while fallback matching requires both `arch` and
`os` markers to hit. This must be tested for real when changing schemes, not inferred.

### 5.3 Archive layout requirements

| Platform | Mode | What the archive root must be | Evidence |
| --- | --- | --- | --- |
| macOS | bundle mode | `BongoCat.app/` directory | `write_bundle_archive` regression in `crates/bongocat-packaging` |
| Windows | installer mode | Not applicable (the payload is a bare `.exe`; the library runs it directly) | `UpdateFormat::Nsis` |

**An extra directory level fails immediately** (it does not silently pick the wrong files).

> Current status (2026-09-14): Windows is no longer in "single-file replacement" mode. After
> implementation, the Windows payload is that NSIS installer, run by the library's
> `UpdateFormat::Nsis` path, so `resources/` is updated along with the installer — the original
> reason for orchestrating `MoveAll` yourself (single-file replacement does not update `resources/`)
> retired with `self_update`. **This is a structural inference, not verified on real Windows** (this
> machine is macOS); see ADR-0034 item to verify 2.

### 5.4 Trade-offs around `.dmg` and `.sig` (direct answer to your constraint)

Your constraint is "if both platforms need a `.sig`, add only that file and no others". Point by
point:

**Option A (keep zipsign)**

| Platform | Release artifacts | Added vs. current |
| --- | --- | --- |
| macOS | `.dmg` (manual install), `BongoCat-<ver>-<triple>.app.tar.gz` (update, **signature embedded**) | Replace the current `.app.zip` with `.tar.gz`; **no extra files** |
| Windows | `.exe` cannot be signed → **must** add a `.zip`/`.tar.gz` containing `bongocat-app.exe` (+`resources/`) | **+1 archive file**, conflicts with your constraint |

Conclusion: **zipsign meets the zero-extra-files goal on macOS, but not on Windows.**

**Option B (switch to minisign, recommended)**

| Platform | Release artifacts | Added vs. current |
| --- | --- | --- |
| macOS | `.dmg`, `BongoCat-<ver>-<arch>.app.tar.gz`, `.app.tar.gz.sig` | +1 (`.app.tar.gz` replaces the old `.app.zip`) + 1 `.sig` |
| Windows | `BongoCat_<ver>_x64.exe`, `.exe.sig` | **only +1 `.sig`** |

Conclusion: **fully matches your description.** Note that `cargo-packager`'s `sign_outputs` signs
the `.dmg` too (producing `.dmg.sig`); if you do not want to publish that file, call `sign_file`
only on the update payloads, or filter the `PackageOutput` list before passing it to
`sign_outputs`.

---

## 6. Implementation steps

### 6.1 Option A: keep zipsign (works on macOS, blocked on Windows)

1. **Generate and host the keys**
   ```sh
   cargo install zipsign
   zipsign gen-key release.key release.pub && chmod 600 release.key
   base64 -i release.key | pbcopy        # store in GitHub Secret
   ```
2. **Compile the public key in**: `release.pub` is 32 bytes of raw data → write it into
   `release-trust/app.pub`, then let `RELEASE_SIGNING_KEY` embed it at compile time.
3. **Change the CI macOS archive step** (`Package the bundle for publication` in
   `.github/workflows/app-release.yml`): it currently uses `ditto -c -k` to produce a `.zip`;
   change it to produce `BongoCat-$version-${{ matrix.arch }}.app.tar.gz` (archive root must be
   `BongoCat.app/`).
4. **Add a signing step**: before upload, decode the private key and run
   `zipsign sign tar <archive> release.key`.
5. **Windows**: an extra decision is needed — either accept an extra payload archive and implement
   `MoveAll` multi-file orchestration, or give up Windows self-updating.

### 6.2 Option B: switch to minisign (recommended)

**Producer side (`crates/bongocat-packaging`)**

1. Reuse `cargo_packager::sign`, already in the dependency graph; introduce no new tools.
2. Insert the signing step after `packaging_config` and before `verify_artifacts`:
   - read the private key from an environment variable (following the
     `BONGOCAT_MACOS_SIGNING_IDENTITY` precedent);
   - skip signing when unset, and let the release pipeline assert that "release builds must have
     been signed";
   - archive `.app` as `BongoCat-<ver>-<arch>.app.tar.gz` (root directory `BongoCat.app/`), and
     confirm the Windows installer is `BongoCat_<ver>_x64.exe`;
   - call `sign_file` on both files, producing `.sig`.
3. Update `tools/tests/test_update_release_contract.py` to pin the "asset names must contain the
   full triple" coupling that is invisible at compile time.

**Consumer side (`crates/bongocat-update`)**

4. Add the dependency `minisign-verify = "=0.2.5"` (MIT, **zero dependencies**, local source
   confirms prehashed mode and key ID checking support). Following the dependency discipline in
   §9 of `AGENTS.md`, check the latest stable version first with `cargo info minisign-verify`.
5. Replace `release-trust/app.pub` with the minisign public key, and replace
   `builder.verifying_keys([key])` with `builder.verify_archive(|path| ...)`: inside the closure,
   read `<path>.sig`, call `PublicKey::verify`, and on failure return
   `self_update::Error::archive_verification_rejected(...)`.
6. **Keep the fail-closed gate**: when the public key is not configured, return
   `update_signature_key_missing` before making a request (equivalent to the current gate in
   `updater()` in `runtime/mod.rs`).
7. **Add a new ADR** superseding the signing portion of ADR-0029, and explicitly record the lost
   capability (downgrade protection in §4.5).

**Two unresolved problems to face**

- **Where does `.sig` come from?** The `verify_archive` hook only gets the downloaded file's path,
  while `.sig` is another Release asset. `self_update` only offers `checksum_from_asset()`, **not**
  `signature_from_asset()`. A workable approach is to request the Release API once inside the
  closure to find the `.sig` asset of the same name and download it (`self_update` already
  re-exports `ureq`). This adds one extra network request and a piece of custom glue, which must go
  into the ADR's cost section.
- **The Windows installation step must be built by hand.** `.exe` is a system installer, which
  `self_update` explicitly does not support (§0.2). You need to implement "download → verify →
  run the installer silently → restart" yourself, and handle the conflict between the installer and
  the running process. Before shipping a self-signed release, also confirm the silent switch of the
  per-user NSIS installer (whether `cargo-packager`'s NSIS template supports `/S` must be tested).

### 6.3 Suggested order for "what should I do first"

1. **Do not touch code yet.** First write an ADR deciding the signing scheme (embedded zipsign vs.
   detached minisign), because the two paths have irreversible effects on artifacts, dependencies
   and Windows installation semantics.
2. Decide Windows update semantics (self-replacement vs. running an installer). **This is the real
   watershed**, far more important than the signature algorithm.
3. Then change the packaging tool to produce archives + signatures, and only last the client-side
   verification.

> This order was followed: the decision is recorded in ADR-0034, and code changed only afterwards.
> Steps 4–5 ("consumer side") of §6.2 were simplified during implementation — the
> `self_update` `verify_archive` hook approach was not used because the whole chain switched to
> `cargo-packager-updater`, which reads `.sig` from the manifest itself and does not need to
> request the Release API again in a hook. The two "unresolved problems" listed in §6.2 therefore
> do not apply: `.sig` is carried by the manifest, and the Windows installation step is provided by
> the library.
>
> Steps 1–3 ("producer side") of §6.2 and the "signing must be the last step" constraint were
> carried out as written, in `publish_update_assets` in `crates/bongocat-packaging`.

---

## 7. Checklist

> The checklist below is the **pre-decision** checklist. After implementation, the location of each
> item is noted in parentheses; a check mark means it is enforced by code or a contract, not
> remembered by a person.

- [x] The private key never enters the repository, build artifacts or logs; it is injected only
      from CI secrets (`.env` has no effect)
      (`SIGNING_PRIVATE_KEY` environment variable injection; no key literal anywhere in code)
- [x] `chmod 600` the private key file after generation (`just keygen` explicitly tightens it to
      `0600`; confirmed by measurement)
- [x] The public key is embedded **at compile time**, never taken from the network or a
      runtime-writable path (`release-trust/*.pub` embedded by `include_str!`)
- [x] When the public key is **not configured, fail before making a request** (the gate in
      `updater()`, pinned by targeted tests)
- [x] Local builds skip signing by default; release builds **assert** they were signed
      ("Require the update signing key" and "Verify the signed update assets" in the release
      workflow)
- [x] Signing is the **last step** of all steps; no rename, recompress or strip after signing
      (`publish_update_assets` signs only after artifacts are final; manifest URLs are written after
      signing)
- [x] The macOS `.app` finishes ad-hoc codesign **before archiving to tar.gz**; Developer ID
      signing or notarization is not required
- [x] Update payload names no longer need the **full target triple**: payload location comes from
      the shared manifest's `platforms` entry and is not matched by asset name (this is exactly the
      change after `asset_for` was retired)
- [x] The macOS archive root must be `BongoCat.app/` (`write_bundle_archive` regression + release
      workflow assertion)
- [x] `.dmg` is not an update artifact (`update_payload` only takes a bundle or `.exe`)
- [x] Windows `resources/` is updated along with the installer (structural inference, **not
      verified on real Windows**)
- [x] `.sig` exists only in option B; option B is adopted, with one `.sig` per platform
- [x] Update signing is a release gate; Developer ID notarization and Authenticode are explicitly
      not required
- [ ] One leaked key = rotate keys = must ship a "dual-key version" first; always back up the
      private key
      (**this constraint is harder in the single-public-key model**, see ADR-0034 item to verify 4)
- [ ] The downgrade protection lost in ADR-0029 (`release_sequence`) is worth restoring when
      replacing the implementation (**not restored this time**)
- [ ] Any change to a signing/installation path must update the ADR, contract tests and diagnostic
      error codes together

---

## 8. Unverified items (marked honestly per `AGENTS.md` §3.4)

The entries below describe the state **at the time of writing** (before the decision). After
implementation, some of them are covered by
`crates/bongocat-update/tests/release_manifest_capability.rs`, noted item by item below; **items
still unverified are governed by ADR-0034's "items to verify"**.

1. ~~No key was ever generated~~ → **Covered**: the capability test calls
   `cargo_packager::sign::generate_key` to generate a real key pair and write it to disk;
   `just keygen` has also been used to generate and verify the release private/public key.
   **Hosting the release private key in GitHub secrets and the real release chain are still
   unverified**.
2. ~~No "sign → client verify" run has succeeded~~ → **Partially covered**: signing and
   verification really ran over loopback (real key, real `.sig`, real `PublicKey::verify`), but
   **the real GitHub release chain has still not run end to end**.
3. ~~Interoperability of `minisign-verify 0.2.5` and `minisign 0.7.9` was not measured~~ →
   **Covered**: the capability test cross-verifies them, and `cargo-packager`'s prehashed output can
   be verified by `cargo-packager-updater`.
4. ~~Fallback asset-name matching on GitHub was not measured~~ → **Obsolete**: after switching
   libraries, matching is no longer by asset name; payload location comes from the manifest. The
   new risk is that the manifest itself has no downgrade protection (see ADR-0034 item to verify 5).
5. **Windows silent install**: mapping `install_mode = Quiet` to NSIS `/S` `/R` is confirmed from
   source (`WindowsUpdateInstallMode::nsis_args`), but **whether it can replace an executable file
   that is in use is still unverified** — this machine is macOS.
6. ~~Whether `.dmg` is also signed by `sign_outputs`~~ → **Obsolete**: this project does not call
   `sign_outputs`; it only calls `sign_file` on update payloads, so no `.dmg.sig` is produced.
7. ~~The exact argument names of `cargo-packager`'s `signer generate-key` CLI subcommand were not
   confirmed~~ → **Confirmed**:
   `cargo packager signer generate-key [--path <p>] [--password <p>] [--force] [--ci]`
   (`Commands::Generate` in `src/cli/signer/mod.rs`, argument definitions in `generate.rs`).
   The resulting `.key` / `.key.pub` are base64 text and can be pasted whole into a CI secret.
