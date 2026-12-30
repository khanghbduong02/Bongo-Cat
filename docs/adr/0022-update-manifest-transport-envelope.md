# ADR-0022: Update Manifest Transport Envelope

Status: Superseded by ADR-0029 (2026-09-13)

## Context

ADR-0021 fixed the offline verification boundary for the signed manifest, but it did not yet define how a network response carries the key ID, detached signature and raw body without loss. Letting the HTTP client, settings service or release scripts each choose a JSON wrapper, base64 or redirect policy would make the bytes to verify ambiguous and would bring transport library types into trust decisions.

## Decision

- The manifest endpoint can only be fetched via HTTPS `GET`; the client does not follow redirects and accepts only `200` responses. The endpoint itself continues to be supplied by immutable-environment release configuration and cannot come from user config, CLI or runtime input.
- The response body is the manifest's raw bytes, without JSON parsing, character conversion, decompression or re-encoding, up to 1 MiB.
- The `bongocat-update-key-id` header carries an ASCII key ID of up to 64 bytes, allowing only letters, digits, `-`, `_` and `.`. The `bongocat-update-signature-ed25519` header carries exactly 128 lowercase hexadecimal characters representing a 64-byte detached Ed25519 signature. Missing, overlong or syntactically invalid headers fail closed with a stable update error code.
- The transport adapter only turns the bounded headers and exact body into an `UpdateManifestEnvelope`. It does not verify the manifest, write sequence state, download artifacts or invoke the installer; the envelope can only be handed to the ADR-0021 verifier/session.
- HTTP, TLS, proxies, status text and response types do not leave the transport adapter. Automatic/manual scheduling, cancellation, download and installation are implemented separately.

## Verification

`bongocat-update` unit tests cover the envelope body limit, key ID/signature encoding rejection, exact-byte preservation and the signature verification path through the envelope. The follow-up network adapter must add tests for real HTTPS, redirects, proxies, non-200 responses, truncation and oversized bodies.

## Follow-up Boundaries

This ADR does not choose an HTTP crate, the Production endpoint or the public-key injection method, and does not authorize download, package signing, installer permissions or rollback behavior.
