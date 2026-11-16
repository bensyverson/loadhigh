# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The draft's thirteen questions, the review's seven decisions, the nine questions revision 1 raised and the three the [design check](../2026-11-07-loadhigh-design-check.md) raised were all ruled on 2026-11-07: [2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md), its first section, ▸ Second round and ▸ Third round. In short, from the third round: kernels take the author's actors through field-only protocols; the top-HUD split fires at LYC = 8N − 1 and writes in that line's HBlank, hiding the window with WX; the window may share a `double` map. Each is applied in the parts it touches (01, 02, 03, 04, 05, 06, 08, 09, 10) by Revision 2.

## Open

New questions go here with options and a recommendation; their rulings are recorded in the rulings doc. Numbers are shared with [11-answered-questions.md](11-answered-questions.md) and never reused. A question once ruled, decided, settled or withdrawn moves whole to that file and leaves nothing here, so this file lists only what is open ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fifty-second round 7, and ▸ Eighty-eighth round 19, which dropped the stubs). A number missing here is in the answered file. `python3 -I scripts/question_refs.py` checks the numbers and the links into both files.

Questions 1 (actor references writable without `&`: yes, option a) and 2 (E beside B: yes) were ruled on 2026-11-07: [rulings doc ▸ Fourth round](../2026-11-07-rulings-design-review.md). What remains is for the main thread, not Ben.

### 131. What is an actor's `pal`, and what does it do on the DMG? (found 2026-11-10, leaf `0qr9f8`) — held by Ben on 2026-11-10 until the GBC build

03 lists `pal` among an actor's built-in fields and 09 says "sprites take `pal` per actor", but no part gives its type (`palette`? `palette?`, with `none` for the sheet's own?) or says what a DMG build does with it (OBP0 or OBP1, a shade map as `bg.pal` is, or nothing). 09 Revision 17 says only that it "is not changed by this revision". The help pages leave `pal` unexplained. **Recommendation:** decide with the GBC build; until then say in 03 that `pal` is a `palette?` that edition 1 checks and the DMG ignores. **Update (2026-11-13, Seventy-third round, ballot ▸ Already settled, stale or held):** the type is ruled, `palette?`, where `none` means the sprite's own palette (rulings ▸ Sixty-seventh round 4 (4)), and reading it on a kind with no sprite is an error (Sixty-first round 2); what a DMG build does with it stays held for the GBC build.

### 549. A full lane's capacity floor (found 2026-11-14, leaf `qVAamI`) — held until the backend's drain model

Split from [question 520](11-answered-questions.md) (d) by rulings ▸ Eighty-eighth round 7. 04 §7 ▸ A full queue stalls the tick has a full lane block the append, and 05 ▸ Background makes each lane's capacity "a compile-time constant from the drain model's worst backlog over the program's constant-size writes". That drain model is not built in ldh-check, and a program whose writes are all dynamic would get a capacity of 0 by that rule, so every append would block. The capacity needs a floor: at least B, or the largest entry the program can make. The interpreter does not model the blocked append. **Recommendation:** decide with the backend's drain model, since the floor is WRAM the ROM spends.

**Applied provisionally 2026-11-16 (leaf `cvdNub`):** (a) is built — `D-SAVED-REFERENCE`, 08 Revision 547, 03 Revision 472, 04 Revision 561 — on the recommendation above, while Ben is away; his word on it makes it a ruling (or reverts it). The refusal is at the declaration, names the place, and its remedy says to save an index or a field of the kind.
