<!--
Copyright (c) 2026 Erick Bourgeois, firestoned
SPDX-License-Identifier: MIT
-->
# 0003: PQC-only TLS key exchange by default

- **Status:** Accepted
- **Date:** 2026-12-29
- **Proposed:** 2026-12-29
- **Deciders:** Erick Bourgeois
- **Related:** Amends
  [ADR-0002](0002-pqc-hybrid-key-exchange-provider.md) (its decision 1
  kept classical key exchange as a fallback, with no flag). Execution plan:
  [roadmap 09](../../.github/community/09-post-quantum-cryptography-readiness.md).
  Documentation: `docs/src/advanced/tls.md`,
  `docs/src/advanced/crypto-inventory.md`,
  `docs/src/operations/env-vars.md`. Downstream consumer: bindy, whose
  bindcar client is rustls on the `ring` provider.

## Context

ADR-0002 made the API listener offer the hybrid `X25519MLKEM768` group
first, and kept every classical group and TLS 1.2 so no client would break.
That protects only clients that already support ML-KEM. A classical client's
session can still be recorded today and decrypted once a cryptographically
relevant quantum computer exists, and the server cannot tell the operator
it happened: the handshake simply succeeds on X25519.

Facts verified on 2026-12-29:

1. rustls 0.23.48/0.23.49 with aws-lc-rs ships two hybrid groups,
   `X25519MLKEM768` and `secp256r1MLKEM768`, plus pure `MLKEM768` and
   `MLKEM1024`. No ML-KEM group exists for TLS 1.2.
2. ML-KEM hybrids are the default in Chrome, Firefox, OpenSSL 3.5+,
   Go 1.24+ (so recent kubelets and `kubectl`) and rustls on aws-lc-rs.
   Ubuntu 24.04's OpenSSL 3.0.13 and its `curl` have none, and neither does
   rustls on `ring`.
3. bindy talks to bindcar over TLS when TLS is enabled, through reqwest on
   rustls with the `ring` provider (`~/dev/bindy/Cargo.toml`, chosen to keep
   `aws-lc-sys` out of bindy's build). Under a PQC-only listener that client
   fails the handshake.
4. rustls 0.23.49 deprecates `ServerConfig::builder()` and
   `WebPkiClientVerifier::builder()` in favor of `builder_with_provider()`,
   which broke Dependabot PR #172 under `-D warnings`.

## Decision

1. **The TLS listener is PQC-only by default: TLS 1.3 with a hybrid ML-KEM
   group, nothing else.**

   - Offered groups (`tls::PQC_KX_GROUPS`): `X25519MLKEM768`, then
     `secp256r1MLKEM768`. Both are hybrids, so a session stays secure if
     either the classical or the post-quantum half holds. Pure ML-KEM is
     not offered: no deployed client needs it, and dropping the classical
     half removes a safety net for a young algorithm.
   - TLS 1.2 is refused, since it has no ML-KEM group.
   - A refused client fails the handshake with rustls'
     `PeerIncompatible` error. The accept loop logs that at `warn`, naming
     the opt-out, instead of at `debug` with routine handshake failures, so
     an operator can see why a client cannot connect.

2. **`pqc-preferred` is the explicit opt-out for clients without ML-KEM.**

   - `--tls-key-exchange` / `BIND_TLS_KEY_EXCHANGE` takes `pqc-only`
     (default) or `pqc-preferred`; anything else is a startup error.
   - `pqc-preferred` is exactly ADR-0002's behavior: hybrid first, classical
     ECDHE and TLS 1.2 as fallbacks. bindcar logs a `warn` at startup in
     this mode, because classical sessions remain harvestable.
   - The mode lives in `TlsSettings`, so certificate hot-reload rebuilds
     with the same mode.

3. **Every rustls builder takes an explicit provider.**

   - `ServerConfig::builder_with_provider()` with the process provider
     (`tls::server_crypto_provider()`, aws-lc-rs), its key exchange groups
     narrowed for `pqc-only` by `tls::crypto_provider_for()`, and
     `WebPkiClientVerifier::builder_with_provider()` for mTLS. This is what
     the mode needs, and it clears rustls 0.23.49's deprecations. The
     Dependabot rollup landed the explicit-provider builders first; this
     decision builds the mode on top of them.
   - `ensure_crypto_provider()` stays: kube's client still uses the process
     default.

## Consequences

- **Breaking for classical clients.** A TLS-enabled bindy on the `ring`
  provider cannot connect to an upgraded bindcar. bindy reserves the
  `BIND_TLS_*` variables on the sidecars it manages, so `pqc-preferred` is
  not an option there: bindy must be upgraded first, to the release with
  bindy ADR-0033 (client on aws-lc-rs). Corrected 2026-12-29; this bullet
  first named the sidecar opt-out as an alternative. The same applies to `curl` and
  scripts built on OpenSSL older than 3.5, and to kubelets built with Go
  older than 1.24 if HTTPS probes point at the listener. Release notes and
  bindy's upgrade guide must say so.
- Plaintext deployments are unaffected: TLS is still opt-in.
- The e2e TLS suite asserts the refusals with any OpenSSL and the hybrid
  negotiation where OpenSSL 3.5+ is available. Its feature stages run under
  `pqc-preferred` on older tooling (CI's Ubuntu 24.04), because that `curl`
  cannot reach a PQC-only listener.
- Server certificates and the mTLS client certificates are still classical
  (RSA or ECDSA). That is a forgery risk only once a quantum computer
  exists, not a harvest risk, and waits on ML-DSA support in the PKI
  ecosystem (roadmap 09, phase 5).
