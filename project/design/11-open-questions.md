# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The draft's thirteen questions, the review's seven decisions, and the nine questions revision 1 raised were all ruled on 2026-11-07: [2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md), its first section and ▸ Second round. In short, from the second round: ruling 4 is errors by default with `allow tear` as the author's opt-in; construction uses Swift's labels (`Stats(hp: 12)`); Go's `else` rule stays; `goto` blanks the screen unless `goto X seamless`; B is one measured constant; the reserved/contextual keyword split, the window + line-8 split for edition 1's HUD, unmeasured `std` services until the RPG, and an agent on a third model for S6's Wizard-of-Oz are accepted as recommended. Each is applied in the parts it touches (02, 04, 05, 08).

## Open

1. **`lark[interegular]` as a script dependency.** The checker's strict build proves the LALR tables conflict-free, but Lark's second strict check, that no two terminal regexes overlap, needs the optional `interegular` package, which the script does not declare (house rule: ask before adding). Options: (a) add it (`dependencies = ["lark[interegular]==1.3.1"]`), so the strict build also catches a terminal that can shadow another; (b) leave it out; the contextual lexer's per-state terminal sets make overlaps rare, and S4 would surface one as a mis-lexed corpus token. **Recommend (a)**: it is one pure-Python package, and the check is exactly the kind a hand-written Rust lexer cannot get for free later.

Nothing else is open at this writing. New questions go here with options and a recommendation; ruled ones move to the rulings doc.
