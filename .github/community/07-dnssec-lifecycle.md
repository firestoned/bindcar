# DNSSEC lifecycle: enable, observe and delegate on a live zone

> **Goal.** Turn DNSSEC on or off for an existing zone, see its signing state,
> and retrieve the DS record needed at the parent — all without destroying and
> recreating the zone.
>
> **Stop condition.** An operator can take a running unsigned zone to fully
> signed and delegated using only the API, and can tell from the API whether
> signing has actually completed.

> **Status:** ✅ Shipped 2026-09-27, pending merge.
> [ADR-0001](../../docs/adr/0001-dnssec-lifecycle-transitions.md) (Accepted)
> settled the design against the official BIND 9.18 documentation **and** a
> live BIND 9.18.50 instance; the implementation landed the same day and the
> full lifecycle was validated end-to-end against a real BIND 9.18.50
> (enable via PATCH → signed; `GET /ds` digest byte-identical to
> `dnssec-dsfromkey -2`; `dnssecPolicy: "none"` refused with 409 while
> signed; `insecure` + checkds → unsigned; removal then accepted — zone
> answering queries throughout).
>
> Surface: `dnssecPolicy`/`inlineSigning` on PATCH (merge semantics,
> `modzone` + `reconfig`), `GET /api/v1/zones/{name}/ds`,
> `POST /api/v1/zones/{name}/dnssec/checkds`, and a typed `dnssec` block
> (per-key states, since-timestamps, next rollover — parsed from
> `rndc dnssec -status`) on the zone-status response, which unblocks bindy
> ADR-0006's `nextKeyRollover`/`lastKeyRollover`.

---

**Created:** 2026-09-18
**Author:** Erick Bourgeois
**Follows:** [`01-dnssec-feature-summary.md`](01-dnssec-feature-summary.md)

## Summary

Roadmap 01 shipped DNSSEC *provisioning*: `dnssecPolicy` and `inlineSigning` can
be set when a zone is **created**, and bindcar emits the matching BIND9
directives. What it did not ship is the lifecycle around that — and roadmap 01
is a 📄 reference document, so the gaps have sat in a "Future Work" list that
nothing tracks.

This roadmap promotes the three that have operational consequences.

## The problem, concretely

Roadmap 01 documents the current procedure for enabling DNSSEC on an existing
zone:

> 1. Delete existing zone
> 2. Recreate with DNSSEC fields
> 3. Publish DS records at parent

That is still accurate. For a zone that is serving traffic, it means deleting
the authoritative data, recreating it, and hoping nothing resolves against the
gap. For a platform whose entire premise is declarative, safe DNS management,
"delete it and make a new one" is the wrong answer to "please sign this zone".

## Three gaps

### 1. `ModifyZoneRequest` cannot express DNSSEC

Verified — the struct carries exactly three fields, none of them DNSSEC:

```rust
pub struct ModifyZoneRequest {
    pub also_notify: Option<Vec<String>>,
    pub allow_transfer: Option<Vec<String>>,
    pub allow_update: Option<Vec<String>>,
}
```

So `PATCH`/`PUT` on a zone cannot turn signing on, cannot change the policy, and
cannot turn it off. The API can create a signed zone and can create an unsigned
one; it cannot move a zone between those states.

### 2. There is no way to retrieve the DS record

Signing a zone accomplishes nothing until the DS record is published at the
parent. bindcar creates the keys (via BIND9) but exposes no way to read back the
resulting DS, so the operator has to go around the API — onto the BIND9 host,
into `/var/cache/bind`, and run `dnssec-dsfromkey` by hand.

That breaks the delegation step out of the automated path entirely, which is
precisely the step an operator most wants automated, because getting it wrong
takes the zone dark for validating resolvers.

### 3. Zone status does not report signing state

`GET` on a zone's status says nothing about DNSSEC. After enabling signing there
is no API answer to "is it signed yet?", "which keys are active?", or "when does
the current RRSIG set expire?" — all of which are the questions asked during a
rollout and during an incident.

Key rollover monitoring is the same gap seen over a longer time horizon.
BIND9 already knows the answers: each key's `K<zone>.+<alg>+<tag>.state` file
in the key directory carries the timing metadata (`Published`, `Active`,
`Retired`, `Removed`, plus goal/successor state), and
`rndc dnssec -status <zone>` reports the next scheduled key event. Neither is
reachable through the API today, so nothing downstream can answer "when does
this zone's KSK roll?".

**Downstream consumer (bindy, filed 2026-09-27):** bindy's
[ADR-0006](https://github.com/firestoned/bindy/blob/main/docs/adr/0006-dnssec-ds-record-status-reporting.md)
(bindy roadmap 07, DS record status reporting) publishes
`DNSZone.status.dnssec` with `signed`, `dsRecords`, `keyTag` and `algorithm` —
derived from DNSKEY queries over DNS, deliberately without bindcar changes.
Its `nextKeyRollover`/`lastKeyRollover` fields were left null precisely
because key timing is not derivable from the DNS plane; they stay null until
this roadmap ships the key-state surface.

## Approach

**This needs an ADR before any code.** Per `.claude/rules/testing.md` and the
repo's ADR convention, architecturally significant *how* goes through
`docs/adr/NNNN-title.md` first. Three questions in particular are design
decisions, not implementation details:

1. **Is enabling DNSSEC on a live zone safe to do through `rndc modzone`, or
   does it require freeze/thaw or a reload cycle?** This determines whether the
   operation can be atomic from the caller's point of view, and it is the
   question the whole roadmap turns on. It must be answered against the BIND9
   documentation and a live instance, not assumed.

2. **What does *disabling* DNSSEC mean?** Going secure → insecure is not
   symmetric with going insecure → secure: the DS must be withdrawn at the
   parent and the TTL honoured *before* signing stops, or the zone goes bogus
   for validating resolvers. The API may need to refuse the naive version of
   this outright.

3. **Is DS retrieval a zone sub-resource or part of zone status?** Affects the
   route shape and whether it is cached.

Only once those are settled should the task list below be executed.

## Tasks (post-ADR)

- [x] ADR: DNSSEC lifecycle transitions on live zones —
      [ADR-0001](../../docs/adr/0001-dnssec-lifecycle-transitions.md)
      (Accepted 2026-09-27).
- [x] `src/zones_types.rs`: `dnssec_policy` / `inline_signing` on
      `ModifyZoneRequest` (merge semantics; `"insecure"` and `"none"`
      transitions per ADR).
- [x] `src/zones.rs`: `apply_dnssec_request` in `modify_zone` +
      `rndc reconfig` activation; unsafe removal rejected with
      `ApiError::UnsafeDnssecTransition` (409).
- [x] DS retrieval endpoint: `GET /api/v1/zones/{name}/ds`, computed
      in-process (RFC 4034/4509) from public `K*.key` files under
      `BIND_KEY_DIR` (read-only mount; 501 when unset). Digest verified
      byte-identical to `dnssec-dsfromkey -2`.
- [x] DNSSEC block on the zone-status response (`src/dnssec.rs`,
      `ZoneStatusResponse.dnssec`): policy, signed yes/no, per-key states.
- [x] Key timing in that DNSSEC block, parsed from `rndc dnssec -status`
      (source settled by ADR-0001): per key, role (KSK/ZSK/CSK), states,
      since-timestamps and next rollover. Unblocks bindy's
      `DNSZone.status.dnssec.nextKeyRollover`/`lastKeyRollover`
      (bindy ADR-0006).
- [x] Tests: `src/dnssec_test.rs` (parser + RFC 4509 DS vector),
      `src/zones_test.rs` (each permitted transition, each refused one),
      `src/rndc_test.rs` (new commands).
- [x] Integration test against a real BIND9 with a `dnssec-policy` defined:
      kind e2e stage 9 (`integration-test/kind-e2e.sh`): create unsigned →
      enable → DNSKEY/RRSIG appear → read DS → refused removal → insecure →
      unsigned → removal. Same flow validated live against BIND 9.18.50
      outside kind on 2026-09-27, and against 9.20.32 (now the e2e default)
      on 2026-12-29.
- [x] `docs/src/advanced/dnssec.md`: delete-and-recreate procedure replaced
      with the PATCH lifecycle + DS/checkds/status API documentation.
- [x] [`01-dnssec-feature-summary.md`](01-dnssec-feature-summary.md)'s
      "Future Work" list updated to point here.
- [x] `.claude/CHANGELOG.md`.

Also new: `POST /api/v1/zones/{name}/dnssec/checkds` (report DS
published/withdrawn at the parent — required to complete rollovers and the
insecure transition when no parental agents are configured), and a
`BIND_KEY_DIR` deployment knob (canonicalized at startup like
`BIND_ZONE_DIR`).

## Out of scope

- **NSEC3 configuration.** Listed in roadmap 01's future work; it is a zone
  *configuration* option and belongs with the zone-config surface, not the
  lifecycle. Worth its own item if it is wanted.
- **Automating publication at the parent.** bindcar should *expose* the DS;
  getting it into the parent zone is the caller's business — it may not even be
  a zone bindcar manages.
- **Key management policy.** BIND9 owns key generation and rollover via
  `dnssec-policy`. This roadmap reports on that; it does not reimplement it.

## Definition of done

- A running unsigned zone can be signed through the API alone, and the change is
  observable through the API.
- The DS record for a signed zone is retrievable through the API.
- Unsafe transitions are refused with an error that says what would break.
- No zone deletion anywhere in the documented procedure.
