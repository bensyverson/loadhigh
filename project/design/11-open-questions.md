# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The draft's thirteen questions, the review's seven decisions, the nine questions revision 1 raised and the three the [design check](../2026-11-07-loadhigh-design-check.md) raised were all ruled on 2026-11-07: [2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md), its first section, ▸ Second round and ▸ Third round. In short, from the third round: kernels take the author's actors through field-only protocols; the top-HUD split fires at LYC = 8N − 1 and writes in that line's HBlank, hiding the window with WX; the window may share a `double` map. Each is applied in the parts it touches (01, 02, 03, 04, 05, 06, 08, 09, 10) by Revision 2.

## Open

New questions go here with options and a recommendation; ruled ones move to the rulings doc.

Questions 1 (actor references writable without `&`: yes, option a) and 2 (E beside B: yes) were ruled on 2026-11-07: [rulings doc ▸ Fourth round](../2026-11-07-rulings-design-review.md). What remains is for the main thread, not Ben.

### 4. Two `suspend others` issuers in one tick (found 2026-11-08 lowering T16's union)

Two owners can each reach `suspend others` in the same tick, since phase 3 tests `wSuspend` only at its top (patterns.md ▸ §9 *No row: two `others` issuers at once*). 04 §5's "nested suspensions union" read literally freezes both issuers, a deadlock; S2's interp.py instead lets the later overwrite the earlier, which loses a suspension. Options: (a) **first in walk order wins**: a later issuer that tick is itself frozen from that statement, and its suspension begins when the first ends; (b) the union, accepting the deadlock as the author's bug, with a diagnostic where the checker can see two issuers; (c) last wins. **Recommendation: (a)**, deterministic in walk order and no deadlock; both executors already share the walk order.

### 5. A `kill` of the issuing actor inside its suspend body (found 2026-11-08)

The kill ends the trail before the body's end clears the bit, so the scene stays frozen for good, in the lowering and in S2's interp.py. 04 doesn't say whether a kill ends a suspension. **Recommendation: a slot's death ends every suspension it issued** (the runtime clears that site's bit when it frees the slot), as a `goto` already leaves nothing set.

### 3. gbcli ask: a protocol version on `doctor` (for the main thread, not a ruling) — settled 2026-11-08

> **Settled:** gbcli answered with a `version` op (`VersionMade { gbcli, protocol, sameboy, patch_set }`, `PROTOCOL_VERSION` 1; leaf `sUOJQb`), not a field on `DoctorMade`, and its `assets` op (leaf `7gGMeZ`) has landed too; `ldh doctor` uses the op ([07-toolchain-cli.md](07-toolchain-cli.md) ▸ gbcli). Kept here as the record; nothing remains open under this heading.

`DoctorMade` carries only `checks` [V gbcli `crates/protocol/src/toolchain.rs:275–277`, as of 2026-11-07; was 241–243 at the check], so `ldh doctor` cannot check the protocol version the design assumed (check C10). The ask is a `protocol_version` field on `DoctorMade`, or a `version` op. Until it lands, `ldh doctor` reads `gbcli --version` on the CLI ([07-toolchain-cli.md](07-toolchain-cli.md) ▸ gbcli). Filed by the main thread on 2026-11-07 as gbcli leaf `sUOJQb`; the `assets` op is gbcli leaf `7gGMeZ`.
