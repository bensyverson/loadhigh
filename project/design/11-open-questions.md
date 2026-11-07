# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Each is architectural or a requirement ambiguity, so it's Ben's; the designer's recommendation is marked. The five semantics rulings are in [04-semantics.md](04-semantics.md) ▸ Rulings and not repeated.

1. **Braces or indentation.** The design chooses braces with newline-terminated statements ([01-language.md](01-language.md) ▸ Surface decisions). Options: (a) braces, as designed; (b) Tick's indentation with `:`; (c) run S4/S6 both ways and let the data decide. **Recommend (a)**, with (c) only if the Opus review disputes it: formatter ownership of layout and error recovery are worth ~2 tokens per block.

2. **Three callables (`fn`/`proc`/`task`) or two.** The draft semantics had two. **Recommend three** (04 §4 ▸ Changed), with S6 measuring whether agents stumble on the keyword (R9) and a pre-agreed fallback (collapse `proc` into `task`, warn when `await` is on a non-waiting task).

3. **Where the dependency line sits.** Planned: `serde`/`serde_json` only (needed anyway for gbcli's protocol crate), hand-written argument parsing, no PNG crate (gbcli converts). Options for PNG in `ldh-assets` (`.pix` ↔ PNG): (a) a tiny hand-written PNG encoder/decoder for 2-bit indexed images (~300 lines, zlib stored blocks only); (b) the `png` crate. **Recommend (a)**: the format subset is fixed and small, and the house rule prefers it.

4. **`ldh play` for humans.** Options: (a) defer to edition 2, humans play the ROM in SameBoy's GUI after `ldh build`; (b) a terminal renderer (half-block characters, 60 fps is unrealistic; fine for stepping); (c) a window via a dependency (`minifb`/SDL2). **Recommend (a)** for edition 1, with (b) as a cheap debugging aid if an agent asks for it; the agent-first loop is `run --shot` and gbcli.

5. **The asset-conversion seam with gbcli.** `ldh` needs the dedup map and tile indices from `rgbgfx` conversion to emit metasprite and map tables ([09-assets.md](09-assets.md)). Options: (a) gbcli adds an `assets` protocol op returning typed results (recommended; a leaf under gbcli's stage 6); (b) `ldh` parses `rgbgfx`'s output files itself (a twin of gbcli's logic); (c) `ldh` calls `rgbgfx` directly (two owners of one convention). **Recommend (a)**; until it lands, S11 can prototype against `build`'s files.

6. **Edition 1 hardware scope.** Options: (a) DMG first, GBC palettes as declared-but-validated data, `both` builds in edition 1.1; (b) DMG and GBC from the start. **Recommend (a)**: the corpus's only GBC need is the top-down game's palettes, and GBC double-speed, VRAM bank 1 and attribute maps each add runtime and allocator work. The language is designed so (b) is additive.

7. **Which mapper(s).** MBC5 with 8 KB SRAM for everything (the de facto default [R]) versus MBC1 for small games. **Recommend MBC5 only** in edition 1: one bank model, `game { mapper }` reserved.

8. **Kernels in LoadHigh or in asm.** Designed as LoadHigh with `asm` hatches where S7 says so. The alternative (all kernels hand-written asm with Rust models) is faster at run time and loses dogfooding and readability. **Recommend as designed**, revisit only on an S7 FAIL.

9. **Tick divisor / 30 fps mode.** Not in edition 1 (04 §1). If a target game needs more logic per tick than a frame allows, a declared `tick every 2 frames` is the mechanism. **Recommend backlog** until a game needs it.

10. **Spec corrections the design assumes.** The design treats these as spec errata, not language problems: the raster road anchor (raster/S:37), the RPG example damage line and 37-column message (rpg/S:249-250), Q3's wording (raster/S:31). Ben should confirm they're to be corrected in `bakeoff/specs.md` before S4 transcribes the games.

11. **Who writes the two new specs for S6** (a breakout and a Frogger-like are proposed). They must be unseen by the designer's primer-writing; **recommend the main thread writes them after the primer is frozen**, or Ben picks two of his own.

12. **Repo rename timing.** The design's in-repo links are relative; `project/design/09-assets.md` links to gbcli by a relative `../../../gbcli/` path, which survives a rename of this repo but not a move of gbcli. Fine as is; flagging it.

13. **`.pix` as a house format.** If S10 passes, `.pix` is worth a gbcli view (`gbcli view tiles --pix`) so both tools print art the same way. **Recommend deciding after S10.**
