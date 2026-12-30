<!--
Copyright (c) 2026 Erick Bourgeois, firestoned
SPDX-License-Identifier: MIT
-->
# Upgrading to 0.10

bindcar 0.10.0 has two breaking changes: the TLS listener accepts only
post-quantum key exchange by default, and building from source needs Rust
1.95. Plaintext deployments that run the published images need no change for
either.

## 1. With TLS enabled: check your clients first

With TLS configured, the listener now accepts only TLS 1.3 with a hybrid
post-quantum key exchange (`X25519MLKEM768` or `secp256r1MLKEM768`), per
[ADR-0003](https://github.com/firestoned/bindcar/blob/main/docs/adr/0003-pqc-only-tls-key-exchange-by-default.md).
Clients without ML-KEM, and TLS 1.2 clients, are refused at the handshake.

| Client | Connects to 0.10 by default? |
|---|---|
| bindy with bindy ADR-0033 (aws-lc-rs client) | yes |
| bindy before ADR-0033 (`ring` client) | **no** |
| `curl` / scripts on OpenSSL 3.5+ | yes |
| `curl` / scripts on OpenSSL before 3.5 (for example Ubuntu 24.04) | **no** |
| Go 1.24+ (recent kubelets, `kubectl`) | yes |
| Go before 1.24, if HTTPS probes point at the listener | **no** |

What to do:

- **bindy users: upgrade bindy first**, to the release that carries bindy
  ADR-0033, then upgrade the bindcar sidecar. bindy reserves the `BIND_TLS_*`
  variables on the sidecars it manages, so the opt-out below cannot be set
  there.
- **Other classical clients**: upgrade them, or start bindcar with
  `BIND_TLS_KEY_EXCHANGE=pqc-preferred` (`--tls-key-exchange pqc-preferred`).
  That restores 0.9 behavior (hybrid preferred, classical ECDHE and TLS 1.2
  accepted) and logs a startup warning that classical sessions remain
  harvestable.

A refused client is logged at `warn`, naming the opt-out:

```text
WARN TLS handshake with 10.0.0.12:51234 refused: peer is incompatible: NoKxGroupsInCommon; ...
```

See [TLS](../advanced/tls.md#post-quantum-key-exchange) for verification
commands.

## 2. Building from source: Rust 1.95

`rust-version` is now 1.95, required by kube 5.3. The published images and
release binaries are unaffected. The `k8s-token-review` feature pins the
Kubernetes API types at `v1_33`.

## 3. Behavior changes in the zone API

These are fixes, but a client that relied on the old behavior will notice:

- **PATCH keeps the zone's existing ACLs as written.** A rule bindcar's
  typed model cannot hold (a network prefix such as `10.0.0.0/8`, a TSIG key,
  negation, `none`/`any`) is preserved verbatim. 0.9 could narrow
  `10.0.0.0/8` to the single address `10.0.0.0` or drop such rules on an
  unrelated PATCH, so re-check zones patched with 0.9 if their ACLs used them.
- **An empty `allowTransfer` means no transfers.** It renders
  `allow-transfer { none; }` instead of leaving BIND's version-dependent
  default in place.
- **`/ready` returns `503` when not ready.** A Kubernetes readiness probe on
  `/ready` now takes the pod out of service while RNDC is unreachable.
- **Concurrent zone writes are serialized.** Requests no longer lose each
  other's changes; under heavy parallel writes they wait for one another.

## 4. BIND version

BIND 9.20 is the tested baseline and 9.18 stays supported. If you run BIND in
a container with a PID limit on a many-core host, start `named` with
`-n <threads>`: without it, 9.18 can segfault and 9.20 can fail to start.
