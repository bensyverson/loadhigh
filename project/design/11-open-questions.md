# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The draft's thirteen questions, the review's seven decisions, the nine questions revision 1 raised and the three the [design check](../2026-11-07-loadhigh-design-check.md) raised were all ruled on 2026-11-07: [2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md), its first section, ▸ Second round and ▸ Third round. In short, from the third round: kernels take the author's actors through field-only protocols; the top-HUD split fires at LYC = 8N − 1 and writes in that line's HBlank, hiding the window with WX; the window may share a `double` map. Each is applied in the parts it touches (01, 02, 03, 04, 05, 06, 08, 09, 10) by Revision 2.

## Open

New questions go here with options and a recommendation; ruled ones move to the rulings doc.

### 1. Are actor references, concrete or protocol, writable without `&`? (Revision 2)

The third-round ruling says a protocol-typed parameter is "read-only or `inout`". Part 3 ▸ Callables has said since revision 1 that actors and pools are identities, "passed by reference, writable, without `&`" (`self` included), and the check did not object. Applying the ruling literally would make `talk(npc: Talkable)` read-only unless `inout`, and a task cannot take `inout` (the check's m3: an `inout` held across a wait is the bug class D-REF-ACROSS-WAIT exists to prevent), so a task could not write the actor it animates (`grid.slide`, `talk`, `die`).

- **(a) Actor references are writable without `&`, concrete and protocol alike** (what Revision 2 wrote, [03-types.md](03-types.md) ▸ Callables). This is Swift's own behavior for class instances: `inout` is for values, a reference's target is mutable through the reference. Exclusivity still checks every actor argument against the other arguments and the callee's effects, so a reader finds every write by reading the callee's `writes`, and the call site shows `&` on every *value* that changes. Cost: a call site does not show that an actor argument may be written.
- **(b) Actor references are read-only unless `inout`, with `&` at the call site**, as the ruling reads. Tasks then take a `Kind?`-style identity for anything they write across waits, which needs a new rule ("a task may write a non-`inout` actor parameter"), or tasks cannot write actors at all, which breaks `talk`, `slide` and `die`.
- **(c) Both:** `&` is *required* at the call site for an actor the callee writes, as documentation, with no `inout` on the parameter (the checker knows from the callee's `writes`); a missing `&` is a fixable diagnostic. Tasks are allowed it because nothing is borrowed, the actor is an identity.

**Recommendation:** (a), with (c) as the version to adopt if Ben wants the write visible at the call site; (b) is unworkable for tasks. The revision is written as (a); switching to (c) touches only call sites in examples and one paragraph of part 3.

### 2. B is "one measured constant" (second-round ruling 5); Revision 2 adds a second, E (Revision 2)

The check's C7 showed a byte budget alone lets a budget spent in short entries overrun VBlank and lose its tail silently (mode-3 VRAM writes are ignored). Revision 2 keeps B in bytes and charges each queue entry `length + E` bytes, where E is the per-entry overhead in byte-equivalents (about 4 by arithmetic, measured with B in S3(a)). The author never sets either; `ldh budget` shows both. **Recommendation:** accept E as part of "the measured constant" (two numbers, one measurement, one formula used by the drain, the checker and the interpreter); the alternative, a budget in M-cycles, is the same thing in a unit authors do not think in.

### 3. gbcli ask: a protocol version on `doctor` (for the main thread, not a ruling)

`DoctorMade` carries only `checks` [V gbcli `crates/protocol/src/toolchain.rs:241–243`], so `ldh doctor` cannot check the protocol version the design assumed (check C10). The ask is a `protocol_version` field on `DoctorMade`, or a `version` op. Until it lands, `ldh doctor` reads `gbcli --version` on the CLI ([07-toolchain-cli.md](07-toolchain-cli.md) ▸ gbcli). Revision 2 could not file the gbcli leaf (no job leaves were in its scope); the main thread should.
