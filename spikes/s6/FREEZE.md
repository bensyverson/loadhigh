# S6 freeze

## Edition 4 (2026-11-09), Swift-style members, no re-run

Rewritten for rulings ▸ Twenty-fifth round 1 and 2 (leaf `4iXlod`): an enum member or union variant is written `.name` where its type is expected, or `Type.name` anywhere, and a bare name in a pattern binds. Ben ruled that this does not void S6 and that no re-run is made ("the primer needs a bump"). The primer's one rule line about enums and unions now teaches `E.a` or `.a` with an expected type, `match u { .Hit(d) => f(d), .Miss => {} }`, `u is .Miss`, and that bare pattern names bind; nothing else in it changed. It is 1,700 tokens, at the 1,700 cap (`python3 -I scripts/tokcount.py spikes/s6/primer.md`), and parses under `scripts/ldh_grammar_check.py`. diagnostics.md's D-MATCH-NOT-EXHAUSTIVE row writes the inserted arms `.Heal(_) => {}` and `.Run => {}`; nothing else in it changed. harness.md and the ten programs are unchanged: none of the ten uses an enum or a union.

SHA-256 (`shasum -a 256`):

```
6144229c3c2a1966b3cec0f0ec272226ec387e8df4f3ebfb47c6bec7e773ad87  spikes/s6/primer.md
6b0441804d89291e7158473847e29b83df4c12e24771c8dfc09bff3e0d15b99d  spikes/s6/harness.md
47e10d34267d117e73f66ac7d88918f6920dc5e2c51d9c37c1762e8ec3c89c6d  spikes/s6/diagnostics.md
```

## Edition 3 (2026-11-09), after the re-run

Frozen by the main thread after S6's re-run passed under rulings ▸ Sixteenth round 1. The primer gains five surgical additions answering the re-run's guesses beyond the primer and its checker findings (Sixteenth round 2): a bare `spawn K in ks` does nothing when full; `(x as px)`; `fn`/`proc`/`task` top-level only; fields, then handlers, then a script; `none` reserved. It is 1,672 tokens under a cap raised to 1,700 (`python3 -I scripts/tokcount.py spikes/s6/primer.md`), and parses under `scripts/ldh_grammar_check.py`. harness.md, diagnostics.md and the ten programs are unchanged (harness.md's freeze note still names 1,650, edition 2's cap). No S6 run has been made against edition 3.

SHA-256 (`shasum -a 256`):

```
c7e45b8971f462a389dd54870c0f1af647bbb9b179980dce35195e4208d1e650  spikes/s6/primer.md
6b0441804d89291e7158473847e29b83df4c12e24771c8dfc09bff3e0d15b99d  spikes/s6/harness.md
b4522271ca144d1697606e5b2e8443fa200c707fb7585ebbd60d32e68eaeb724  spikes/s6/diagnostics.md
```

> **2026-11-09, diagnostics.md revised (Ben).** Program 08's D-WRITES-EXCEED-BUDGET message now charges the group header, `= 360 + 18 × E + H = 458 in one tick`, where it read `= 360 + 18 × E = 450`, per rulings ▸ Twenty-fifth round 7 (08's row, Revision 13). Nothing else in the file changed, and no S6 run was made against it. New SHA-256 (`shasum -a 256`):
>
> ```
> 15811db291d4def8d3118dff6e9484e0df6eef8c5d311cf46e7a0db0a197e769  spikes/s6/diagnostics.md
> ```

## Edition 2 (2026-11-09), for the re-run

Frozen at commit 83e5da3 by the main thread, after an independent review (Opus, read-only) whose must-fix and recommended findings were applied in that commit (rulings ▸ Fourteenth round 1; leaf `MtKbtB`). The primer is 1,650 tokens, at the new 1,650 cap, by `python3 -I scripts/tokcount.py spikes/s6/primer.md` (its regex approximation), and parses under `scripts/ldh_grammar_check.py`. The ten programs are unchanged from edition 1. Nothing below may change before the re-run reports; a change voids runs made against these hashes. The third spec is written after this freeze and is not part of the frozen set.

SHA-256 (`shasum -a 256`):

```
b75e009893cc3add5ad4737ad2155f97333302a8ca28e9d087b2bd6babf195b7  spikes/s6/primer.md
6b0441804d89291e7158473847e29b83df4c12e24771c8dfc09bff3e0d15b99d  spikes/s6/harness.md
b4522271ca144d1697606e5b2e8443fa200c707fb7585ebbd60d32e68eaeb724  spikes/s6/diagnostics.md
```

`errors/01.ldh`–`10.ldh`: as edition 1, below.

## Edition 1 (2026-11-08)

Frozen at commit f117cad by the main thread, after an independent review (Opus, read-only) and the fixes it called for. The primer is 1,500 tokens by `python3 -I scripts/tokcount.py spikes/s6/primer.md` (its regex approximation; harness.md ▸ Freeze note). Nothing below may change before S6(3) reports; a change re-opens S6(1) and voids runs made against the old hashes. KEY.md is not frozen and is never shown to a subject.

SHA-256 (`shasum -a 256`):

```
2001462af8611b7e7a8e0640b53628395a415733b8c0155548d96e99470c44e0  spikes/s6/primer.md
9f8c0186564465c19638392f79f05c0aeddf0dc50ac0b58197e183482a6b106b  spikes/s6/harness.md
2b8f703475d37eed173d1b11b11ae272bcb2dad55f162713c02408c1e973d421  spikes/s6/diagnostics.md
f6af6553e959ca7ad99396d3e9badd5f11ac6ab65c90c996628e94f551d36bd4  spikes/s6/errors/01.ldh
b879e6b3c930487d355e4a2fcabc209cb0cb4909d4b5654b7b15017e72cfdef5  spikes/s6/errors/02.ldh
3e3f8c4dc0a690f8d1c4bce6b734a369c107de6d17349f5fb604a27251fb8cf6  spikes/s6/errors/03.ldh
f3d6c6768be578a1af9f13d011a4d4fe5f524b792b5d8e0b6863d9a3a8201ba6  spikes/s6/errors/04.ldh
125f5a289ce5763f7b4cff606bd4bf7c26760deab1f431611c55e6a864c6c858  spikes/s6/errors/05.ldh
f3935887e85a1565fd868fdad0f13664642eac194efa22c54552bf2e6acc0650  spikes/s6/errors/06.ldh
b419f2d501b2d8b5cd3abf22a7f8f2b528a83e7b0fbe37e4738505e27c043249  spikes/s6/errors/07.ldh
97158ee3a1030f2430f01ce1f980acca4521ff10f82a101001ce7d531129d4d0  spikes/s6/errors/08.ldh
0133046a9c2c35b9c84d0966d6a3fefc0d4486de8b1c9546caa322c579a14862  spikes/s6/errors/09.ldh
f4a141857d89a2bccac6c11845e4c782cf2fed82fa01eaec52d81b4505fb8683  spikes/s6/errors/10.ldh
```
