# Changelog

## [2026-12-29 22:30] - Release prep: v0.10.0

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`, `Cargo.lock`: version 0.9.0 -> 0.10.0 (minor: PQC-only TLS and the Rust 1.95 MSRV are breaking). `cargo update`: 38 compatible updates (aws-lc-rs 1.20, aws-lc-sys 0.48, tokio 1.55.1, hyper-rustls 0.27.11, thiserror 2.0.27 and others). `matchit` stays at 0.8.4, pinned by axum 0.8.9.
- `docker/Dockerfile.chainguard`: `wolfi-base` and `glibc-dynamic` re-pinned to their current multi-arch index digests (amd64 + arm64 verified). Debian and distroless pins were already current.
- `docs/pyproject.toml`, `docs/poetry.lock`: Python floor ^3.10 -> ^3.11 (3.10 is end-of-life; mkdocs-material 9.8 needs 3.11), mkdocs-material 9.7.7 -> 9.8.3, mkdocs-git-revision-date-localized-plugin 1.6.0 -> 1.8.1. pymdown-extensions 14 (major) left for its own PR.
- `deny.toml` (new), `Makefile` (`cargo-deny`), `.github/workflows/build.yaml` (`cargo-deny` job, in the `ci-gate` needs): advisories with no ignores, yanked = deny, license allow-list derived from the tree with per-crate exceptions for `rndc` (MPL-2.0) and `ar_archive_writer` (Apache-2.0 WITH LLVM-exception, build-time only), crates.io only, and `ring` banned (no ML-KEM; ADR-0002, ADR-0003). Duplicate versions stay warnings with no skips (jiff 0.2/1.1 via k8s-openapi 0.29, windows-sys, syn, thiserror, rand, hashbrown).
- `CHANGELOG.md`: new `[0.10.0]` section with #174's fixes and the BIND 9.20 baseline (both were missing) alongside the breaking entries; the shipped entries left under `[Unreleased]` move to `[0.9.1 and earlier]`.
- `docs/src/operations/upgrading-to-0.10.md` (new, in nav), `docs/src/changelog.md` (0.10.0 summary), `docs/src/advanced/tls.md` (example image v0.7.4 -> v0.10.0).

### Why
Release prep per the banlieue/mediatore process: updates surveyed and picked by Erick first, then the version line moved for a minor release (CI stamps the exact version from the tag).

### Reviews
- VEX review: none, bindcar has no `.vex/`.
- deny.toml review: new file; every exception checked against `cargo tree` on the final lockfile.

### Tests run
On slate (Rust 1.95) against the final lockfile: `cargo fmt --check`; `make clippy-all`, clippy `--all-features` and `--no-default-features --lib` with `-D warnings` clean; `cargo test --all-features` 463 passed, `--no-default-features --lib` 237 passed; `cargo audit --deny warnings` exit 0; `make cargo-deny`: advisories, bans, licenses, sources ok; `cargo tree -i ring` empty; `make tls-transport-test` all checks pass. `make docs` builds on the mac (mkdocs-material 9.8 now prints its May 2027 end-of-life notice).

### Impact
- [ ] Breaking change (the release carries ADR-0003 and the MSRV bump, already recorded)
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-12-29 22:00] - Correct the bindy upgrade path for PQC-only TLS (ADR-0003)

**Author:** Erick Bourgeois

### Changed
- `CHANGELOG.md`, `docs/src/advanced/tls.md`, `docs/adr/0003-pqc-only-tls-key-exchange-by-default.md`, this file's ADR-0003 entry: bindy users upgrade bindy (ADR-0033, aws-lc-rs client) before bindcar; the `pqc-preferred` sidecar opt-out does not apply to bindy-managed sidecars.

### Why
bindy reserves the `BIND_TLS_*` prefix (reconciler guard and admission policy 19), so the opt-out the #177 docs recommended for bindy cannot be set. Reported by the bindy session after #177 merged.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] Documentation only

## [2026-12-29 21:00] - TLS listener is PQC-only by default (ADR-0003)

**Author:** Erick Bourgeois

### Changed
- `src/tls.rs`: new `TlsKeyExchange` (`pqc-only` default, `pqc-preferred`), `PQC_KX_GROUPS` (`X25519MLKEM768`, `secp256r1MLKEM768`), `crypto_provider_for`, `is_client_incompatible`; `TlsSettings` carries the mode (`with_key_exchange`), so hot-reload keeps it. `crypto_provider_for` narrows the process provider (`server_crypto_provider`, from the Dependabot rollup) to the hybrid groups, and `build_server_config` starts from it with TLS 1.3 only for PQC-only. `TlsError::KeyExchangeConfig` replaces the rollup's unreleased `TlsError::Provider`.
- `src/cli.rs`: `--tls-key-exchange` / `BIND_TLS_KEY_EXCHANGE`, default `pqc-only`; unknown values are a startup error.
- `src/main.rs`: applies the mode; logs it at startup (`warn` for `pqc-preferred`); a handshake refused for no shared group or version logs at `warn` naming the opt-out (other handshake failures stay at `debug`).
- Tests: `src/tls_test.rs` (mode parsing and default, PQC groups carry ML-KEM, PQC-only accepts both hybrids and a default client, refuses classical and TLS 1.2, `pqc-preferred` falls back, refusal classification), `src/cli_test.rs` (flag default, override, rejection).
- `integration-test/tls-transport.sh`: stage 8 asserts the PQC-only default (refusals with any OpenSSL, hybrid negotiation with 3.5+, warn log); new stage 9 covers `pqc-preferred`; stages 3 to 7 run under `pqc-preferred` when the local openssl/curl lack ML-KEM.
- Docs: ADR-0003 (new), ADR-0002 status amended, `docs/src/advanced/tls.md`, `docs/src/advanced/crypto-inventory.md`, `docs/src/operations/env-vars.md`, roadmap 09, `ROADMAPS.md`, root `CHANGELOG.md` (breaking).

### Why
Hybrid-preferred protected only clients that already had ML-KEM; a classical client's session stayed harvestable and the server gave no sign of it. Erick chose PQC-only as the default, with an explicit opt-out, and approved ADR-0003. Ported from `wip/pqc-only-tls` onto the Dependabot rollup (rustls 0.23.49, kube 5.3, Rust 1.95).

### Tests run
On slate with Rust 1.95: `cargo fmt --check`, `make clippy`, `make clippy-all` and `cargo clippy --no-default-features --lib -D warnings` clean; `cargo test --all-features` 463 passed, `--no-default-features --lib` 237 passed. `make tls-transport-test`: every check passes, including stage 8 (PQC-only refusals, X25519MLKEM768 and SecP256r1MLKEM768 negotiated with OpenSSL 3.5.7) and stage 9 (`pqc-preferred`). `make docs` builds.

### Impact
- [x] Breaking change (classical TLS clients need `BIND_TLS_KEY_EXCHANGE=pqc-preferred`; bindy must be upgraded to its ADR-0033 release first, since it reserves `BIND_TLS_*` on managed sidecars)
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-12-29 20:30] - Dependabot rollup: kube 5.3, jiff 1.1, Rust 1.95

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`, `Cargo.lock`: kube 4.2 -> 5.3 (#166), jiff 0.2 -> 1.1 (#167), the cargo minor/patch group (#172: rustls 0.23.49, serde 1.0.230, tokio 1.55 and others). k8s-openapi 0.28 -> 0.29, which kube 5.3 requires; 0.29 drops the `v1_32` feature, so `k8s-token-review` and the dev-dependency now pin `v1_33` (also `Makefile` comment).
- `Cargo.toml`: kube built with `default-features = false` and its `aws-lc-rs` feature, matching banlieue. kube 5's defaults enable `ring`, which put a second rustls provider next to aws-lc-rs in every `k8s-token-review` build; `ring` is now out of the dependency graph.
- `rust-toolchain.toml`: 1.93 -> 1.95; `Cargo.toml` `rust-version`: 1.88 -> 1.95; `README.md` badge. kube 5.3 requires Rust 1.95.
- `src/tls.rs`: new `server_crypto_provider()`; `build_server_config` and the client verifier use `builder_with_provider()` with the process provider (aws-lc-rs, ADR-0002), since rustls 0.23.49 deprecates the implicit-provider builders. New `TlsError::Provider` for a provider that cannot serve the default protocol versions. Test: `tls_test::test_server_crypto_provider_prefers_hybrid_pq_key_exchange`.
- `src/zones_types.rs`, `src/zones_test.rs`: `Timestamp::to_zoned` -> `to_zoned_datetime` (jiff 1.0 rename).
- `src/records.rs`: FQDN check folded into a match guard (clippy 1.95 `collapsible_match`); behavior unchanged.
- `docs/poetry.lock`: GitPython 3.1.62 -> 3.2.1 (#157), certifi 2026.7.22 -> 2026.11.20 (critical Dependabot alert, fixed in 2026.10.18). Updated with Poetry 2.5.1, the version CI pins.
- `.github/workflows/`: 22 action updates (#173), `firestoned/github-actions` 1.3.7 -> 1.4.1 among them.
- `docker/`: 6 base image updates (#171).

### Why
Seven Dependabot PRs were open and every one failed CI. This lands the six worth keeping in one reviewed change. #156 (rustls 0.23.46) is superseded by #172.

### Impact
- [x] Breaking change (crate consumers need Rust 1.95+)
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-12-29 19:45] - Cargo.lock: move off yanked serde 1.0.229

**Author:** Erick Bourgeois

### Changed
- `Cargo.lock`: `serde`, `serde_core` and `serde_derive` 1.0.229 -> 1.0.230.
- `Cargo.lock`: `rustls` held at 0.23.48. 0.23.49 deprecates `ServerConfig::builder()` and `WebPkiClientVerifier::builder()` in favour of `builder_with_provider()`, which fails clippy (`-D warnings`) on `src/tls.rs`; moving to the new API is a separate change.

### Why
1.0.229 was yanked, and the Security Vulnerability Scan (`cargo audit --deny warnings`) fails on yanked crates. No vulnerability was involved; a patch bump within the same minor version, no `Cargo.toml` change.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-12-29 19:30] - Kind E2E: build the e2e image without attestations

**Author:** Erick Bourgeois

### Changed
- `Makefile` (`e2e-image`), `integration-test/kind-e2e.sh`: the e2e image is built with `docker build --provenance=false --sbom=false`.

### Why
Since 2026-12-14 every Kind E2E run (dependabot PRs and PR #174 alike) failed at the image load with `ctr: mismatched image rootfs and manifest layers`. Docker 29's BuildKit adds a provenance attestation manifest (platform `unknown/unknown`, one in-toto layer) to the image index by default. `docker image save --platform` keeps it, since it references the saved platform, and kind v0.24 imports with `ctr images import --all-platforms`, which tries to unpack the attestation as an image. Checked against the `e2e-image` artifact of PR #174: the index holds exactly the amd64 image and that attestation. The e2e image is a throwaway test artifact, so it needs no attestations; released images keep theirs.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only (CI and test harness only)

## [2026-12-29 18:30] - Tests and docs move to BIND 9.20

**Author:** Erick Bourgeois

### Changed
- `integration-test/kind-e2e.sh`, `integration-test/drone-external-bind9.sh`: default image `internetsystemsconsortium/bind9:9.20` (was `9.18`), and `named` runs with `-n 4`. The drone test now publishes BIND's ports and binds bindcar's API on 127.0.0.1 only, since it runs `named` with `allow-update { any; }` and bindcar with auth disabled.
- `src/dnssec_test.rs`: real `rndc dnssec -status` captures from BIND 9.20.32 (signed CSK, and just after the switch to `insecure`), with tests.
- `src/rndc.rs`, `src/rndc_types.rs`, `src/zones.rs`, `src/zones_test.rs`: comments citing BIND behavior now name both verified versions; the BA-08 comments note that 9.20 refuses remote zone transfers by default where 9.18 allows any client.
- Docs: `docs/src/advanced/dnssec.md`, `reference/api-zones.md`, `reference/api-health.md`, `user-guide/zone-config.md`, `user-guide/health-status.md`, `getting-started/architecture.md`, `developer-guide/contributing.md`, `README.md`: BIND 9.20 is the tested version and 9.18 is still supported (was "9.16+"); sample `rndc status` output is from 9.20.32; architecture notes the `named -n` thread cap.
- `docs/adr/0001-dnssec-lifecycle-transitions.md`: addendum recording the 9.20.32 re-verification. `.github/community/07-dnssec-lifecycle.md`: same note.

### Why
9.20 is the current stable BIND release. The ADR-0001 quirks bindcar relies on (modzone stores a `dnssec-policy` without applying it until reconfig; re-issuing a zone config without the policy unsigns abruptly) were re-checked on 9.20.32 and are unchanged, and the kind e2e stages 8 to 10 passed 27 of 27 against it outside kind. `named` sizes its thread pools from the CPU count: on a 96-core host under a 256 PID limit, 9.18 segfaults when it needs a new thread and 9.20 refuses to start, so the test pods cap threads with `-n`.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] Documentation only (plus test harness defaults)

## [2026-12-08 09:00] - Kind E2E: load a single-platform image archive

**Author:** Erick Bourgeois

### Changed
- `integration-test/kind-e2e.sh`: the image is saved for the node's platform only (`docker image save --platform <os>/<arch>`) and loaded with `kind load image-archive`, instead of `kind load docker-image`. Falls back to `kind load docker-image` where Docker (< 28) has no `save --platform`.

### Why
GitHub runners now run Docker 29 with the containerd image store. A pulled multi-platform image keeps every platform in its index but only the pulled platform's layers, and `kind load docker-image` imports with `ctr images import --all-platforms`, failing with `ctr: content digest sha256:...: not found`. This is kind issue #3795 (open; no fix through kind v0.33); the change is kind's own documented workaround (kind PR #4247). It broke every PR's Kind E2E, dependabot's included, not only PR #163.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-12-07 15:00] - Move from chrono to jiff; refresh Cargo.lock

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`: `chrono` replaced by `jiff` 0.2 (`default-features = false`, `std` only: no tzdb). chrono is unmaintained (RUSTSEC-2026-0543), and bindcar was the last crate pulling it into bindy's graph, which fails bindy's `cargo audit` gate.
- `src/dnssec.rs`: `convert_bind_timestamp` parses BIND's ctime-style `rndc dnssec -status` timestamps with `jiff::civil::DateTime::strptime` (same `%a %b %e %H:%M:%S %Y` format, same naive ISO 8601 output, raw pass-through on failure).
- `src/zones_types.rs`: the default SOA serial takes today's UTC date from `jiff::Timestamp::now()`.
- `src/dnssec_test.rs`: new `test_parse_status_single_digit_day_timestamp` (BIND's space-padded `%e` day). `src/zones_test.rs`: the default-serial test now checks the date part is today's UTC date.
- `Cargo.lock`: `cargo update` (semver-compatible). Clears the 19 RustSec advisories the old lock carried (rustls 0.23.45, rustls-webpki, serde_json, url, zip, ctutils, webpki-root-certs, kube-client 4.2.0 `openssl-tls`) and the rustix / tokio / pin-project-lite warnings; `cargo audit` now reports none.

### Why
Unblock bindy PR #599, whose security scan fails on RUSTSEC-2026-0543 through bindcar 0.9.0 only.

### Verification
`cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` clean, with and without `--features k8s-token-review`; `cargo test --all-features`: 447 passed, 0 failed; `cargo audit`: 0 vulnerabilities, 0 warnings.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-10-04 19:00] - release: sync Cargo.lock to 0.9.0

**Author:** Erick Bourgeois

### Changed
- `Cargo.lock`: bindcar 0.8.2 → 0.9.0, syncing the lock with the
  `Cargo.toml` bump (d8d0736). Prevents a repeat of the v0.8.2
  tag/version-divergence regression.

### Why
Release prep for v0.9.0: the release carries the breaking SHA-2-only TSIG
change and the PQC hybrid key exchange (roadmap 09, ADR-0002), plus the
zone-command 404 fix and the utoipa 6 / OpenAPI 3.1 bump.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] Config change only
- [ ] Documentation only

## [2026-10-04 18:30] - Zone commands answer 404 for a zone that does not exist

**Author:** Erick Bourgeois

### Fixed
- `src/zones.rs`: `DELETE /api/v1/zones/{name}` and the `reload`, `freeze`,
  `thaw`, `notify` and `retransfer` actions returned 500 `RndcError` when rndc
  reported the zone "not found". They now return 404 `ZoneNotFound`, as the
  status and checkds endpoints already did and as
  `docs/src/reference/api-status-codes.md` documented. One helper,
  `zone_command_error`, does the mapping for every zone command (replacing
  five copies of the inline check); OpenAPI responses list the 404.
- `docs/src/reference/api-status-codes.md`: `retransfer` added to the 404
  list and the POST table.

### Why
Callers treat 500 as a retryable server fault. bindy's zone deletion retried
`freeze`/`delete` of an absent zone for about two minutes per call, which
stalled its reconcile for minutes and turned its integration tests red
(bindy bug-192). bindy now also checks zone status before deleting, so it
works against older bindcar releases too.

### Tests
- `src/zones_test.rs`: rndc "not found" maps to `ZoneNotFound`; other rndc
  failures stay `RndcError`; `ZoneNotFound` is served as 404.

### Impact
- [ ] Breaking change (clients that treated 500 on a missing zone as "gone" keep working; 404 is the documented answer)
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-10-04 17:30] - Roadmap 09 closed: ADR-0002 accepted, CI confirmation recorded

**Author:** Erick Bourgeois

### Changed
- `docs/adr/0002-pqc-hybrid-key-exchange-provider.md`: Proposed → Accepted
  (implementation merged as PR #141 the same day); Related section records
  what CI confirmed (musl e2e image, x86_64/ARM64 release binaries,
  Chainguard + distroless images, e2e stage 8 hybrid negotiation).
- `.github/community/09-post-quantum-cryptography-readiness.md`: status ✅
  Shipped 2026-10-04 (stop condition met); phase 2's CI-pending note
  resolved; phase 5 rewritten as standing watch items with explicit
  revisit triggers (NIST IR 8547 final, BIND PQC signing, kube provider
  migration) so the open items no longer read as unfinished tasks.
- `ROADMAPS.md`: roadmap 09 row ⛔/🔶 → ✅ with the release reminder that
  the TSIG `hmac-md5`/`hmac-sha1` rejection is a breaking change still
  unreleased on `main`.

### Why
PR #141 merged with every check green, which was the one outstanding
verification (aws-lc-rs under the musl cross-build and published images).
This entry closes the roadmap's audit trail.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] Documentation only

## [2026-10-04 16:00] - Roadmap 09 phases 1-4: PQC hybrid key exchange, TSIG SHA-2 only, DNSSEC algorithm agility, crypto inventory

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml` / `Cargo.lock`: rustls crypto provider switched from `ring`
  to `aws-lc-rs` with `prefer-post-quantum` (ADR-0002), so the TLS 1.3
  listener prefers the hybrid `X25519MLKEM768` key agreement (FIPS 203
  ML-KEM-768 + X25519). `tokio-rustls` mirrors the features;
  `k8s-token-review` gained `dep:rustls` so TokenReview-only builds can
  install the provider.
- `src/tls.rs`: new `ensure_crypto_provider()` installs the aws-lc-rs
  provider process-wide (idempotent), called from `main()`,
  `build_server_config()` and `build_kube_client()`; replaces the old
  "pin ring to match kube" invariant.
- `src/main.rs`, `src/auth.rs`: provider installation at startup / before
  kube client construction.
- `src/nsupdate.rs`: **BREAKING** - `hmac-md5` and `hmac-sha1` removed from
  `ALLOWED_TSIG_ALGORITHMS` (SHA-2 only, matching the RNDC policy).
  Legacy TSIG keys must be regenerated (`tsig-keygen -a hmac-sha256`).
- `src/tls_test.rs`: PQC handshake tests over an in-memory pipe
  (hybrid-only client negotiates `X25519MLKEM768`; classical-only falls
  back to X25519; TLS 1.2 unchanged).
- `src/nsupdate_test.rs`: rejection tests for the deprecated algorithms,
  acceptance test for the SHA-2 family.
- `src/dnssec_test.rs`: algorithm-agility tests (algorithm number 248,
  mnemonic `ML-DSA-44`) proving pass-through in DNSKEY/DS parsing, the
  `rndc dnssec -status` parser and status serialization; no source changes
  were needed.
- `integration-test/tls-transport.sh`: new stage 8 asserts the hybrid
  negotiation with an ML-KEM-capable OpenSSL (skips with a notice
  otherwise); stages renumbered to /8.
- `.github/workflows/e2e.yaml`: PR triggers extended with `Cargo.toml`,
  `Cargo.lock` and `src/main.rs` so provider/dependency changes run the
  full standalone e2e gate; suite description notes the PQC assertion.
- `docker/Dockerfile.chef`: `cmake` added to the builder stage
  (aws-lc-sys build dependency).
- `docs/adr/0002-pqc-hybrid-key-exchange-provider.md`: new ADR (Proposed).
- `docs/src/advanced/crypto-inventory.md` (new), `docs/mkdocs.yml`,
  `docs/src/advanced/security.md`: published cryptographic inventory.
- `docs/src/advanced/tls.md`: "Post-quantum key exchange" section;
  provider note updated.
- `docs/src/operations/env-vars.md`,
  `docs/src/developer-guide/rndc-integration.md`: SHA-2-only algorithm
  lists (the rndc-integration page wrongly listed md5/sha1 as supported).
- `.github/community/09-post-quantum-cryptography-readiness.md`,
  `ROADMAPS.md`: phases 1-4 checked off, status 🔶 pending merge.

### Why
Roadmap 09: the API TLS key exchange was the one surface exposed to
harvest-now-decrypt-later. Verified: `make regression` green on slate (426
tests incl. `k8s-token-review`; clippy -D warnings both feature sets;
`check-no-default-features` green), full TLS e2e suite green with OpenSSL
3.5.7 negotiating `X25519MLKEM768` against the real binary, hot-reload
unaffected. CI must still confirm the musl image builds (cmake added).

### Impact
- [x] Breaking change (legacy `hmac-md5`/`hmac-sha1` TSIG keys rejected)
- [ ] Requires cluster rollout
- [ ] Config change only
- [ ] Documentation only

## [2026-10-04 12:00] - Roadmap 09: post-quantum cryptography readiness

**Author:** Erick Bourgeois

### Changed
- `.github/community/09-post-quantum-cryptography-readiness.md`: new roadmap.
  Cryptographic inventory verified against `v0.8.2` (9 surfaces), then 5
  phases: publish the inventory in docs, hybrid `X25519MLKEM768` key exchange
  for the API TLS (requires a `ring` to `aws-lc-rs` rustls provider
  migration, ADR first), drop `hmac-md5`/`hmac-sha1` from
  `ALLOWED_TSIG_ALGORITHMS` to match RNDC's SHA-2-only policy, DNSSEC
  algorithm-agility tests, and upstream watch items (ML-DSA certificates,
  TokenReview JWTs, Sigstore).
- `.github/community/README.md`: indexed roadmap 09; recorded that `08` is
  reserved externally and the next free number is `10`.
- `ROADMAPS.md`: added the 09 row (⛔); corrected the stale "Previously
  tracked privately" section (it still claimed the next number was `06` and
  nothing was reserved).

### Why
NIST IR 8547 sets 2030/2035 deprecation dates for classical public-key
cryptography, and the regulated-banking context needs an auditable crypto
inventory and transition plan. The API TLS key exchange is the only surface
exposed to harvest-now-decrypt-later today; everything else follows its
upstream ecosystem.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] Documentation only

## [2026-09-28 21:45] - deps: utoipa 5 → 6 + utoipa-swagger-ui 9 → 10 (lockstep majors, supersedes dependabot #135/#136)

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml` / `Cargo.lock`: `utoipa` 5.5.0 → 6.0.0 and
  `utoipa-swagger-ui` 9.0.2 → 10.0.1, bumped **together** — dependabot's
  one-sided PRs (#135, #136) each failed CI because the two crates are a
  lockstep pair (swagger-ui 10 requires utoipa 6). No source changes were
  needed. Dependency tree effect: drops `rust-embed`/`arbitrary`, adds
  `typed-path`.

### Why
Clears the two red dependabot majors. Verified: `make regression` green
(fmt-check, clippy both features, 417 tests), plus a runtime smoke test —
Swagger UI at `/api/v1/docs` serves (HTTP 200) and `/api/v1/openapi.json`
parses with 12 paths. Note: utoipa 6 emits **OpenAPI 3.1.0** (was 3.0.x);
the published `docs/site/openapi.json` will change spec version on the next
docs build. bindy consumes the typed Rust API, not the spec, so no consumer
action expected.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] Config change only (dependency bump; OpenAPI spec version 3.0 → 3.1)
- [ ] Documentation only

## [2026-09-28 12:00] - Docs CI: commit the lockfile, drop unused plugins carrying the ProperDocs mkdocs hijack

**Author:** Erick Bourgeois

### Changed
- `docs/.gitignore`: stopped ignoring `poetry.lock` — it was never committed,
  so every CI docs build fresh-resolved against PyPI ("Resolving
  dependencies… Writing lock file" in green runs): non-reproducible, and the
  cause of the "Package mkdocs-macros-plugin (1.5.0) not found" failures on
  PR #132 (a transient index inconsistency any unlocked run could hit).
  bindy and banlieue both commit theirs.
- `docs/pyproject.toml`: removed `mkdocs-minify-plugin`, `mkdocs-redirects`
  and `mkdocs-macros-plugin` — none are enabled in `mkdocs.yml`. Security
  driver: `mkdocs-redirects` 1.2.3 (2026-03) was released by the
  "ProperDocs" mkdocs fork after taking over the PyPI project; it
  hard-depends on `properdocs`, which hijacks ALL `mkdocs.*` imports via a
  `sys.meta_path` hook and overwrites `sys.modules['mkdocs']`. Unlocked CI
  builds have been installing it since ~March 2026. The visible code is
  fork-advocacy (import aliasing + a nag banner), not credential theft, but
  it is unvetted third-party code running in the pages-deploy job. A comment
  in pyproject forbids reintroducing redirects at `^1.2.1`.
- `docs/poetry.lock` (new, committed): resolved with Poetry 2.5.1 under
  Python 3.14; 33 packages, verified free of properdocs/redirects/macros/
  minify; `make docs` green from a pristine env.
- `.github/workflows/docs.yaml`: Poetry pinned to 2.5.1 (installer default
  was "latest"), Python 3.11 → 3.14.

### Why
The Documentation workflow failed deterministically on PR #132; the
investigation found both the reproducibility gap and the supply-chain
exposure. **Follow-up for banlieue: its committed docs lock DOES pin
mkdocs-redirects 1.2.3 + properdocs 1.6.7 and needs the same treatment;
bindy is clean (1.2.2).**

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] Config change only (docs build + CI; site output unchanged)
- [ ] Documentation only

## [2026-09-28 10:30] - Split the e2e workflow into per-suite matrix jobs (bindy/banlieue shape)

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/e2e.yaml`: restructured from one serial `make ci-e2e`
  job into the bindy/banlieue pipeline shape — a `build` job packages the
  Dockerfile.chef image and its musl-static binary once (`make e2e-image`,
  two artifacts), a `fail-fast: false` matrix runs one job per suite
  (`e2e-tls`, `e2e-drone`, `e2e-kind` — the TLS suite is now a first-class
  CI job rather than a step inside the monolith), and an `e2e` aggregator
  job is the single required-status check. Per-suite failure diagnostics
  (docker logs for drone, cluster dump for kind) and kind-cluster cleanup.
  PR paths-filter extended to `src/tls.rs`, `src/dnssec.rs`,
  `src/nsupdate.rs` and the applied `deploy/` manifests.
- `Makefile`: new `e2e-image`, `e2e-image-load`, `e2e-tls`, `e2e-drone`,
  `e2e-kind` targets (suites consume the prebuilt `dist/` artifacts via
  `BINDCAR_BIN`/`BINDCAR_IMAGE`); `ci-e2e` kept as the serial local variant.
- `.github/workflows/dependabot-auto-merge.yaml`: comment text now names all
  three suites (semantics unchanged — it consumes the called workflow's
  overall result).
- `.gitignore`: `dist/` (the e2e build hand-off directory).
- `docs/src/advanced/tls.md`: notes the TLS script's new standalone CI job.

### Why
bindcar's e2e gate was the pre-split single-job shape bindy explicitly moved
away from: one red X with no indication of which suite broke, serial
wall-clock, and a Rust build repeated on every run. The split also upgrades
the TLS and drone suites to test the release musl binary extracted from the
shipped image instead of a host debug build.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] Config change only (CI workflows + Makefile; actionlint clean)
- [ ] Documentation only

## [2026-09-27 20:30] - DNSSEC lifecycle on live zones (roadmap 07, ADR-0001 implementation)

**Author:** Erick Bourgeois

### Changed
- `src/dnssec.rs` (new) + `src/dnssec_test.rs` (new): `rndc dnssec -status`
  parser (`DnssecStatus`/`DnssecKeyStatus`: policy, signed, per-key role,
  facet states, since-timestamps, next rollover — BIND ctime timestamps
  normalized to naive ISO 8601) and in-process DNSKEY→DS computation
  (RFC 4034 appendix B key tag, RFC 4509 SHA-256 digest; local strict
  base64; pinned by the RFC 4509 test vector, 60485). `CheckdsState` enum.
- `src/rndc.rs`: new `reconfig()`, `dnssec_status()`, `dnssec_checkds()`
  executor methods.
- `src/rndc_types.rs` + `src/rndc_parser.rs`: `dnssec_policy` promoted to a
  typed, round-trip-safe `ZoneConfig` field (with `inline-signing`) instead
  of riding in `raw_options`.
- `src/zones_types.rs`: `dnssecPolicy`/`inlineSigning` on
  `ModifyZoneRequest` (merge semantics); new `ZoneStatusResponse`
  (adds typed `dnssec` block), `DsSetResponse`/`DsRecordView`,
  `CheckdsRequest`.
- `src/zones.rs`: `apply_dnssec_request` transition rules (ADR-0001):
  enable/switch passes through with implicit `inline-signing yes` on
  non-dynamic zones; `"insecure"` is the only signed→unsigned path;
  `"none"` refused (409 `UnsafeDnssecTransition`) while DNSKEY is served.
  `modify_zone` runs `rndc reconfig` after `modzone` for DNSSEC changes
  (modzone alone stores but does not apply — BIND 9.18.50, ADR-0001) and
  reports a failed reconfig as stored-but-not-active. New handlers
  `get_zone_ds` (`GET /api/v1/zones/{name}/ds`) and `checkds_zone`
  (`POST /api/v1/zones/{name}/dnssec/checkds`).
- `src/types.rs`: `AppState.key_dir` (`BIND_KEY_DIR`, canonicalized at
  startup like the zone dir); `ApiError::UnsafeDnssecTransition` (409),
  `DsNotAvailable` (404), `NotConfigured` (501).
- `src/main.rs`: `BIND_KEY_DIR` resolution (hard startup error when set but
  unusable), new routes, OpenAPI registration.
- `integration-test/kind-e2e.sh`: new stage 9 — full DNSSEC lifecycle on the
  live e2e zone (enable → signed → DS shape → 409 refusal → insecure →
  checkds → unsigned → removal); named.conf gains an `e2e-policy` and
  key-directory; requires `jq`.
- `docs/src/advanced/dnssec.md`: delete-and-recreate procedure replaced by
  the PATCH lifecycle; DS/checkds/status API documented.
- `.github/community/07-dnssec-lifecycle.md`, `ROADMAPS.md`,
  `.github/community/01-dnssec-feature-summary.md`: statuses updated.

### Why
Roadmap 07 / ADR-0001 (Accepted): signing an existing zone previously meant
delete-and-recreate, the DS was only obtainable on the BIND host by hand,
and nothing exposed signing state or key rollover timing (which bindy
ADR-0006 depends on).

### Verification
`make regression` green (fmt-check, clippy and the full test suite for both
feature builds, deploy-validate). Full lifecycle validated live against BIND 9.18.50
(2026-09-27): PATCH-enable signed the zone with no query loss; `GET /ds`
digest byte-identical to `dnssec-dsfromkey -2`; naive removal refused 409;
insecure + checkds unsigned the zone; removal then accepted. No new crate
dependencies (local base64 decoder documented in `src/dnssec.rs`).

### Impact
- [ ] Breaking change (zone-status response gains an optional `dnssec`
      field; existing fields unchanged)
- [ ] Requires cluster rollout (new optional `BIND_KEY_DIR` env + RO
      key-directory mount to enable the DS endpoint)
- [ ] Config change only
- [ ] Documentation only

## [2026-09-27 18:50] - ADR-0001: DNSSEC lifecycle transitions on live zones (roadmap 07)

**Author:** Erick Bourgeois

### Changed
- `docs/adr/0001-dnssec-lifecycle-transitions.md` (new, status Proposed):
  answers roadmap 07's three design questions against the BIND 9.18 ARM /
  DNSSEC guide **and** a live BIND 9.18.50 instance (podman, zone managed via
  `rndc addzone` exactly as bindcar does):
  1. **Enable** = `rndc modzone` (adds `dnssec-policy` + `inline-signing yes`)
     **plus `rndc reconfig`** — verified that modzone alone persists the
     policy to the NZD without applying it, and that per-zone `reload` and
     `rndc sign` do not activate it either. No freeze/thaw. No query loss
     observed through any transition. `RndcClient` gains `reconfig()`.
  2. **Disable** is a guarded two-phase transition through the built-in
     `dnssec-policy "insecure"` (the officially documented reversion path);
     PATCH gets merge semantics (absent field = no change) and a request that
     would drop the directive from a still-signed zone is refused with a
     specific error — verified live that omitting the directive abruptly
     unsigns the zone (DNSKEY/RRSIG gone immediately) at the next reconfig.
     DS-withdrawal confirmation exposed as
     `POST /api/v1/zones/{name}/dnssec/checkds`.
  3. **DS retrieval** is a sub-resource (`GET /api/v1/zones/{name}/ds`),
     computed in-process from the public `K*.key` files (read-only
     key-directory mount); the zone-status DNSSEC block (incl. the per-key
     rollover timing bindy ADR-0006 needs) is parsed from
     `rndc dnssec -status`, not from `.state` files.
- `.github/community/07-dnssec-lifecycle.md`: status ⛔ → 🔶 (ADR drafted),
  ADR task checked off with a pointer; remaining tasks stay blocked until the
  ADR is Accepted.
- `ROADMAPS.md`: row 07 updated to match.

### Why
Roadmap 07 requires the ADR before any code, and requires its central
question (is enabling DNSSEC via `rndc modzone` safe on a live zone?)
answered against documentation and a live instance rather than assumed. The
live run surfaced two facts the design must encode: modzone stores but does
not apply a dnssec-policy, and omitting the directive unsigns a zone with no
grace period.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] Documentation only

## [2026-09-27 16:05] - Roadmap 07: record the key-state/rollover-timing gap and its bindy consumer

**Author:** Erick Bourgeois

### Changed
- `.github/community/07-dnssec-lifecycle.md`: gap 3 (zone status) made
  concrete — BIND9 key `.state` files / `rndc dnssec -status` hold the key
  timing metadata nothing exposes; new post-ADR task for per-key role, state
  and next/last rollover timestamps in the zone-status DNSSEC block; noted
  bindy ADR-0006 as the downstream consumer whose
  `DNSZone.status.dnssec.nextKeyRollover`/`lastKeyRollover` stay null until
  this ships.
- `ROADMAPS.md`: row 07 note updated with the bindy dependency.

### Why
bindy roadmap 07 (DS record status reporting, ADR-0006) shipped 2026-09-27
deriving everything it can from the DNS plane; key rollover timing cannot be
derived that way and was deferred to bindcar. Filed here so the dependency is
tracked where the work has to happen.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] Documentation only

## [2026-09-19 01:00] - Feature-gate the HTTP server (roadmap 02 phases 2-4)

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`: `axum`, `tower`, `tower-http`, `utoipa`, `utoipa-swagger-ui`
  and `tower_governor` are now optional behind a new `server` feature.
  `default = ["server", "tls"]`. `tls` implies `server` (TLS is the transport
  *for* the server); `k8s-token-review` implies `server` (it is axum
  middleware). The `[[bin]]` target carries `required-features = ["server"]` —
  the binary *is* the server, so `--no-default-features` builds the library
  alone.
- `src/lib.rs`: `auth`, `middleware`, `records`, `types` and `zones` are gated
  on `server`. The crate-root re-exports now come from `zones_types` /
  `records_types` instead of `zones` / `records`, so `bindcar::ZoneConfig` and
  friends keep resolving in a library-only build — which is what the phase 1
  type split existed to enable.
- `src/zones_types.rs`, `src/records_types.rs`: `ToSchema` is applied through
  `#[cfg_attr(feature = "server", derive(ToSchema))]` (the roadmap's Option A),
  so the types carry OpenAPI schemas when the server is present and drop the
  utoipa dependency when it is not.
- `src/rate_limit.rs`: only the `tower_governor` re-export is gated;
  `RateLimitConfig` is pure configuration and stays available.
- `Makefile` / `.github/workflows/build.yaml`:
  `make check-no-default-features` now also builds
  `examples/use_shared_types.rs` as a library-only consumer.

### Why
Completes phases 2-4 of `.github/community/02-feature-gate-http-server.md`. A
consumer importing bindcar purely for its data types was inheriting the entire
HTTP server stack.

**Measured: 178 → 98 crates, 80 shed (45%)**, against the 82 the roadmap
predicted. Unlike the `tls` feature's 8-crate saving, this one is large: the
whole axum/tower/utoipa stack leaves the graph.

### Impact
- [ ] Breaking change
- [x] API change (additive: new `server` feature; default behaviour unchanged)
- [ ] Config change only
- [ ] Documentation only

No change for any existing user. The default build has exactly the same
capabilities, and every public path is unchanged — verified by compiling a probe
that imports all 18 library-facing types under **both** feature configurations
and asserts they are the same types.

Verified: `cargo fmt --check`; clippy `-D warnings` under `--all-features` and
`--no-default-features`; `cargo test` 357 passing with defaults and 202 in the
library-only build; `examples/use_shared_types.rs` builds with
`--no-default-features`; `make tls-transport-test` 23/23.

### Remaining on roadmap 02
Phases 5-6: cut a release, and have bindy set `default-features = false` to
actually collect the saving. Neither can be done from this repo alone.

## [2026-09-19 00:00] - Put TLS behind an optional `tls` cargo feature

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`: `rustls`, `tokio-rustls`, `rustls-pki-types`, `hyper` and
  `hyper-util` are now `optional = true` behind a new `tls` feature, with
  `default = ["tls"]`.
- `src/tls.rs`: split by dependency rather than by file. `TlsSettings`,
  `resolve_tls_settings()`, `scheme_for()`, `TlsError` and
  `DEFAULT_RELOAD_INTERVAL_SECS` are always compiled — none of them touch
  rustls. `build_server_config()`, `build_client_verifier()`, `fingerprint()`
  and `TlsReloader` are gated. `TlsError`'s read variants now carry a rendered
  `reason: String` instead of a `rustls_pki_types::pem::Error`, which is what
  lets the error type exist in a build without rustls.
- `src/main.rs`: the TLS serve path, `serve_tls()` and
  `spawn_tls_reload_task()` are gated; the plaintext path is unchanged.
- `Makefile`: `check-no-default-features` target (build + clippy + test).
- `.github/workflows/build.yaml`: runs it in the Clippy job.

### Added
- `src/main.rs`: `TLS_SUPPORTED` and `check_tls_support()` — a binary built
  without the feature **refuses to start** when TLS options are supplied,
  instead of ignoring them. The CLI flags are always accepted by the parser so
  the result is an actionable error rather than "unknown argument".
- `src/main_test.rs`: 3 tests (TDD, RED confirmed) covering the refusal, the
  three permitted combinations, and that `TLS_SUPPORTED` tracks `cfg!`.

### Why
TLS is not required for every deployment, and roadmap 05 put `rustls` and
`tokio-rustls` into the **default** dependency graph for the first time — they
previously arrived only through `kube`, which is itself optional. A consumer
using bindcar purely as a types library was paying for a crypto stack it never
calls.

`--no-default-features` now sheds 8 crates: `rustls`, `tokio-rustls`,
`rustls-webpki`, `rustls-pki-types`, `ring`, `untrusted`, `zeroize` and
`getrandom 0.2` (178 → 170). Fewer than the ~30 first estimated — that figure
was the `tokio-rustls` *subtree*, which overlaps almost entirely with crates
already present. The 8 are the whole crypto/TLS stack, so the supply-chain
reduction is more meaningful than the count suggests.

`default = ["tls"]` rather than `default = []` is deliberate: shipping release
artifacts without a feature operators need has burned this project before —
v0.7.1 images were built without `k8s-token-review`, leaving bindy unable to run
its configured auth mode on the stock image at all (see bindy guide 54 §12). CI
passes `--features k8s-token-review`, which does not disable defaults, so
release binaries keep TLS.

### Impact
- [ ] Breaking change
- [x] API change (additive: new `tls` feature; default behaviour unchanged)
- [ ] Config change only
- [ ] Documentation only

No behaviour change for any existing deployment — the default build is
byte-for-byte equivalent in capability.

Verified: `cargo fmt --check`; clippy `-D warnings` under both `--all-features`
and `--no-default-features`; `cargo test` 357 passing with the feature on and
337 with it off; `make tls-transport-test` 23/23; `make docs`. Also confirmed by
hand that a `--no-default-features` binary refuses `BIND_TLS_CERT` with the
actionable error and still serves plaintext normally.

## [2026-09-18 04:00] - TLS certificate hot-reload (roadmap 06); new roadmaps 06 and 07

**Author:** Erick Bourgeois

### Added
- `src/tls.rs`: `TlsReloader` holds the live `rustls::ServerConfig` behind an
  `RwLock<Arc<..>>`; `fingerprint()` digests the certificate, key and client CA
  **contents** with SHA-256; `reload_if_changed()` rebuilds and swaps only when
  the digest moved and the new material builds. `DEFAULT_RELOAD_INTERVAL_SECS`
  is 60.
- `src/main.rs`: `serve_tls()` now reads the config per accepted connection
  instead of capturing one `TlsAcceptor`, so a swap reaches new connections
  while established ones finish under the certificate they started with.
  `spawn_tls_reload_task()` polls on the interval and also reloads on `SIGHUP`
  (Unix).
- `src/cli.rs`: `--tls-reload-interval` / `BIND_TLS_RELOAD_INTERVAL`.
- `src/tls_test.rs`: 7 new tests (TDD, RED confirmed) — digest stability, digest
  sensitivity to each of the three files, a valid renewal swapping, a corrupt
  renewal *not* swapping and recovering on the next poll, a mismatched
  cert/key pair being rejected, and interval `0` disabling.
- `integration-test/tls-transport.sh`: new section 7/7, 8 assertions — asserts
  the **served certificate subject** actually changes, that an incomplete
  renewal neither swaps nor interrupts service, that the failure is logged, that
  the pid is unchanged across rotation, and that `=0` keeps the startup cert.
- `.github/community/06-tls-certificate-reload.md`, `07-dnssec-lifecycle.md`:
  NEW roadmaps, both indexed in `README.md` and `ROADMAPS.md`. 06 is now closed
  ✅ by this change; 07 is ⛔ and explicitly gated on an ADR first.

### Changed
- `docs/src/advanced/tls.md`: the "Certificate rotation needs a restart" note is
  replaced by a Certificate rotation section covering the interval, `SIGHUP`,
  why established connections are unaffected, why a failed reload is deliberately
  a non-event, and why detection is by content rather than mtime.
- `docs/src/operations/env-vars.md`: `BIND_TLS_RELOAD_INTERVAL`.

### Why
Roadmap 05 shipped TLS with a documented limitation: certificates loaded once at
startup, so a cert-manager renewal needed a pod rollout — and because bindcar is
a sidecar, that rollout restarts the BIND9 operand with it. Rotating a
certificate should not cost DNS availability. Documenting the gap was not the
same as tracking it, hence roadmap 06.

The design decision worth recording: **a failed reload keeps the previous
certificate serving**, which is the opposite of the startup rule where bad TLS
material is fatal. At startup, continuing would mean silently serving plaintext;
during a reload there is already a working configuration in memory, so retaining
it is strictly safer than failing or downgrading. This is what makes non-atomic
renewals safe — a poll that catches a new certificate beside a stale key sees
`KeyMismatch`, declines the swap, and succeeds on the next pass.

### Impact
- [ ] Breaking change
- [x] API change (additive: new flag/env var; default 60s changes runtime
      behaviour from "never reload" to "reload on renewal")
- [ ] Config change only
- [ ] Documentation only

`BIND_TLS_RELOAD_INTERVAL=0` restores the previous startup-only behaviour
exactly.

Verified: `cargo fmt --check`, `cargo clippy --all-targets --all-features -D
warnings`, `cargo test` (354 passing), `make tls-transport-test` (23/23),
`make docs`. Also confirmed manually against a live listener: served subject
went `CN=cert-ONE` → (mismatched pair written, still `CN=cert-ONE`, `KeyMismatch`
logged) → `CN=cert-TWO`, with no restart.

## [2026-09-18 03:00] - Fix two CI failures on PR #124 (TLS e2e certs, docs OpenAPI race)

**Author:** Erick Bourgeois

### Fixed
- `integration-test/tls-transport.sh`: the mTLS assertion failed on the Ubuntu CI
  runner while passing on macOS. The test certificates were generated without
  explicit X.509 extensions, inheriting whatever the platform's `openssl.cnf`
  supplies — locally that gave the CA `basicConstraints critical CA:TRUE`, on the
  runner it did not, so rustls' `WebPkiClientVerifier` could not build a path and
  rejected an otherwise valid client certificate. Server-only TLS passed on both
  because it performs no chain validation.

  Every extension is now stated explicitly: the CA gets
  `basicConstraints=critical,CA:TRUE` and `keyUsage=critical,keyCertSign,cRLSign`;
  client leaves get `CA:FALSE`, `keyUsage` and `extendedKeyUsage=clientAuth` via
  `-extfile`; the server leaf gets `serverAuth` plus its SAN. Three guards now run
  straight after generation (`CA:TRUE` present, `clientAuth` present,
  `openssl verify` succeeds) so a bad fixture fails at the point of creation, and
  the mTLS assertion dumps curl `-v`, the certificate extensions and the server
  log on failure instead of just timing out silently.

- `Makefile` (`docs-openapi`): the target ran `cargo run & sleep 3` then curled the
  spec. On a cold CI checkout those 3 seconds were spent **compiling**, so curl hit
  a port with nothing behind it. It now runs `cargo build --quiet` first, launches
  `./target/debug/bindcar` directly, and polls the endpoint for up to 30s, aborting
  early with the server log if the process exits.

### Why
Both surfaced on PR #124. The docs one is a latent race that existed before this
branch but was masked: the previous `|| echo "Failed to fetch..."` swallowed the
error, so `make docs` reported success while publishing a stale
`docs/site/openapi.json`. Making the step exit non-zero (the previous changelog
entry) is what turned it into a visible failure — the right outcome, but it needed
the race fixed too.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [ ] Documentation only

Test and build tooling only — no `src/` change, and **no defect in the TLS
implementation itself**: the mTLS failure was in the test's certificate fixtures,
not in bindcar's verifier.

Verified: `cargo fmt --check`, `cargo clippy --all-targets --all-features -D
warnings`, `cargo test` (347 passing), `./integration-test/tls-transport.sh`
(15/15), and `make docs` — the last re-run after deleting `target/debug/bindcar`
to reproduce CI's cold-build path.

## [2026-09-18 02:00] - Roadmap 02 phase 1: split pure data types out of the HTTP handlers

**Author:** Erick Bourgeois

### Added
- `src/zones_types.rs`: NEW (303 lines) — `SoaRecord`, `DnsRecord`, `ZoneConfig`
  (with `to_zone_file()`), `CreateZoneRequest`, `ModifyZoneRequest`,
  `ZoneResponse`, `ServerStatusResponse`, `ZoneInfo`, `ZoneListResponse` and the
  `ZONE_TYPE_*` constants. Imports only `serde` and `utoipa::ToSchema`.
- `src/records_types.rs`: NEW (94 lines) — `AddRecordRequest`,
  `RemoveRecordRequest`, `UpdateRecordRequest`, `RecordResponse` and the
  `default_ttl()` serde default they reference.

### Changed
- `src/zones.rs` (1639 → 1361) and `src/records.rs` (547 → 474): the pure types
  moved out and are re-exported with `pub use`, so `bindcar::ZoneConfig`,
  `bindcar::zones::ZoneConfig` and `bindcar::records::AddRecordRequest` all
  resolve exactly as before.
- `src/lib.rs`: registered `pub mod zones_types;` and `pub mod records_types;`.

### Why
Phase 1 of `.github/community/02-feature-gate-http-server.md` — a pure,
independently mergeable refactor that moves the module boundary so the HTTP
stack can later go behind a `server` cargo feature. A consumer importing only
bindcar's data types currently inherits all 178 crates in the graph.

The roadmap's driver was **re-measured** and corrected in the same pass: its
headline justification (a duplicate `sha2 0.10.x` via `utoipa-swagger-ui` →
`rust-embed`) no longer exists — `rust-embed-utils v8.12.0` now ships
`sha2 0.11`, resolving that item upstream. The real, measured win is larger:
**82 of 178 crates (46%) are reachable only through the server stack** and would
be shed by `--no-default-features`.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [ ] Documentation only

Pure refactor — no behaviour change and no public path change. Verified by
compiling a probe that imports every type through its old crate-root path, its
old module path and its new module path, asserting they are the same type.
`cargo fmt --check`, `cargo clippy --all-targets --all-features -D warnings`,
`cargo test` (347 passing) and `cargo build --examples` all clean.

Note: `ModifyZoneRequest` is **not** re-exported at the crate root, while its
siblings are. That predates this change (identical at `82d4dc5`) and was left
alone rather than silently widening the public API.

## [2026-09-18 00:00] - TLS transport for the HTTP API (roadmap 05) + roadmap status corrections

**Author:** Erick Bourgeois

### Added
- `src/tls.rs`: NEW module. `resolve_tls_settings()` resolves the transport
  configuration fail-closed; `build_server_config()` loads the PEM material and
  builds the `rustls::ServerConfig`, with an optional `WebPkiClientVerifier` for
  mutual TLS; `scheme_for()` reports the active scheme. `TlsError` carries a
  distinct variant per failure so startup errors are actionable.
- `src/tls_test.rs`: NEW, 13 unit tests written first (TDD) — plaintext default,
  cert+key, mTLS, half-configured rejection, empty-string-as-unset, and the PEM
  read/parse failure paths.
- `src/cli.rs`: `--tls-cert`, `--tls-key`, `--tls-client-ca`, each with a
  `BIND_TLS_*` environment equivalent (clap `env` feature enabled).
- `src/main.rs`: TLS resolved before anything binds; `serve_tls()` runs a manual
  accept loop wrapping each connection with `tokio_rustls::TlsAcceptor` and
  injecting `ConnectInfo` so the rate limiter's `PeerIpKeyExtractor` keeps
  working; `warn_plaintext_transport()` warns when serving plaintext on a
  non-loopback address.
- `integration-test/tls-transport.sh`: NEW e2e — 15 assertions covering a real
  TLS handshake, plaintext refused on a TLS port, mTLS rejecting both a missing
  and an untrusted client certificate, and every misconfiguration exiting
  non-zero. Needs no BIND9 or cluster.
- `Makefile`: `tls-transport-test` / `tls-transport-test-ci` targets; the e2e is
  now the first stage of `ci-e2e`.
- `docs/src/advanced/tls.md`: NEW user guide — configuration, mTLS,
  fail-closed matrix, cert-manager provisioning, probe configuration under TLS
  and mTLS, service-mesh interaction, protocol details.
- `docs/src/operations/env-vars.md`: `BIND_TLS_CERT`, `BIND_TLS_KEY`,
  `BIND_TLS_CLIENT_CA`.
- `docs/src/advanced/security.md` + `docs/mkdocs.yml`: transport-security
  section and nav entry.

### Changed
- `Cargo.toml`: added `rustls`, `tokio-rustls`, `rustls-pki-types`, `hyper`,
  `hyper-util` as direct dependencies. All five were already in `Cargo.lock`
  transitively (hyper/hyper-util via axum, rustls/tokio-rustls via kube), so the
  dependency graph does not widen. `ring` is pinned as the crypto provider to
  match kube's `rustls-tls`, since two providers panic at runtime. `clap` gained
  the `env` feature.
- `src/main.rs`: the Swagger URL in the startup banner now follows the active
  scheme instead of hardcoding `http://`, and is only logged when the docs are
  actually mounted.

### Fixed
- `Makefile` (`docs-openapi`): the target started bindcar without
  `BIND_ENABLE_DOCS=true` (so `/api/v1/openapi.json` was never mounted) and bound
  `0.0.0.0` (which the startup auth-posture guard refuses), then swallowed the
  failure — `docs/site/openapi.json` had been silently stale. Now binds loopback,
  enables docs, supplies placeholder RNDC credentials, and fails the build
  instead of continuing.

### Roadmaps
- `.github/community/05-api-transport-tls.md`: migrated in from the external set
  now that the fix has shipped, and closed ✅. It was deliberately held outside a
  public repository while it described an unremediated weakness in shipped code.
- `.github/community/04-standalone-out-of-cluster.md`: **corrected** ✅ → 🔶. Only
  Phase 1 of 5 shipped; Phases 2–5 have no implementation (`zone_transport.rs`,
  `instance.rs`, `packaging/` and the five docs pages do not exist). The previous
  ✅ read the `drone` subcommand as the whole roadmap.
- `.github/community/03-bind9-full-zone-config.md`: **corrected** 🔶 → ✅. The
  `raw_options` catch-all round-trips every unmodelled option, which is what the
  doc's success criteria require; the earlier hedge measured it against a goal
  the design deliberately does not pursue.
- `ROADMAPS.md` and `.github/community/README.md`: security section added, both
  corrections reflected, reserved-number block retired.

### Why
bindcar's REST API carried a privileged bearer credential — a ServiceAccount
token or `BIND_API_TOKEN` — over plaintext on every zone operation, readable by
anything observing the pod network. Authentication proves identity; it does
nothing for confidentiality, and the credential exposed is the one authorizing
zone create/reload/delete. Derived from bindy audit finding P2-4.

### Impact
- [ ] Breaking change
- [x] API change (additive: TLS is opt-in; plaintext remains the default)
- [ ] Config change only
- [ ] Documentation only

Verified: `cargo fmt --check`, `cargo clippy --all-targets --all-features -D
warnings`, `cargo test` (347 passing), `make tls-transport-test` (15/15),
`make docs`. Manually confirmed a TLS 1.3 handshake, mTLS accepting a trusted
client certificate and rejecting both an absent and an untrusted one.

## [2026-09-08 00:00] - Fix CodeQL alert #7: early-return guard for the readiness zone_dir probe

**Author:** Erick Bourgeois

### Changed
- `src/main.rs`: extracted the readiness zone-directory probe out of
  `ready_check` into a new `probe_zone_dir(zone_dir: &str) -> bool` helper that
  uses an **early-return** guard (`if !is_normalized_zone_dir(..) ||
  contains("..") { return false; }`) leaving `tokio::fs::metadata` in
  straight-line code. `ready_check` now just calls it.
- `src/main_test.rs`: NEW tests (written first, TDD) —
  `test_probe_zone_dir_rejects_non_normalized_paths`,
  `test_probe_zone_dir_rejects_missing_directory`,
  `test_probe_zone_dir_rejects_regular_file`,
  `test_probe_zone_dir_accepts_existing_directory`.
- `src/zones.rs`: documented the required guard *shape* on
  `is_normalized_zone_dir` — early return, not if/else, with guard and sink in
  the same function.

### Why
CodeQL alert #7 (`rust/path-injection`, high) flagged
`tokio::fs::metadata(&state.zone_dir)` in `ready_check` and failed the CodeQL
check on PR #114. The flow is the same false positive as dismissed alerts
#1/#4/#5 — `/api/v1/ready` takes no parameters and `zone_dir` is `BIND_ZONE_DIR`
operator config canonicalized at startup by `resolve_zone_dir`; CodeQL taints it
only because it arrives via the axum `State` extractor.

The branch had already added the inline `contains("..")` sanitizer to both
filesystem sinks, and CodeQL accepted only one of them: `zones::list_zones`
(early-return guard, sink in straight-line code) cleared, while `ready_check`
(`if bad { false } else { ...sink... }`) stayed flagged. The barrier guard does
not take effect for a sink inside the `else` arm of an if-expression. Adopting
the shape that demonstrably worked fixes the alert at the source rather than
dismissing it again, and matches the early-return rule in
`.claude/rules/rust-style.md`.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [ ] Documentation only

No behavior change to `/api/v1/ready`: the same four rejection paths return
`zone_dir: error` and the same log lines are emitted. `cargo fmt`, `cargo clippy
--all-targets --all-features -- -D warnings` and `cargo test` (331 tests) all
pass.

## [2026-09-08] - Dependabot auto-merge: approval now releases a held PR

**Author:** Erick Bourgeois

### Fixed
- `.github/workflows/dependabot-auto-merge.yaml`: the workflow only triggered on
  `pull_request`, so approving a held PR re-ran nothing and it sat open forever.
  Added a `pull_request_review: [submitted]` trigger, gated on
  `review.state == 'approved'` so a `changes_requested` or `commented` review is
  not treated as a merge signal.

### Changed
- `.github/workflows/dependabot-auto-merge.yaml`: merge eligibility is decided
  once in a new `Classify` step whose `auto-merge` output both the `auto-merge`
  and `hold-major` jobs branch on, so their conditions cannot drift apart.
  Eligible when patch/minor, **or** a human approved it, **or** the new version
  contains no `.` (a commit SHA — an action pinned to a moving tag with no
  release, which can never yield a semver delta).

- `.github/workflows/dependabot-auto-merge.yaml`: the metadata job gated on
  `github.actor == 'dependabot[bot]'`. github.actor flips to a human the moment
  anyone merges, rebases or pushes to a Dependabot branch — and on a
  `pull_request_review` event it is the *reviewer*, never the bot — so the whole
  workflow would have skipped on every review. Now gates on
  `github.event.pull_request.user.login`, matching the sibling repos.

### Why
`dependabot/fetch-metadata` reports a *group's* update-type as the highest across
its members, and classifies an update with no comparable version as
`semver-major`. Combined with the workflow only triggering on `pull_request`,
that left grouped PRs held open with no way for a human to release them:
approving one re-ran nothing. Ported from the sceau investigation.

### Impact
- [ ] Breaking change
- [x] Config change only
- [ ] Documentation only

## [2026-09-07 00:00] - Group all Docker base-image updates (chainguard, distroless, debian, rust, alpine)

**Author:** Erick Bourgeois

### Changed
- `.github/dependabot.yml`: replaced the `docker` group's
  `update-types: [minor, patch]` filter with a `docker-base-images` group
  matching `patterns: ["*"]`. Dependabot's group `update-types` only
  understands major/minor/patch; a digest-only bump (same tag, new sha256)
  carries no SemVer delta, so the filter silently excluded the
  digest-pinned images — `gcr.io/distroless/cc-debian13`,
  `cgr.dev/chainguard/wolfi-base`, `cgr.dev/chainguard/glibc-dynamic` and
  `debian:13-slim` — from the group, opening one PR per image per week.
- `.github/dependabot.yml`: documented the full base-image inventory per
  Dockerfile variant, the reason the group carries no `update-types` filter,
  and the multi-arch manifest-list review requirement.

### Why
All four Dockerfile variants under `docker/` were already in Dependabot's
scan scope (the docker ecosystem matches every `/dockerfile/i` filename in
the configured directory), but only the SemVer-tagged images (`rust`,
`alpine`) were landing in the grouped PR. Grouping every base-image update
into one weekly PR cuts review noise without losing coverage.

### Impact
- [ ] Breaking change
- [ ] API change
- [x] Config change only
- [ ] Documentation only

Safety note: `dependabot/fetch-metadata` reports the *highest* SemVer change
in a PR, so a grouped PR containing a base-image major bump still resolves to
`version-update:semver-major` and is held for manual review by
`.github/workflows/dependabot-auto-merge.yaml`.

## [2026-09-07 18:30] - Restore rustfmt formatting in src/main.rs

**Author:** Erick Bourgeois

### Changed
- `src/main.rs`: Reformatted the `ready_check` zone-directory guard with
  `cargo fmt`. The CodeQL path-injection guard added previously (bug-076) was
  committed unformatted, so `make fmt-check` — the first step of the
  `make regression` gate — failed even though every test passed.

### Why
`cargo fmt --check` runs in CI; an unformatted tree fails the build. No
behavioural change: the guard logic is byte-identical, only line breaks moved.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [x] Formatting only

## [2026-07-13 22:36] - Dependabot auto-merge gated on a self-contained e2e run

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/dependabot-auto-merge.yaml`: NEW — on every Dependabot PR,
  runs the full e2e gate (via the reusable e2e workflow). Patch/minor updates
  get auto-merge (squash) enabled on green; major updates are held open with a
  comment for manual review; any failure leaves the PR open with a comment.
  Ported from the bindy repo's identical automation.
- `.github/workflows/e2e.yaml`: NEW — reusable (`workflow_call` /
  `workflow_dispatch`) self-contained e2e workflow: drone integration test +
  kind e2e, image built locally (no registry, no cross-workflow timing), all
  logic in the `ci-e2e` Makefile target. Also triggers on PRs touching the e2e
  plumbing itself.
- `Makefile`: NEW `ci-e2e` target — `cargo build` + drone integration test,
  then `kind-e2e` on a dedicated `bindcar-e2e` cluster.
- `.github/workflows/build.yaml`: NEW `ci-gate` job ("PR Checks Passed") — a
  single stable aggregate status-check context over all PR jobs (incl. Kind
  E2E and Drone Integration Test), for use as a branch-protection required
  check, mirroring bindy's `pr.yaml` pattern.
- Repo settings (GitHub, not code): "Allow auto-merge" enabled. The `main`
  ruleset still needs required status checks ("PR Checks Passed",
  "Verify Signed Commits") added — pending manual approval.

### Why
Dependabot opens up to ~10 PRs weekly; low-risk (patch/minor) bumps that pass
the full e2e suite should merge themselves, with majors and failures held for
human review — the same automation already proven in the bindy repo.

### Impact
- [ ] Breaking change
- [ ] API change
- [x] Config change only
- [ ] Documentation only

## [2026-07-05 11:45] - Runtime-select auth mode: shared-secret and TokenReview mutually exclusive

**Author:** Erick Bourgeois

### Changed
- `src/auth.rs`: added `shared_secret_configured()` (BIND_API_TOKEN set → true).
  `authenticate()` now consults the Kubernetes TokenReview API **only when
  shared-secret mode is not selected** — the two modes are mutually exclusive.
  Refactored `has_real_auth()` to reuse the helper.
- `src/main.rs`: the A2 fail-closed TokenReview authorization guard runs **only
  in TokenReview mode**; shared-secret mode logs that TokenReview is not active.
- `src/auth_test.rs`: added `auth_mode_selection_tests`.
- `docs/src/operations/authentication.md`: rewrote "Authentication Modes" — the
  mode is now runtime-selected by `BIND_API_TOKEN` (the published image always
  has the feature compiled in).

### Why
Shipping the `k8s-token-review` feature in the published image made TokenReview
AND'd onto every request whenever the feature was compiled, and the A2 guard
required an allowlist — which broke shared-secret/drone deployments: the kind e2e
crashed at startup, and even past it, every shared-secret request would have
401'd via TokenReview (a single Bearer token cannot be both the shared secret and
a valid ServiceAccount token). Making the modes mutually exclusive lets one image
serve both bindy (TokenReview) and drone/shared-secret deployments.

### Verified
Feature-enabled binary in shared-secret mode, no cluster: starts (guard skipped);
no token / wrong token → 401; **right token → 200** (TokenReview skipped — would
have 401'd if it had run). `make regression` green (351 tests incl. the new
mode-selection tests). TokenReview mode (no `BIND_API_TOKEN`) is unchanged — the
fail-closed guard is intact.

### Impact
- [x] Fixes shared-secret/drone auth in the feature-enabled image (kind e2e)
- [x] TokenReview mode unchanged; A2 fail-closed guarantee preserved
- [ ] Breaking change (a shared-secret deployment that also expected TokenReview
      enforcement — impossible with one Bearer token — now cleanly uses shared
      secret only)

## [2026-07-05 09:30] - Ship k8s-token-review in published binaries; pin k8s-openapi version via feature

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/build.yaml`: the `Build binary` step now passes
  `extra-args: "--features k8s-token-review"`. CI already lint/tested both feature
  sets, but the **shipped** release binary was built feature-less, so the
  published image could not perform Kubernetes TokenReview and tripped the
  startup guard under bindy's config (the "Mode B" blocker).
- `Cargo.toml`: the `k8s-token-review` feature now also enables
  `k8s-openapi/v1_32`, pinning the API version. Previously the version came only
  from a dev-dependency (tests) plus the `K8S_OPENAPI_ENABLED_VERSION` env var
  (release builds), so `cargo build --release --features k8s-token-review`
  without that env panicked ("None of the v1_* features are enabled").
- Removed `K8S_OPENAPI_ENABLED_VERSION` from `Makefile`, the `build.yaml` env,
  and the `Cross.toml` aarch64 passthrough — the feature is now the single source
  of truth. (The env acts as a feature toggle: env `1.33` alongside the pinned
  `v1_32` hard-errors "Both v1_32 and v1_33 features enabled", so keeping both was
  a latent footgun.)

### Why
bindy runs bindcar with TokenReview enabled; the default (`default = []`) binary
lacks the `kube`/`k8s-openapi` path. Pinning the version in the feature makes the
release build work on host cargo AND in the aarch64 `cross` container with no env
var to forget or mismatch.

### Verified
`cargo build --release --features k8s-token-review` (env unset) compiles (pulls
`kube v4.0.0`, `k8s-openapi 0.28`); `make regression` (env unset) green — clippy
+ unit/doctests for both feature sets.

### Follow-up (separate repo)
The `firestoned/github-actions` `rust/generate-sbom` action has no `features`
input, so the SBOM is generated feature-less and omits `kube`/`k8s-openapi`. Add
a `features`/`extra-args` input there and pass `--features k8s-token-review` so
the SBOM matches the shipped binary. Not fixed inline (composite-action rule).

### Impact
- [x] Published images can now do TokenReview (fixes bindy Mode B)
- [x] `cargo build --release --features k8s-token-review` needs no env var
- [ ] Breaking change
- [x] CI/CD + build config

## [2026-07-04 13:10] - Fix nsupdate builder COPY: remap /lib to /usr/lib (usrmerge)

**Author:** Erick Bourgeois

### Changed
- `docker/Dockerfile`, `docker/Dockerfile.chainguard`: the nsupdate builder now
  stages libs under `/staging/usr/...` only, remapping any `ldd`/`LD_TRACE` dep
  resolved under `/lib` or `/lib64` to `/usr/lib`. Previously `cp --parents`
  created a real `/staging/lib` directory, and `COPY --from=nsupdate /staging/ /`
  failed with `cannot copy to non-directory: .../lib` because the runtime bases'
  `/lib` is a usrmerge **symlink** to `/usr/lib`.

### Why
The first CI build of the distroless image reached the final COPY and failed on
the `/lib` symlink collision. Debian's `bind9-dnsutils` resolves several deps
(e.g. `/lib/x86_64-linux-gnu/…`) under the symlinked `/lib`.

### Verified
Restaged from the Debian builder with the remap: top-level staged dir is `usr`
only (no `/staging/lib`), and the staged `nsupdate 9.20.23` executes in the real
`cc-debian13` base. A11 digest pins intact; `make regression` green.

### Impact
- [x] Fixes the docker build (distroless + chainguard nsupdate bundling)
- [ ] Documentation only

## [2026-07-04 12:40] - Drone integration test uses ISC bind9 image

**Author:** Erick Bourgeois

### Changed
- `integration-test/drone-external-bind9.sh`: default `BIND9_IMAGE` switched from
  `ubuntu/bind9:latest` to the ISC official `internetsystemsconsortium/bind9:9.18`
  (matching `kind-e2e.sh`). The ISC entrypoint is `named -u bind` (no foreground
  flag; its default CMD is replaced when we pass args), so the `docker run` args
  now pass `-g -c /etc/bind/named.conf` (foreground + log to stderr) instead of
  just `-c /etc/bind/named.conf`.

### Why
Standardize both integration harnesses on the canonical, version-pinned ISC
image. `ubuntu/bind9` is a downstream repackage; ISC is upstream.

### Verified
Ran the drone integration test end-to-end against `internetsystemsconsortium/bind9:9.18`:
zone create (201) → SOA present → record add (201) → dig resolves 1.2.3.4 →
delete → absent → zone delete → absent. PASSED.

### Impact
- [ ] Breaking change
- [x] Test harness only
- [ ] Documentation only

## [2026-07-04 12:15] - Bundle nsupdate in the published Chainguard + distroless images

**Author:** Erick Bourgeois

### Changed
- `docker/Dockerfile.chainguard`: added a Wolfi builder stage (`bind-tools`) that
  stages `nsupdate` + its shared-library deps (glibc core excluded — the
  glibc-dynamic runtime provides it), then `COPY --from=nsupdate /staging/ /`
  into the runtime. Wolfi matches the glibc-dynamic runtime's layout so libs land
  in `/usr/lib` (default search path — no `LD_LIBRARY_PATH`, so the A-5 child-env
  scrubbing is unaffected). Builder digest pinned (A11).
- `docker/Dockerfile`: same technique with a Debian 13 builder (`bind9-dnsutils`)
  matching the `cc-debian13` runtime. Builder digest pinned (A11).
- Lib enumeration uses `LD_TRACE_LOADED_OBJECTS=1 <binary>` (the glibc loader's
  built-in trace) rather than `ldd`, which Wolfi does not ship.

### Why
After reverting record management to the `nsupdate` CLI, the runtime image must
contain `nsupdate`. The published Chainguard/distroless images did not, so record
operations failed with HTTP 500 "Failed to spawn nsupdate process" — caught by
the kind e2e (which runs the pushed Chainguard image): zone create (RNDC) passed,
record add 500'd. chef/.local already had `bind-tools`; this closes the gap for
the two published variants.

### Verified
Staged `nsupdate` + non-core libs from the Wolfi builder and executed it inside
the real `cgr.dev/chainguard/glibc-dynamic` base (base glibc + staged bind libs
only) — `nsupdate 9.20.24` ran. `make regression` green; all four FROM lines
across both Dockerfiles are `@sha256`-pinned (A11).

### Impact
- [x] Larger published images (add nsupdate + ~24 bind/openssl libs)
- [x] Fixes record management in the Chainguard/distroless images + the CI e2e
- [ ] Documentation only

## [2026-07-04 11:30] - Fix CI: deploy-validate uses grep, not rg

**Author:** Erick Bourgeois

### Changed
- `scripts/validate-deploy.sh`: replaced `rg` (ripgrep) with POSIX `grep -E` for
  the A5/A11/A12 checks. GitHub Actions runners do not ship ripgrep, so
  `make regression` failed in CI with `rg: command not found` (and the
  `rg ... || fail` falsely reported the PSA check failing). Committed CI scripts
  must be portable; the `rg` convention is for interactive dev search.

### Impact
- [x] CI/CD only (fixes the failing `test` job)


## [2026-07-04 11:00] - Revert hickory migration back to the nsupdate CLI

**Author:** Erick Bourgeois

### Changed
- `src/nsupdate.rs`, `src/nsupdate_test.rs`: restored the subprocess
  implementation (shells out to the `nsupdate` binary with a 0600 TSIG key file
  via `-k`, scrubbed child env, control-char injection guard) from before the
  hickory migration.
- `Cargo.toml` / `Cargo.lock`: removed `hickory-client`, `hickory-proto`, and
  `base64` (kept `sha2`, used by auth). Dependency count 342 → 326.
- `docker/Dockerfile.chef`, `docker/Dockerfile.local`: re-added `bind-tools`
  (provides `nsupdate`); kept the earlier `ENV DISABLE_AUTH` removal.
- `src/records.rs`, `docs/src/user-guide/managing-records.md`: reverted the
  hickory-era wording back to describing `nsupdate`.
- Removed `.cargo/audit.toml` (no longer needed — the RUSTSEC advisories came
  from `hickory-proto`).

### Why
`hickory-proto 0.25.2` carries RUSTSEC-2026-0118 and -0119, and `hickory-client`
0.26 (which pulls the fixed proto ≥0.26.1) is not yet a stable release — so the
`cargo audit` CI job failed with no clean upgrade path. Reverting to the CLI
drops the heavy DNS dependency and its advisories entirely, and `nsupdate` ships
with BIND9. `cargo audit` now passes.

### Impact
- [x] Removes a Rust dependency (hickory) and its RUSTSEC advisories
- [x] Record management again requires the `nsupdate` binary in the image
- [ ] Documentation only

## [2026-07-04 10:15] - Consolidate CI: single `build.yaml` (pr + main + release)

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/build.yaml`: new single "Build" workflow replacing `pr.yml`,
  `main.yaml`, and `release.yml` (deleted), modelled on the 5-spot pattern. One
  workflow triggered on `pull_request` + `push` (main) + `release` +
  `workflow_dispatch`, with jobs gated by `github.event_name`:
  - always: license-check, verify-commits, extract-version, build, test, security
  - pull_request only: format, clippy
  - non-release (PR + push): docker (build/push), kind-e2e, drone-integration,
    coverage
  - release only: docker-release (semver + Cosign), sign-artifacts, SLSA
    provenance, upload-release-assets, publish-crate
  Top-level `permissions: contents: read`; jobs escalate as needed. `verify-mode`
  and image tagging are selected per event. actionlint-clean (one benign SC2129
  style note — the standard `>> "$GITHUB_OUTPUT"` idiom).
- `README.md`, `docs/src/index.md`: replaced the three CI badges with one Build
  badge. `docs/src/developer-guide/testing.md`: point at `build.yaml`.
- `integration-test/kind-e2e.sh`: added SRV and CAA record add→dig→delete
  assertions (exercise the native master-file RData parser end-to-end).

### Impact
- [ ] Breaking change
- [x] CI/CD only (workflow consolidation)
- [ ] Documentation only

## [2026-07-04 09:20] - Complete the hickory migration: all record types native (SRV/CAA)

**Author:** Erick Bourgeois

### Changed
- `src/nsupdate.rs`: `build_rdata` now uses hickory's master-file record-data
  parser (`RData::try_from_str`) instead of a hand-rolled per-type match. This
  supports **every** record type hickory can parse — including the previously
  unsupported **SRV and CAA** — using the same textual format `nsupdate`
  accepted. Removed the per-type rdata imports/prototype limitation.
- `src/records.rs`: corrected the validation rationale comments — control-char
  rejection now protects the zone-file rendering path (C-2) and DNS-name
  validity, not the (now-removed) nsupdate command-script sink (B-2).
- `docs/src/user-guide/managing-records.md`: clarified that record updates are
  sent natively (in-process DNS client, TSIG-signed), not via the `nsupdate`
  binary — no `bind-tools` needed in the image.

### Notes
- The `NsupdateExecutor` type, `src/nsupdate.rs` module, and `NSUPDATE_*` env
  vars are retained as the public/deployment contract (bindy depends on them);
  only the implementation is native now. `NSUPDATE_TCP` is accepted but ignored
  (native updates always use TCP).

### Impact
- [x] Fixes the SRV/CAA breaking limitation from the prototype (all types work)
- [x] Removes the nsupdate binary dependency from all images (complete)
- [ ] Documentation only

## [2026-07-04 08:50] - kind e2e tears down the cluster on success

**Author:** Erick Bourgeois

### Changed
- `integration-test/kind-e2e.sh`: on a successful run the kind cluster is now
  deleted regardless of whether it was created or reused (previously a *reused*
  cluster survived because teardown was gated on `CREATED_CLUSTER`). Failure
  still leaves the cluster up for investigation; `KEEP_CLUSTER=true` still keeps
  it. Removed the now-dead `CREATED_CLUSTER` variable.

### Impact
- [ ] Breaking change
- [x] CI/CD only (e2e cleanup)
- [ ] Documentation only

## [2026-07-04 08:45] - kind e2e: validate native updater; switch to ISC bind9:9.18

**Author:** Erick Bourgeois

### Changed
- `integration-test/kind-e2e.sh`: switched the DNS server image from
  `ubuntu/bind9:latest` to the ISC official `internetsystemsconsortium/bind9:9.18`
  (canonical, version-pinned). ISC's ENTRYPOINT is `named -u bind` with no
  foreground flag, so the pod args now pass `-g` (the ubuntu image added it
  itself). Also: recreate the pod on a reused cluster (delete before apply) so it
  picks up a freshly-loaded image and regenerated secrets; create `bindy-system`
  before the server-side manifest dry-run and make that step a real gate;
  `imagePullPolicy: IfNotPresent` for bind9; removed backticks from a heredoc
  comment that the shell was command-substituting.

### Verified
Ran the full kind e2e end-to-end (native RFC 2136 path, no nsupdate binary):
zone create → SOA present → **record add (HTTP 201) → dig confirms 1.2.3.4** →
record delete → dig absent → zone delete → absent. The native hickory-client
TSIG-signed UPDATE is accepted by BIND9. Path B works.

### Impact
- [ ] Breaking change
- [x] CI/CD only (e2e harness)
- [ ] Documentation only

## [2026-07-03 08:10] - Prototype: native RFC 2136 record updates (retire the nsupdate subprocess)

**Author:** Erick Bourgeois

### Changed
- `src/nsupdate.rs`: reimplemented `NsupdateExecutor` to perform DNS UPDATE
  (RFC 2136) natively via `hickory-client` with TSIG signing, instead of
  shelling out to the external `nsupdate` binary. Public API unchanged
  (`new`/`add_record`/`remove_record`/`update_record`), so `src/records.rs` and
  `src/main.rs` are untouched. Retired all the subprocess machinery
  (`create_tsig_key_file`, `build_nsupdate_args`, `minimal_child_env`,
  `reject_injection_chars`) — the B-2/B-7/A-5 hardening is moot with no child
  process.
- `Cargo.toml`: added `hickory-client` + `hickory-proto` (feature `dnssec-ring`
  for TSIG HMAC) and `base64` (decode the TSIG secret).
- `src/nsupdate_test.rs`: replaced the subprocess tests with native unit tests
  (TSIG algorithm mapping, RData construction, executor/TSIG validation).
- `docker/Dockerfile.chef`, `docker/Dockerfile.local`: removed `bind-tools` — no
  external `nsupdate` binary is needed anymore. The published **chainguard +
  distroless** images now support record management with no changes at all.
- `Makefile`: `manifest-dry-run` now only runs when a cluster is reachable
  (modern kubectl needs API discovery even for client dry-run) — this also fixes
  the CI Test job (no cluster) which `make regression` would otherwise fail.

### Why
Answers "why is nsupdate required at all": it shouldn't be. Records now use a
native client like zones use native RNDC — removing the per-image binary
dependency, the subprocess, and its injection surface.

### Known limitation (prototype)
- SRV and CAA record types are not yet built natively (`build_rdata` returns an
  error); A/AAAA/CNAME/NS/PTR/TXT/MX are supported. TSIG limited to
  hmac-sha256/384/512 (hickory-supported; matches the RNDC policy).
- The live DNS-UPDATE round-trip (TSIG-on-the-wire against BIND) is not covered
  by unit tests — verify via the kind e2e.

### Impact
- [x] Breaking change (SRV/CAA record types temporarily unsupported)
- [ ] Requires cluster rollout
- [x] Removes a runtime dependency (nsupdate binary) from all images
- [ ] Documentation only

## [2026-07-03 07:35] - Bundle nsupdate in chef image (record management runtime dep)

**Author:** Erick Bourgeois

### Changed
- `docker/Dockerfile.chef`: add `bind-tools` (provides `nsupdate`) to the runtime
  stage. bindcar shells out to `nsupdate` for dynamic record add/remove/update
  (`src/nsupdate.rs:168`); without it those endpoints 500 with "Failed to spawn
  nsupdate process". Found by running the kind e2e to the record step.

### Open finding (needs decision)
The **published** images — `docker/Dockerfile.chainguard` and `docker/Dockerfile`
(distroless) — also do NOT include `nsupdate`, so record management is broken in
those deployments too. Distroless has no package manager, so this needs an
explicit approach (COPY the `nsupdate` binary + libs from a builder, or use a
base that bundles bind-tools). Not changed here pending a decision.

### Impact
- [ ] Breaking change
- [x] CI/CD only (chef image build; e2e)
- [ ] Documentation only

## [2026-07-03 07:20] - Fix kind e2e root cause: build a Linux image (not host Mach-O)

**Author:** Erick Bourgeois

### Changed
- `integration-test/kind-e2e.sh`: build the local e2e image via
  `docker/Dockerfile.chef` (compiles a statically-linked musl **Linux** binary
  inside the builder) instead of `docker/Dockerfile.local`, which COPYs the
  host-built binary — on macOS that is a Darwin Mach-O binary, so the container
  crash-looped with `exec /usr/local/bin/bindcar: exec format error` on the
  aarch64 Linux kind node. Also removed backticks from a comment inside the
  unquoted `<<YAML` pod heredoc that the shell was evaluating (`rndc: command not
  found`).

### Why
Ran the kind e2e end-to-end (with permission to `kind load`). bind9 came up
cleanly; bindcar crash-looped purely due to the wrong-architecture binary baked
by Dockerfile.local on a macOS host. CI is unaffected — it uses the real
multi-arch Chainguard image.

### Impact
- [ ] Breaking change
- [x] CI/CD only (local kind e2e image build)
- [ ] Documentation only

## [2026-07-02 11:45] - Fix kind e2e run-only failures + BuildKit lint

**Author:** Erick Bourgeois

### Changed
- `integration-test/kind-e2e.sh`: deploy the pod under an explicit,
  synchronously-created `e2e-runner` ServiceAccount (`automountServiceAccountToken:
  false`) instead of the namespace `default` SA — that SA is provisioned by a
  controller that is slow/starved on a loaded machine, so the pod was rejected
  with "serviceaccount default not found" even after a 76s wait; bump
  `kind create --wait` to 300s and add an explicit
  `kubectl wait --for=condition=Ready nodes` (control-plane Ready timed out on a
  slow machine); drop the extra `-g` from the bind9 args to match the proven
  drone-test invocation (the ubuntu/bind9 entrypoint already runs foreground).
- `docker/Dockerfile.local`, `docker/Dockerfile`, `docker/Dockerfile.chainguard`:
  removed the redundant `ENV DISABLE_AUTH=false` (the binary already defaults it
  to false) which tripped BuildKit's `SecretsUsedInArgOrEnv` lint.

### Why
First real `make regression-full` run surfaced a namespace/ServiceAccount race
and a node-readiness timeout in the kind harness, plus a Docker build warning.

### Impact
- [ ] Breaking change
- [x] CI/CD only (kind e2e harness + image build hygiene)
- [ ] Documentation only

## [2026-07-02 11:15] - Wire kind e2e into CI reusing the pushed image

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/pr.yml`: new `kind-e2e` job that `needs: [docker,
  extract-version]` — it runs AFTER the image is built+pushed and consumes that
  exact artifact (no rebuild). Logs into ghcr, installs kind, and runs
  `make kind-e2e BINDCAR_IMAGE=ghcr.io/<repo>:<tag> SKIP_IMAGE_BUILD=true` using
  the `image-repository-chainguard` / `image-tag-chainguard` outputs.
- `integration-test/kind-e2e.sh`: when `SKIP_IMAGE_BUILD=true`, pulls
  `BINDCAR_IMAGE` if not already local, then `kind load`s it — so the same
  script serves local (build Dockerfile.local) and CI (reuse pushed image).
- `Makefile`: `kind-e2e` now accepts `BINDCAR_IMAGE` / `SKIP_IMAGE_BUILD` (and
  `KIND_CLUSTER`) as overridable vars and forwards them to the script; added
  `?=` defaults (`bindcar:e2e`, `false`). Fixed the `help` target regex to
  include digits so `kind-e2e` (and any numeric target) is listed.

### Why
The kind e2e must exercise the real published image, not a throwaway rebuild —
so it depends on the docker build stage and receives the image name as a make
var, reusing the existing pipeline (binaries → images → e2e) end to end.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] CI/CD only (new kind-e2e PR job consuming the pushed image)
- [ ] Documentation only

## [2026-07-02 10:30] - Restructure test targets: `unit-tests`, `manifest-dry-run`, kind e2e

**Author:** Erick Bourgeois

### Changed
- `Makefile`: renamed `test-all` → `unit-tests` (kept `test-all` as an alias) —
  unit + doctests for both feature sets, **no cluster**. Added `manifest-dry-run`
  (client-side `kubectl apply --dry-run=client -f deploy/`, skipped if kubectl
  absent). `regression` is now the **no-cluster** gate (fmt-check, clippy-all,
  unit-tests, deploy-validate, manifest-dry-run). Added `kind-e2e`;
  `regression-full` = `regression` + `kind-e2e` (was regression + the Docker
  drone test).
- `integration-test/kind-e2e.sh`: new end-to-end suite that runs ON a kind
  cluster — deploys a Pod with BIND9 (unprivileged :5353) + the bindcar sidecar
  (`0.0.0.0:8080` with `BIND_API_TOKEN`, exercising the non-loopback auth
  startup guard), then port-forwards and drives the full zone/record lifecycle
  (create zone → dig SOA → add A → dig → delete → dig absent) plus an
  unauthenticated-request-rejected (401) check, and server-side-validates
  `deploy/rbac.yaml` + `deploy/networkpolicy.yaml`.

### Why
Make the test taxonomy explicit: `unit-tests` (no cluster), `regression` (no
cluster, CI gate), `regression-full` (adds kind e2e). `make test` alone only
ran default features and no cluster-level validation.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] CI/CD only (new/renamed make targets; kind e2e requires docker+kind+kubectl)
- [ ] Documentation only

## [2026-07-02 09:00] - Full regression suite: `make regression`

**Author:** Erick Bourgeois

### Changed
- `Makefile`: added `regression` (and `regression-full`) plus building blocks
  `fmt-check`, `clippy-all`, `test-all`, `deploy-validate`. `make regression`
  runs the entire static+unit suite for **both** feature sets: `cargo fmt
  --check`, clippy (`-D warnings`) for default AND `k8s-token-review`, all
  tests+doctests for default AND `k8s-token-review`, and the deploy-invariant
  checks. `regression-full` additionally runs the drone integration test.
- `scripts/validate-deploy.sh`: new static validator asserting the RED-team
  hardening cannot silently regress — YAML validity, PSA `restricted` (A5),
  scoped NetworkPolicy egress / no implicit `0.0.0.0/0` (A6), no
  `system:auth-delegator` roleRef + minimal `bindcar-tokenreview` role (A10),
  digest-pinned production Dockerfiles (A11), SHA-2-only RNDC HMAC (A12). Self-
  installs PyYAML if absent so CI stays a clean `make` call.
- `.github/workflows/pr.yml`: the **Test** job now runs `make regression`
  (was `make test`), so every PR is checked against both feature sets +
  doctests + deploy invariants. This also enforces `cargo fmt --check` in CI
  (the standalone `format` job runs mutating `make fmt`, which never failed on
  unformatted code).

### Why
`make test` / CI ran only the default feature set and never validated the
deploy manifests. `make regression` is the single command that exercises the
full matrix and locks in the security invariants.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] CI/CD only (new `make regression` target; suggest CI call it)
- [ ] Documentation only

## [2026-07-01 16:20] - Bump firestoned/github-actions v1.3.6 → v1.3.7 (cargo login --stdin fix)

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/{main.yaml,release.yml,pr.yml,docs.yaml}`: bumped all 33
  `firestoned/github-actions/*` composite-action refs from
  `53b48325… # v1.3.6` to `d0d51c63… # v1.3.7` (SHA-pinned).

### Why
`cargo login` no longer accepts the `--stdin` flag; the `rust/publish-crate`
action in v1.3.6 ran `cargo login --stdin`, which fails on current toolchains.
v1.3.7 (firestoned/github-actions #21) pipes the token into `cargo login`
without the removed flag. Per repo CI standards, the fix lives in the
`firestoned/github-actions` repo and is consumed here by version bump — the
composite actions are NOT inlined/replaced.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] CI/CD only (unblocks `cargo publish` in the release workflow)
- [ ] Documentation only

## [2026-07-01 15:45] - RED-team sweep remediation (batch 2): MEDIUM + LOW findings A7–A19

**Author:** Erick Bourgeois

### Changed
- `src/auth.rs`: **(A7)** auth failures now return a generic `"Unauthorized"` to the
  client (detail logged server-side only), removing the identity/namespace
  enumeration oracle. **(A8)** the `kube::Client` is built once and cached in a
  `OnceCell` (`cached_kube_client`) instead of rebuilt per request. **(A15)**
  `compare_shared_secret` compares fixed-size SHA-256 digests so timing no longer
  leaks the secret's length.
- `src/rndc.rs`: **(A9)** every `RndcExecutor` zone method re-validates the zone
  name at the sink (`validate_rndc_zone_name`) — defense-in-depth if a caller
  guard regresses. **(A12)** deprecated `hmac-md5`/`hmac-sha1` rejected;
  SHA-2 only (`ACCEPTED_RNDC_ALGORITHMS`). **(A18)** deterministic key selection —
  errors when multiple keys exist with no `default-key` instead of picking an
  arbitrary HashMap entry. **(A19)** rejects an empty TSIG secret. Named the
  `DEFAULT_RNDC_PORT` constant.
- `src/rndc_conf_parser.rs`: **(A16)** `port_number` errors on `u16` overflow
  instead of silently masking to the default. **(A17)** `MAX_INCLUDE_DEPTH` caps
  nested `include` recursion (stack-overflow DoS).
- `src/main.rs`: **(A13)** Swagger UI / OpenAPI spec are now off by default and
  only served when `BIND_ENABLE_DOCS=true` (they are unauthenticated).
- `deploy/rbac.yaml`: **(A10)** replaced the `system:auth-delegator` binding with a
  purpose-built ClusterRole granting only `create tokenreviews` (drops the unused
  `subjectaccessreviews` recon primitive).
- `deploy/networkpolicy.yaml`: **(A14)** documented that `/metrics` shares port
  8080 (already operator-restricted) and how to scope Prometheus scraping.
- `docker/Dockerfile.chainguard`: **(A11)** pinned the base image to its multi-arch
  manifest-list digest
  `@sha256:ea9eab0adc5716fb9937ab60155a31bce9cbc8b56e6f2e21fb9af9218be195b7`
  (OCI image index, amd64+arm64) and updated the `base.name` label to match.
- `Cargo.toml`: added `sha2 = "0.10"` (already in the lock graph transitively) for
  the length-independent shared-secret comparison (A15).
- Tests: added regressions for A9 (`validate_rndc_zone_name`), A12 (weak-HMAC
  reject / SHA-2 accept), A15 (length-independent compare), A16 (port overflow),
  and updated the two existing algorithm tests to the SHA-2-only policy.

### Why
Close the remaining RED-team findings: auth-path DoS/oracle (A7/A8), TSIG/secret
and control-channel hardening (A9/A12/A18/A19), parser robustness (A16/A17),
unauthenticated recon surface (A13), and cluster-privilege minimization (A10).
A20 (`DISABLE_AUTH=true` gate) is already enforced by the existing
`check_startup_auth_posture` startup guard on non-loopback binds.

### Impact
- [x] Breaking change (RNDC keys using `hmac-md5`/`hmac-sha1` now rejected —
      re-key with SHA-2; multi-key `rndc.conf` without `default-key` now errors;
      Swagger UI off unless `BIND_ENABLE_DOCS=true`)
- [ ] Requires cluster rollout
- [x] Config change (RBAC ClusterRole change; new `BIND_ENABLE_DOCS`)
- [ ] Documentation only

## [2026-07-01 15:10] - RED-team sweep remediation: auth confused-deputy chain, TSIG secret disclosure, deploy hardening

**Author:** Erick Bourgeois

### Changed
- `src/auth.rs`: **(A1)** `validate_token_with_k8s` now enforces audience binding —
  after `status.authenticated == true` it requires a non-empty intersection
  between the requested `spec.audiences` and the returned `status.audiences`
  (new `audiences_compatible` helper). A valid token minted for a different
  audience (e.g. any pod's default SA token) is now rejected instead of accepted.
- `src/auth.rs`: **(A2)** added `TokenReviewConfig::is_authorization_restricted`,
  `check_authorization_posture`, and the `BIND_ALLOW_ANY_SERVICEACCOUNT` env
  (`ALLOW_ANY_SERVICE_ACCOUNT_ENV`). Empty namespace/SA allowlists = allow-all.
- `src/main.rs`: **(A2)** startup now fails closed — with `k8s-token-review`
  enabled and no allowlist, bindcar refuses to start unless
  `BIND_ALLOW_ANY_SERVICEACCOUNT=true` is set (loud warning if so).
- `src/rndc_conf_parser.rs`: **(A3)** `parse_rndc_conf_str` no longer echoes the
  unparsed remainder (which can contain the TSIG `secret "..."`) into errors, and
  now rejects trailing unparsed input with a position-only message instead of
  silently dropping the malformed key (which yielded an empty-secret client).
  `KeyField` gets a redacting `Debug`.
- `src/rndc.rs`, `src/rndc_conf_types.rs`: **(A4)** `RndcConfig` and `KeyBlock` use
  a manual `Debug` that prints `secret: "[REDACTED]"` so the TSIG key cannot leak
  via `{:?}` / panic / `.context()`.
- `src/auth_test.rs`, `src/rndc_conf_parser_tests.rs`, `src/rndc_conf_types_tests.rs`,
  `src/rndc_test.rs`: added regression tests for each (audience-bypass cases,
  fail-closed posture, secret-not-in-error, secret-not-in-Debug).
- `deploy/pod-hardening.yaml`: **(A5)** added an enforced Pod Security Admission
  `restricted` label set on the `bindy-system` Namespace (real, applyable
  backstop vs. the commented securityContext reference). **(A6)** scoped egress so
  no rule is `0.0.0.0/0`: DNS to kube-system, API-server 443/6443 to a
  fail-closed ipBlock placeholder that must be set to the real endpoint.
- `docs/src/operations/env-vars.md`: documented audience enforcement, the
  fail-closed allowlist behavior, and `BIND_ALLOW_ANY_SERVICEACCOUNT`.

### Why
RED-team sweep found a chainable confused-deputy: TokenReview trusted
`authenticated:true` without checking `status.audiences` (A1) and the allowlists
defaulted to allow-all (A2), so any valid cluster SA token granted full DNS
create/delete/modify — DNS hijack / MITM potential in a regulated environment.
A3/A4 close TSIG credential-disclosure paths. A5/A6 turn deploy hardening from
advisory comments into enforced controls.

### Impact
- [x] Breaking change (TokenReview deployments with empty allowlists must set an
      allowlist or `BIND_ALLOW_ANY_SERVICEACCOUNT=true`; tokens must carry the
      configured audience)
- [ ] Requires cluster rollout
- [x] Config change (new env var; deploy manifest egress must set the API-server CIDR)
- [ ] Documentation only

## [2026-07-01 17:30] - Validate zone name on all remaining {name} handlers (CodeQL #2 + sweep completion)

**Author:** Erick Bourgeois

### Changed
- `src/zones.rs`: `reload_zone`, `zone_status`, `freeze_zone`, `thaw_zone`,
  `notify_zone`, `retransfer_zone`, `get_zone`, and `modify_zone` now call
  `validate_zone_name(&zone_name)` before the caller-supplied `{name}` path
  parameter reaches the RNDC executor or is joined into a filesystem path —
  matching the existing guard in `create_zone`/`delete_zone`. Rejected names
  return HTTP 400 (`ApiError::InvalidRequest`); handlers that emit an operation
  metric also record a failed op (`zone_status`/`get_zone` record none).
- `src/zones_test.rs`: added an offline `AppState` builder and eight async tests
  asserting each handler rejects a path-traversal zone name before any sink.

### Why
Every handler taking a `{name}` path parameter now validates it consistently.
CodeQL flagged the freeze/thaw/notify/reload/status handlers
(`rust/path-injection` #2) which forwarded the raw name to an RNDC control
command. A follow-up branch security review found the same gap in
`retransfer_zone` and — more importantly — in `get_zone` and `modify_zone`,
which join the name into a filesystem path (`zone_dir/{name}.zone`) and call
`.exists()`: an unvalidated `../../..` name there was a genuine arbitrary-file
existence oracle (and `get_zone` echoed the resolved path back). The records
handlers (`add`/`remove`/`update_record`) were already covered via
`validate_zone_for_updates` → `validate_zone_name`.

### Impact
- [ ] Breaking change
- [x] API change (malformed zone names now return 400 instead of a 500 from rndc
  or a filesystem probe)
- [ ] Config change only
- [x] Security hardening (closes a path-traversal existence oracle in
  `get_zone`/`modify_zone`)

## [2026-07-01 00:00] - CodeQL rust/path-injection (#1, #3): defense-in-depth barrier on readiness zone-dir probe

**Author:** Erick Bourgeois

### Changed
- `src/zones.rs`: added `is_normalized_zone_dir(path)` — returns `true` only for
  an absolute path with no `..`/`.` traversal components (the invariant
  `resolve_zone_dir` establishes at startup).
- `src/main.rs`: `ready_check` now calls `is_normalized_zone_dir` as a guard
  immediately before `tokio::fs::metadata(&state.zone_dir)`. The metadata sink is
  only reachable after the barrier; an unexpectedly relative/traversal path is
  logged and reported as not-ready instead of being probed.
- `src/zones_test.rs`: added unit tests for the barrier (absolute/relative,
  `..` rejection, embedded `.` acceptance) and a coupling test asserting
  `resolve_zone_dir` output always satisfies `is_normalized_zone_dir`.

### Why
CodeQL `rust/path-injection` alerts #1 (main, `f0c43b8`) and #3
(security-sweep, `2ac1a19`) flag the same code: `state.zone_dir` reaches the
`/api/v1/ready` handler through the axum `State` extractor, which the analyzer
models as untrusted, and feeds `tokio::fs::metadata`. The value is actually
server-configured (`BIND_ZONE_DIR` env var, canonicalized once at startup), so
this is not a real user-controlled path. Rather than dismiss, we add a genuine
defense-in-depth barrier that re-asserts the startup invariant at the point of
use and breaks the tainted dataflow.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [x] Security hardening (no behavior change for a correctly-configured server)

## [2026-06-30 14:00] - RED team remediation: critical + high findings (B-8 zone/rndc injection, rate-limit keying, error/metric disclosure, child env, deploy hardening)

**Author:** Erick Bourgeois

### Changed
- `src/zones.rs`: added `validate_ip_list` (C-1) — `primaries`/`also-notify`/
  `allow-transfer` entries must parse as `IpAddr` before being interpolated into
  the `rndc addzone` config literal, blocking brace-breakout BIND config
  injection. Added `validate_zone_config_content` + `reject_zone_file_control_chars`
  (C-2) — SOA/name-server/glue/record fields embedded in a `create_zone` request
  are now validated (control-char reject + IP parse + the same record checks as
  the add-record endpoint) before `to_zone_file`, blocking `$INCLUDE`/`$GENERATE`
  zone-file directive injection. Both wired into `create_zone`.
- `src/records.rs`: `validate_record_type` made `pub(crate)` for reuse by zones.
- `src/main.rs`, `src/rate_limit.rs`: rate limiter now keys on the real TCP peer
  (`PeerIpKeyExtractor`) instead of the spoofable `SmartIpKeyExtractor`
  (X-Forwarded-For), closing rate-limit evasion and victim-bucket exhaustion (A-1).
- `src/types.rs`: `ApiError::into_response` returns a generic message for all 5xx
  variants (raw rndc/nsupdate stderr and internal paths are logged server-side
  only), closing an information-disclosure oracle (A-3). 4xx client-fault detail
  is unchanged.
- `src/middleware.rs`: `track_metrics` labels metrics with the matched route
  template (`MatchedPath`) instead of the raw request path — removes zone-name
  disclosure via `/metrics` and the unbounded-cardinality memory-exhaustion
  vector (A-4 / C-3).
- `src/main.rs`: the unauthenticated `/ready` and `/metrics` endpoints no longer
  leak internals (C-3). `/ready` returns only `zone_dir: ok|error` /
  `rndc: ok|error` (the path and backend error text are logged server-side via
  the new `ready_check_label` helper); the `/metrics` error path returns a
  generic message. These endpoints stay unauthenticated (kubelet probes /
  Prometheus scraping) but disclose nothing. Added `src/main_test.rs`.
- `src/nsupdate.rs`: the spawned `nsupdate` child env is scrubbed
  (`env_clear()` + `minimal_child_env()` allowlisting only `PATH`), so
  `NSUPDATE_SECRET`/`RNDC_SECRET` no longer leak via `/proc/<pid>/environ` (A-5).
- `docker/Dockerfile`: pinned the distroless runtime base to its multi-arch
  manifest-list digest (K-1) and added an explicit `USER 65532:65532`.
- `deploy/rbac.yaml` (new): least-privilege `system:auth-delegator` RBAC for
  TokenReview (K-2). `deploy/pod-hardening.yaml` (new): pod/container
  `securityContext` reference + egress NetworkPolicy (K-3 / N-1).
- Tests: `src/zones_test.rs` (+7), `src/types_test.rs` (+2), `src/nsupdate_test.rs`
  (+1) covering the new validators, error sanitization, and child-env allowlist.
- `README.md`: documented peer-IP rate-limit keying and the new deploy manifests.

### Why
Remediates the critical and high findings from the 2026-06-29/30 RED team sweep.
C-1/C-2 were the core of the unauthenticated DNS-takeover chain (config + zone
poisoning, `$INCLUDE` file-read oracle); A-1/A-3/A-4 collapse the rate-limit
bypass and the metrics/error information-disclosure surface; A-5 restores the
B-7 secret-confinement goal for the child process; K-1/K-2/K-3 give operators
digest-pinned bases and least-privilege/hardened deployment defaults.

### Impact
- [ ] Breaking change
- [x] API change (malformed embedded records/IP lists in `create_zone` now
  return HTTP 400; 5xx bodies no longer include internal detail)
- [ ] Config change only
- [ ] Documentation only

Verified: `cargo fmt`/`clippy --all-targets --all-features` clean; `cargo test`
286 (default) / 313 (`k8s-token-review`) passing.

## [2026-06-30 12:30] - Bump kube-rs 3.1.0 → 4.0.0

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`: `kube` dependency `"3.1"` → `"4.0"` (features unchanged:
  `client`, `rustls-tls`). `k8s-openapi` stays at `0.28` — kube 4.0 still targets
  it.
- `Cargo.lock`: `kube`/`kube-client`/`kube-core` `3.1.0` → `4.0.0`.
- `src/auth.rs`: added `..Default::default()` to the `NamedCluster`,
  `NamedAuthInfo`, and `NamedContext` initializers in `build_explicit_kube_client`.
  kube 4.0 added a flattened `other: BTreeMap<String, serde_json::Value>` field
  (unknown-kubeconfig-field round-tripping) to these wrappers, making the prior
  exhaustive initializers fail to compile.

### Why
Stay current with kube-rs. kube 4.0.0 (2026-06-16) is a major release but its
only breaking change touching this codebase is the new `Named*` `other` field;
the watcher/timeout/opt-in-tracing changes in 4.0 do not affect us (we only use
`Client`, `Config::from_custom_kubeconfig`, `Api::all`, and `.create()` for the
TokenReview flow). No `k8s-openapi` bump required.

### Impact
- [ ] Breaking change
- [ ] API change
- [x] Dependency bump (only affects builds with the `k8s-token-review` feature)
- [ ] Documentation only

Verified: `cargo check`/`clippy`/`test` pass both with and without
`--features k8s-token-review` (303 tests with the feature; `K8S_OPENAPI_ENABLED_VERSION=1.32`);
single `kube v4.0.0` in the dependency tree.

## [2026-06-30 00:00] - Canonicalize zone directory at startup (CodeQL path-injection)

**Author:** Erick Bourgeois

### Changed
- `src/zones.rs`: added `resolve_zone_dir`, which canonicalizes the configured
  zone directory, rejects a missing or non-directory path, and returns the
  normalized absolute path.
- `src/main.rs`: replaced the inline zone-directory existence check in
  `start_server` with `zones::resolve_zone_dir`, so `AppState.zone_dir` holds the
  canonicalized path that the `list_zones`/`ready_check` handlers reuse.
- `src/zones_test.rs`: added four unit tests covering canonicalization, `..`
  normalization, missing-path rejection, and non-directory rejection.

### Why
Resolves the two open CodeQL `rust/path-injection` (high) alerts on the
firestoned/bindcar code-scanning dashboard (`src/main.rs:147`,
`src/zones.rs:967`). `BIND_ZONE_DIR` is operator-controlled config, but CodeQL
treats environment variables as untrusted, and the value flowed unmodified into
`tokio::fs::read_dir`/`metadata`. Canonicalizing once at startup is genuine
defense-in-depth (symlinks and `..` resolved against the real filesystem, fail
fast on a bad path) and breaks the env→filesystem taint flow before the value
reaches any sink — the configuration-time counterpart to the existing
`validate_zone_name` guard (B-1) on per-request zone names.

### Impact
- [ ] Breaking change
- [ ] API change
- [x] Config change only (zone directory is now canonicalized; a `BIND_ZONE_DIR`
  that does not exist or is not a directory now fails fast at startup)
- [ ] Documentation only

## [2026-06-29 23:00] - SHA-pin all GitHub Actions + Dependabot SHA updates

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/{docs.yaml,main.yaml,pr.yml,release.yml}`: pinned every
  external action `uses:` ref to a full commit SHA with a `# <tag>` comment
  (102 refs), including the first-party `firestoned/github-actions/*` composite
  actions. SHAs resolved from the live GitHub API.
- `.github/actions/prepare-docker-binaries/action.yaml`: pinned
  `actions/download-artifact@v4` to its commit SHA.
- `.github/dependabot.yml`: documented that the github-actions ecosystem now
  updates SHA pins (Dependabot bumps the SHA + version comment to the newest
  release) and covers the composite action directory.

### Why
Supply-chain hardening: a mutable tag (`@v4`, `@stable`) can be force-pushed to
point at malicious code, whereas a commit SHA is immutable. Pinning to SHA with
a `# vX` comment lets Dependabot keep them current by bumping the SHA itself.
Exceptions: the SLSA reusable workflow stays on a semver tag (required for
provenance verification), and the local `./.github/actions/...` action needs no
pin.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] CI/config change only
- [ ] Documentation only

## [2026-06-29 22:00] - Fix drone integration test for B-4 startup guard

**Author:** Erick Bourgeois

### Changed
- `integration-test/drone-external-bind9.sh`: added `BINDCAR_ALLOW_INSECURE_AUTH="true"`
  to the bindcar drone launch env block.

### Why
The B-4 startup guard refuses to start when bound to a non-loopback interface
(`0.0.0.0`, the default) without real authentication. The drone integration test
intentionally runs with `DISABLE_AUTH=true` in a trusted local environment, which
is exactly the case the explicit operator override exists for. Without the override
the guard exited before the API bound, so the test's "wait for API on 8080" timed
out. Verified locally: without the var bindcar refuses (logs "refusing to start");
with it the HTTP listener binds and `/api/v1/health` returns healthy.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] Test-only change

## [2026-06-29 21:00] - Bump anyhow to 1.0.103 (RUSTSEC-2026-0190)

**Author:** Erick Bourgeois

### Changed
- `Cargo.lock`: `anyhow` 1.0.102 → 1.0.103.

### Why
`cargo audit --deny warnings` failed in CI on RUSTSEC-2026-0190, an unsoundness
advisory in `anyhow::Error::downcast_mut()` (published 2026-06-25) affecting
1.0.102. 1.0.103 is the patched release. `cargo audit` now passes clean.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] Config change only (lockfile / dependency)
- [ ] Documentation only

## [2026-06-09 13:00] - TSIG key out of argv: nsupdate -k keyfile instead of -y (B-7)

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`: promoted `tempfile = "3"` from dev-dependency to runtime dependency
  (well-maintained, std-adjacent crate; creates 0600 temp files on Unix).
- `src/nsupdate.rs`: replaced `-y algorithm:keyname:secret` with `-k <keyfile>`.
  Added `create_tsig_key_file` (0600 `NamedTempFile`, removed immediately after
  nsupdate exits), `build_tsig_key_file_content` (renders the BIND key file with
  strict validation: key name allowlist, algorithm normalized + checked against
  the known HMAC list, secret restricted to base64 charset), and
  `build_nsupdate_args` (pure, testable argv builder).
- `src/nsupdate_test.rs`: `tsig_keyfile_tests` (8 tests) — argv never contains the
  secret, `-y` is gone, keyfile is 0600, content/normalization correct, file
  removed after use, malicious key-file fields rejected.

### Why
B-7 (2026-06-09 audit): the TSIG secret was passed on the nsupdate command line,
making it world-readable via `/proc/<pid>/cmdline` and process listings to any
process sharing the pod/host.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [ ] Documentation only

## [2026-06-09 12:00] - Real authentication by default: shared secret + startup guard + NetworkPolicy (B-4)

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`: added `subtle = "2.6"` (constant-time comparison).
- `src/auth.rs`: shared-secret auth layer (`BIND_API_TOKEN`) with constant-time
  `compare_shared_secret`/`validate_shared_secret`; added `is_loopback_host`,
  `has_real_auth`, and the pure `check_startup_auth_posture` guard decision. The
  `authenticate` middleware enforces the shared secret before optional TokenReview.
- `src/cli.rs`: added global `--i-know-this-is-insecure` flag.
- `src/main.rs`: startup guard refusing to run presence-only/disabled auth on a
  non-loopback bind unless overridden; configurable `BIND_API_ADDRESS`.
- `deploy/networkpolicy.yaml`: restrict the API (TCP 8080) to the bindy operator.
- `src/auth_test.rs`: `b4_auth_posture_tests` (loopback detection, constant-time
  match/reject, all guard branches).

### Why
B-4 (2026-06-09 audit): presence-only auth accepted any non-empty token and
`DISABLE_AUTH` only warned, silently exposing the privileged API to any in-cluster pod.

### Impact
- [x] Breaking change
- [ ] API change
- [ ] Config change only
- [ ] Documentation only

## [2026-06-09 11:00] - Input validation: path traversal + nsupdate/RNDC injection (B-1, B-2, B-3)

**Author:** Erick Bourgeois

### Changed
- `src/zones.rs`: `validate_zone_name` (strict DNS grammar — blocks path traversal,
  B-1) and `validate_rndc_identifier` (allowlist — blocks RNDC quote-breakout, B-3);
  wired into `create_zone`/`delete_zone`.
- `src/records.rs`: control-character rejection in `validate_record_value` (incl.
  TXT/CAA/SRV) + new `validate_record_name`; zone name validated in
  `validate_zone_for_updates`.
- `src/nsupdate.rs`: `reject_injection_chars` defense-in-depth at the nsupdate sink
  (zone/name/value) — blocks newline command injection (B-2).
- Tests in `src/zones_test.rs`, `src/records_test.rs`, `src/nsupdate_test.rs`.

### Why
B-1/B-2 (Criticals) + B-3 from the 2026-06-09 audit: unsanitized request fields
reached filesystem paths, the nsupdate command stream, and rndc config literals.

### Impact
- [x] Breaking change (malformed names/fields now rejected with HTTP 400)
- [ ] API change
- [ ] Config change only
- [ ] Documentation only

## [2026-03-29 21:00] - Move BYOB9 roadmap to forage project

**Author:** Erick Bourgeois

### Changed
- Moved `docs/roadmaps/byob9-bring-your-own-bind9.md` → `~/dev/forage/docs/roadmaps/byob9-bring-your-own-bind9.md`

### Why
The roadmap describes the forage binary, not bindcar. It belongs in the forage repository.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [x] Documentation only

## [2026-03-29 20:00] - Fix zone directory permissions for BIND9 container

**Author:** Erick Bourgeois

### Changed
- `integration-test/drone-external-bind9.sh`: Added `chmod 777 "$ZONE_DIR"` after `mkdir -p` so the `bind` user inside the container can write to the zone directory

### Why
On the CI runner the zone directory is created by the `runner` user. The BIND9 container runs `named` as user `bind` (uid 101), which has no write access to the host-owned directory. named aborts with `permission denied` when it can't write to its configured `directory`.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [x] CI/CD only

## [2026-03-29 19:00] - Fix drone integration test binary path

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/pr.yml`: Fixed `chmod` and `BINDCAR_BIN` paths in drone integration test — artifact upload preserves the full relative path `target/x86_64-unknown-linux-gnu/release/bindcar`, so after downloading to `/tmp/bindcar-bin` the binary is at `/tmp/bindcar-bin/target/x86_64-unknown-linux-gnu/release/bindcar`, not `/tmp/bindcar-bin/bindcar`

### Why
`chmod: cannot access '/tmp/bindcar-bin/bindcar': No such file or directory` — `upload-artifact` preserves the workspace-relative path structure inside the artifact zip, so `download-artifact` mirrors that structure under the destination directory.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [x] CI/CD only

## [2026-03-29 18:00] - Fix CI test and drone integration test failures

**Author:** Erick Bourgeois

### Changed
- `.github/workflows/pr.yml`: Updated `K8S_OPENAPI_ENABLED_VERSION` from `"1.31"` to `"1.32"` to match the merged `k8s-openapi = "0.27"` Cargo.toml dependency that enables `v1_32` feature
- `.github/workflows/pr.yml`: Added `apt-get update` before `apt-get install` in drone integration test job to prevent 404 mirror failures
- `.github/workflows/release.yml`: Updated `K8S_OPENAPI_ENABLED_VERSION` from `"1.31"` to `"1.32"` to match

### Why
Merging `main` into `out-of-cluster` brought in `kube 3.0` and `k8s-openapi 0.27` with `v1_32` feature. The CI env var `K8S_OPENAPI_ENABLED_VERSION: "1.31"` enabled `v1_31` while Cargo.toml enabled `v1_32` — k8s-openapi panics when both are active. The drone test apt install failed because the runner's package mirror had a stale/missing entry for `bind9-utils`.

### Impact
- [ ] Breaking change
- [ ] API change
- [ ] Config change only
- [x] CI/CD only

## [2026-03-26 00:02] - Drone integration test in PR CI

**Author:** Erick Bourgeois

### Changed
- `integration-test/drone-external-bind9.sh`: `BINDCAR_BIN` is now overridable via env var (`${BINDCAR_BIN:-${REPO_ROOT}/target/debug/bindcar}`) so CI can point to a pre-built artifact
- `Makefile`: Added `drone-integration-test-ci` target — runs the integration test script directly without `cargo build` (binary supplied via `BINDCAR_BIN`)
- `.github/workflows/pr.yml`: Added `drone-integration-test` job — runs after `build`, downloads `bindcar-linux-amd64` artifact, installs `dnsutils` for `dig`, then calls `make drone-integration-test-ci`

### Why
Wire the drone integration test into the PR gate so every PR is automatically validated end-to-end: BIND9 starts in Docker, bindcar drone manages it, zone and A record are created, and DNS resolution is confirmed with dig.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] New CI gate only

## [2026-03-27 00:00] - External BIND9 example config and drone integration test

**Author:** Erick Bourgeois

### Added
- `examples/external-bind9/setup.sh`: Bare-metal/VM setup script — generates TSIG key, copies config files to `/etc/bind/`, sets permissions, validates with `named-checkconf`
- `examples/external-bind9/integration-test.sh`: End-to-end integration test — starts BIND9 in Docker, starts `bindcar drone`, creates zone `foo.bar`, adds A record `test.foo.bar → 1.2.3.4`, verifies resolution with `dig`
- `Makefile`: Added `drone-integration-test` target

### Why
The `examples/external-bind9/` config files needed both a production setup path (setup.sh)
and an automated test that proves the full drone-mode flow works: BIND9 accepting rndc
addzone, nsupdate for record creation, and actual DNS resolution. This is the key integration
test for Phase 1 of the standalone out-of-cluster roadmap.

### Design notes
- Zone dir is mounted at the **same absolute path** (`/tmp/bindcar-drone-test/zones`) in
  both host and Docker container so `rndc addzone file <path>` resolves correctly from named's
  perspective without Phase 2's `BIND_ZONE_DIR_REMOTE`.
- BIND9 controls and `allow-update` are opened to `any` in the test config because Docker NAT
  changes the source IP from named's perspective (not 127.0.0.1).
- `openssl rand -base64 32` generates the TSIG key — no dependency on BIND9 tools.
- `DISABLE_AUTH=true` — this test validates zone/record management, not Kubernetes auth.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] New test infrastructure only

## [2026-03-26 00:01] - CLI subcommands: `run` (sidecar) and `drone` (standalone)

**Author:** Erick Bourgeois

### Changed
- `Cargo.toml`: Added `clap = { version = "4", features = ["derive"] }` dependency
- `src/cli.rs`: NEW — `Cli` struct and `Commands` enum (`Run`, `Drone`) with `resolved_command()` defaulting to `Run`
- `src/cli_test.rs`: NEW — 8 TDD tests for CLI parsing (subcommand parsing, default resolution, unknown subcommand error, help text)
- `src/lib.rs`: Added `pub mod cli` and `#[cfg(test)] mod cli_test`
- `src/main.rs`: Extracted `init_tracing()` and `start_server(&Commands)` from monolithic `main()`. `main()` now parses CLI and dispatches. `start_server` logs the mode in the startup banner ("sidecar mode" or "drone mode - standalone")

### Why
Users need a clear CLI contract for the two operating modes (sidecar vs standalone drone).
`bindcar` with no args continues to behave identically to `bindcar run` for backwards
compatibility with existing process supervisors and Kubernetes entrypoints. The `drone`
subcommand establishes the entry point for all future Phase 2–4 standalone features
(SSH zone transport, multi-instance config, systemd packaging).

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [x] Default behavior unchanged (`bindcar` still starts the sidecar server)
- [ ] Documentation only

## [2026-03-26 00:00] - Phase 1: Out-of-Cluster Kubernetes Authentication (TDD)

**Author:** Erick Bourgeois

### Changed
- `src/auth.rs`: Added `KubeAuthMode` enum, `detect_kube_auth_mode()`, `build_explicit_kube_client()`, and `build_kube_client()` under `#[cfg(feature = "k8s-token-review")]`
- `src/auth.rs`: `validate_token_with_k8s()` now calls `build_kube_client()` instead of `Client::try_default()` directly
- `src/auth_test.rs`: Added 11 new TDD tests covering `KubeAuthMode` detection (7 tests) and `build_explicit_kube_client` file error handling (3 tests), all written RED-first
- `src/main.rs`: Startup log now shows the resolved Kubernetes auth mode when `k8s-token-review` feature is compiled in

### Why
Phase 1 of the standalone out-of-cluster roadmap (`docs/roadmaps/standalone-out-of-cluster.md`). Enables bindcar to run on bare-metal/VM hosts that have no kubeconfig file but do have a token file and CA cert (e.g., obtained via projected volumes or secrets copied to the host). The explicit env-var path (`KUBE_API_SERVER` + `KUBE_TOKEN_PATH` + `KUBE_CA_CERT_PATH`) mirrors the HashiCorp Vault Kubernetes auth pattern.

### New Environment Variables (under `k8s-token-review` feature)
| Variable | Description |
|----------|-------------|
| `KUBE_API_SERVER` | Kubernetes API server URL (e.g., `https://api.prod.example.com:6443`) |
| `KUBE_TOKEN_PATH` | Path to a ServiceAccount token file |
| `KUBE_CA_CERT_PATH` | Path to the cluster CA certificate (PEM) |

All three must be set together. Partial configuration logs a warning and falls back to `try_default()`.

### Impact
- [ ] Breaking change
- [ ] Requires cluster rollout
- [ ] Config change only
- [x] New optional feature — zero impact on existing deployments; `KUBE_*` vars are not set in existing environments so `try_default()` path is unchanged
