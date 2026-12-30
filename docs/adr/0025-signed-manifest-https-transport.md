# ADR-0025: Signed Manifest HTTPS Transport

Status: Superseded by ADR-0029 (2026-09-13)

## Context

ADR-0021 and ADR-0022 already define offline signature verification and the HTTP envelope byte protocol, but without an actual HTTPS client, endpoint, redirect, compression and response-body limits could still be implemented differently when the app is wired up later. In particular, transparent compression changes the original bytes that the detached Ed25519 signature must cover.

## Decision

- `bongocat-update` uses the exact pinned `ureq 3.4.0` as its only signed-manifest HTTPS transport. It enables only the pure-Rust `rustls` feature and explicitly disables default features, so gzip, charset, cookie and proxy features are not enabled.
- `UreqUpdateManifestSource` accepts only an `UpdateManifestEndpoint`. The endpoint is at most 2 KiB and must be an HTTPS URL with a host and without credentials or a fragment; it comes from later immutable build release configuration and never from user config, the CLI or runtime input.
- Each fetch sends a single GET, bounded by a 15-second global deadline, does not follow redirects, and accepts only HTTP `200`. The response body is read with `Read::take(1 MiB + 1)`, with no JSON/charset/compression processing; an over-limit or empty body fails closed with the existing `manifest_too_large` verifier code.
- The transport only constructs `UpdateManifestEnvelope`, which continues to validate the key-ID/signature header. Endpoint, status, transport and body-read errors expose only fixed anonymous transport codes; underlying URLs, HTTP status text, TLS or client types never leave the update crate. Callers must run the blocking fetch in the dedicated update worker and must not execute it on the GPUI executor.
- `UpdateCheckCoordinator` can only obtain the envelope through `UpdateManifestSource` and then call the existing `UpdateVerificationSession`. Its order is fixed as fetch -> signature/schema/target verification -> sequence store commit; no fetch or verification failure may change the current environment's anti-rollback state.
- The same restricted agent also provides the artifact source, but it may open only URLs already verified by `VerifiedArtifact`, fixed to HTTPS, no redirects, `200`, and returns only a raw reader or the existing `HttpStatus`/`Transport` retry classification. The download coordinator continues to own retries, cancellation and staging exclusively, and the artifact verifier continues to own length and hash verification exclusively.

## Dependency and replacement boundary

`ureq 3.4.0` is a publicly maintained crate under MIT OR Apache-2.0, Rust 1.85+. It is a pure-Rust blocking client and appears only in private fields of `UreqUpdateManifestSource`. If the maintenance or security boundary no longer fits, that source can be replaced without changing `UpdateManifestEndpoint`, `UpdateManifestEnvelope`, the verifier, runtime or UI contract.

## Verification

- Unit tests pin the HTTPS/credential/fragment/length endpoint bounds, the HTTPS-only, no-redirect agent configuration and transport code uniqueness.
- Injected-source regression verifies that a passing source writes only the verified release sequence, while the sequence stays unchanged after a source failure.
- Workspace format, strict Clippy, test, release check and dependency policy cover the new crate graph.
- The later app-owned worker must verify offline, proxy, redirect, non-200, truncation, over-limit, bad-signature and downgrade attacks against a real HTTPS endpoint without disturbing the local overlay.

## Follow-up

This ADR does not choose a Production endpoint or public key, and does not implement UI commands, automatic/manual dispatch, the installer or rollback. Those still need their own release infrastructure and security acceptance.
