# LoadHigh: open questions for Ben

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). The draft's thirteen questions, the review's seven decisions, the nine questions revision 1 raised and the three the [design check](../2026-11-07-loadhigh-design-check.md) raised were all ruled on 2026-11-07: [2026-11-07-rulings-design-review.md](../2026-11-07-rulings-design-review.md), its first section, ▸ Second round and ▸ Third round. In short, from the third round: kernels take the author's actors through field-only protocols; the top-HUD split fires at LYC = 8N − 1 and writes in that line's HBlank, hiding the window with WX; the window may share a `double` map. Each is applied in the parts it touches (01, 02, 03, 04, 05, 06, 08, 09, 10) by Revision 2.

## Open

New questions go here with options and a recommendation; their rulings are recorded in the rulings doc. Numbers are shared with [11-answered-questions.md](11-answered-questions.md) and never reused. A question once ruled, decided, settled or withdrawn moves whole to that file, and leaves here a one-line stub under its number that links to it, so every number stays visible in this file ([rulings](../2026-11-07-rulings-design-review.md) ▸ Fifty-second round 7). `python3 -I scripts/question_refs.py` checks the numbers, the stubs and the links into both files.

Questions 1 (actor references writable without `&`: yes, option a) and 2 (E beside B: yes) were ruled on 2026-11-07: [rulings doc ▸ Fourth round](../2026-11-07-rulings-design-review.md). What remains is for the main thread, not Ben.

### 4. Two `suspend others` issuers in one tick (found 2026-11-08 lowering T16's union) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#4-two-suspend-others-issuers-in-one-tick-found-2026-11-08-lowering-t16s-union--ruled-2026-11-09)

### 5. A `kill` of the issuing actor inside its suspend body (found 2026-11-08) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#5-a-kill-of-the-issuing-actor-inside-its-suspend-body-found-2026-11-08--ruled-2026-11-09)

### 6. B and F when the `double` lane drains beside the visible lane (found 2026-11-08, leaf GDCyO9) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#6-b-and-f-when-the-double-lane-drains-beside-the-visible-lane-found-2026-11-08-leaf-gdcyo9--ruled-2026-11-09)

### 7. Do a killed actor's own trails run for the rest of its tick? (found 2026-11-09, applying Fourteenth round 9) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#7-do-a-killed-actors-own-trails-run-for-the-rest-of-its-tick-found-2026-11-09-applying-fourteenth-round-9--ruled-2026-11-09)

### 8. When does `suspend others` start freezing: at the statement or the next tick? (found 2026-11-09) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#8-when-does-suspend-others-start-freezing-at-the-statement-or-the-next-tick-found-2026-11-09--ruled-2026-11-09)

### 9. A `cut` and a `suspend others` in the same tick (found 2026-11-09) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#9-a-cut-and-a-suspend-others-in-the-same-tick-found-2026-11-09--ruled-2026-11-09)

### 10. When does a suspension's end take effect within its tick? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#10-when-does-a-suspensions-end-take-effect-within-its-tick-found-2026-11-09-leaf-qlctzy--ruled-2026-11-09)

### 11. Does an `emit` enter a frozen owner's handler? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#11-does-an-emit-enter-a-frozen-owners-handler-found-2026-11-09-leaf-qlctzy--ruled-2026-11-09)

### 12. Does an `emit`, or a hit, enter a handler of a slot killed this tick? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#12-does-an-emit-or-a-hit-enter-a-handler-of-a-slot-killed-this-tick-found-2026-11-09-leaf-qlctzy--ruled-2026-11-09)

### 13. Does "a wait counts from the tick after it is entered" cover `wait until` and `wait press`? (found 2026-11-09, leaf qLcTZY) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#13-does-a-wait-counts-from-the-tick-after-it-is-entered-cover-wait-until-and-wait-press-found-2026-11-09-leaf-qlctzy--ruled-2026-11-09)

### 3. gbcli ask: a protocol version on `doctor` (for the main thread, not a ruling) — settled 2026-11-08 — answered, see [11-answered-questions.md](11-answered-questions.md#3-gbcli-ask-a-protocol-version-on-doctor-for-the-main-thread-not-a-ruling--settled-2026-11-08)

### 14. Does an `emit`'s trail finish its turn when the handler it enters suspends? (found 2026-11-09, leaf 24xAuE) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#14-does-an-emits-trail-finish-its-turn-when-the-handler-it-enters-suspends-found-2026-11-09-leaf-24xaue--ruled-2026-11-09)

### 15. Does a `suspend others` reached in an `on hit` freeze the later `on hit` entries of that tick? (found 2026-11-09, leaf 24xAuE) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#15-does-a-suspend-others-reached-in-an-on-hit-freeze-the-later-on-hit-entries-of-that-tick-found-2026-11-09-leaf-24xaue--ruled-2026-11-09)

### 16. Does `Kind.alive` read false for an actor killed this tick? (found 2026-11-09, leaf 24xAuE) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#16-does-kindalive-read-false-for-an-actor-killed-this-tick-found-2026-11-09-leaf-24xaue--ruled-2026-11-09)

### 17. Exclusivity: the whole actor, or only what the parameter can reach? (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#17-exclusivity-the-whole-actor-or-only-what-the-parameter-can-reach-found-2026-11-09-leaf-ymuyxe--ruled-2026-11-09)

### 18. Catalog templates that hold one of 08's wordings (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#18-catalog-templates-that-hold-one-of-08s-wordings-found-2026-11-09-leaf-ymuyxe--ruled-2026-11-09)

### 19. Names the S4 corpus invents at its gaps (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#19-names-the-s4-corpus-invents-at-its-gaps-found-2026-11-09-leaf-ymuyxe--ruled-2026-11-09)

### 20. The type of `sign` (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#20-the-type-of-sign-found-2026-11-09-leaf-ymuyxe--ruled-2026-11-09)

### 21. No code for a plain type mismatch (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#21-no-code-for-a-plain-type-mismatch-found-2026-11-09-leaf-ymuyxe--ruled-2026-11-09)

### 22. Which single names a `let` pattern resolves before binding (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#22-which-single-names-a-let-pattern-resolves-before-binding-found-2026-11-09-leaf-ymuyxe--ruled-2026-11-09)

### 23. D-SINGLE-KIND-UNGUARDED in tests and top-level callables (found 2026-11-09, leaf YMuyXe) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#23-d-single-kind-unguarded-in-tests-and-top-level-callables-found-2026-11-09-leaf-ymuyxe--ruled-2026-11-09)

### 24. Whether a `repeat n` or `for` body's wait counts for loop-must-wait (found 2026-11-09, leaf 0rq6Gq) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#24-whether-a-repeat-n-or-for-bodys-wait-counts-for-loop-must-wait-found-2026-11-09-leaf-0rq6gq--ruled-2026-11-09)

### 25. Whether D-WRITES-EXCEED-BUDGET charges the group header H (found 2026-11-09, leaf 0rq6Gq) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#25-whether-d-writes-exceed-budget-charges-the-group-header-h-found-2026-11-09-leaf-0rq6gq--ruled-2026-11-09)

### 26. Which waits give a trail a timer (found 2026-11-09, leaf 0rq6Gq) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#26-which-waits-give-a-trail-a-timer-found-2026-11-09-leaf-0rq6gq--ruled-2026-11-09)

### 27. What unary minus means on an unsigned value (found 2026-11-09, leaf HQ9DIF) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#27-what-unary-minus-means-on-an-unsigned-value-found-2026-11-09-leaf-hq9dif--ruled-2026-11-09)

### 28. A task called inside an expression: which code, and is it fixable? (found 2026-11-09, leaf 0bDH0P) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#28-a-task-called-inside-an-expression-which-code-and-is-it-fixable-found-2026-11-09-leaf-0bdh0p--ruled-2026-11-09)

### 29. Can a handler stand in a race or par branch? (found 2026-11-09, leaf 0bDH0P) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#29-can-a-handler-stand-in-a-race-or-par-branch-found-2026-11-09-leaf-0bdh0p--ruled-2026-11-09)

### 30. The frozen numeric vectors use the superseded 127 sine table (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9) — answered, see [11-answered-questions.md](11-answered-questions.md#30-the-frozen-numeric-vectors-use-the-superseded-127-sine-table-found-2026-11-09-leaf-pwu13p--ruled-2026-11-09-and-applied-rulings--twenty-eighth-round-7-and-9)

### 31. The trace record: 06, trace.md and the frozen files disagree (found 2026-11-09, leaf 7GFMLH) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9) — answered, see [11-answered-questions.md](11-answered-questions.md#31-the-trace-record-06-tracemd-and-the-frozen-files-disagree-found-2026-11-09-leaf-7gfmlh--ruled-2026-11-09-and-applied-rulings--twenty-eighth-round-7-and-9)

### 32. Which type `a +| b` saturates in when the operands' types differ (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9) — answered, see [11-answered-questions.md](11-answered-questions.md#32-which-type-a--b-saturates-in-when-the-operands-types-differ-found-2026-11-09-leaf-pwu13p--ruled-2026-11-09-and-applied-rulings--twenty-eighth-round-7-and-9)

### 33. What 05's line-breaking table leaves to the wrapper (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7 and 9) — answered, see [11-answered-questions.md](11-answered-questions.md#33-what-05s-line-breaking-table-leaves-to-the-wrapper-found-2026-11-09-leaf-pwu13p--ruled-2026-11-09-and-applied-rulings--twenty-eighth-round-7-and-9)

### 34. `rng NAME seeded 0` never changes (found 2026-11-09, leaf pwu13p) — ruled 2026-11-09 and applied (rulings ▸ Twenty-eighth round 7) — answered, see [11-answered-questions.md](11-answered-questions.md#34-rng-name-seeded-0-never-changes-found-2026-11-09-leaf-pwu13p--ruled-2026-11-09-and-applied-rulings--twenty-eighth-round-7)

### 35. How `is` and `as` name a variant once a bare name never does (found 2026-11-09, leaf 4iXlod) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#35-how-is-and-as-name-a-variant-once-a-bare-name-never-does-found-2026-11-09-leaf-4ixlod--ruled-2026-11-09)

### 36. Where a leading dot starts an implicit member (found 2026-11-09, leaf 4iXlod) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#36-where-a-leading-dot-starts-an-implicit-member-found-2026-11-09-leaf-4ixlod--ruled-2026-11-09)

### 37. A bare name written for a member of the matched type (found 2026-11-09, leaf 4iXlod) — ruled 2026-11-09 — answered, see [11-answered-questions.md](11-answered-questions.md#37-a-bare-name-written-for-a-member-of-the-matched-type-found-2026-11-09-leaf-4ixlod--ruled-2026-11-09)

### 38. A by-value argument and the global it came from (found 2026-11-09, leaf 4VRbdv) — ruled 2026-11-09, option (b), and applied (rulings ▸ Twenty-eighth round 8) — answered, see [11-answered-questions.md](11-answered-questions.md#38-a-by-value-argument-and-the-global-it-came-from-found-2026-11-09-leaf-4vrbdv--ruled-2026-11-09-option-b-and-applied-rulings--twenty-eighth-round-8)

### 39. A refutable pattern in a `let` with no `else` (found 2026-11-09, leaf uqoIRB) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#39-a-refutable-pattern-in-a-let-with-no-else-found-2026-11-09-leaf-uqoirb--ruled)

### 40. An implicit member in a table cell (found 2026-11-09, leaf uqoIRB) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#40-an-implicit-member-in-a-table-cell-found-2026-11-09-leaf-uqoirb--ruled)

### 41. `class`, and whether spelling slips get one code (found 2026-11-09, leaf Yu2nQ0) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#41-class-and-whether-spelling-slips-get-one-code-found-2026-11-09-leaf-yu2nq0--ruled)

### 45. 05's platformer bodies name a parameter `pos`, a built-in name (found 2026-11-09, leaf l3pgqW) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#45-05s-platformer-bodies-name-a-parameter-pos-a-built-in-name-found-2026-11-09-leaf-l3pgqw--ruled)

### 46. The type of `rand(a, b)` (found 2026-11-09, leaf l3pgqW) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#46-the-type-of-randa-b-found-2026-11-09-leaf-l3pgqw--ruled)

### 47. The types of `min`, `max`, `clamp` and `abs` (found 2026-11-09, leaf l3pgqW) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#47-the-types-of-min-max-clamp-and-abs-found-2026-11-09-leaf-l3pgqw--ruled)

### 48. When a scene's legend spawns go live, and whether a `ram` map survives a `goto` (found 2026-11-09, leaf l3pgqW) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#48-when-a-scenes-legend-spawns-go-live-and-whether-a-ram-map-survives-a-goto-found-2026-11-09-leaf-l3pgqw--ruled)

### 49. Where the platformer's F1–F8 live (found 2026-11-09, leaf l3pgqW) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#49-where-the-platformers-f1f8-live-found-2026-11-09-leaf-l3pgqw--ruled)

### 50. The operand and result types of `&`, `|`, `^` and `~` (found 2026-11-09, leaf 0KaqlZ) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#50-the-operand-and-result-types-of----and--found-2026-11-09-leaf-0kaqlz--ruled)

### 55. A manifest whose `target:` this `ldh` does not build (found 2026-11-09, leaf ZBvfeb) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#55-a-manifest-whose-target-this-ldh-does-not-build-found-2026-11-09-leaf-zbvfeb--ruled)

### 56. The test statement `sram "file"` beside the flag `--sav` (found 2026-11-09, leaf ZBvfeb) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#56-the-test-statement-sram-file-beside-the-flag---sav-found-2026-11-09-leaf-zbvfeb--ruled)

### 63. No code for a wrong argument count (found 2026-11-09, leaf 2mxZBI) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#63-no-code-for-a-wrong-argument-count-found-2026-11-09-leaf-2mxzbi--ruled)

### 64. The paper scroller calls `platformer.ride`, which std.platformer does not declare (found 2026-11-09, leaf 2mxZBI) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#64-the-paper-scroller-calls-platformerride-which-stdplatformer-does-not-declare-found-2026-11-09-leaf-2mxzbi--ruled)

### 65. One angle unit, and what replaces `rotate` and `angle_between` (found 2026-11-09, leaf k4N9jX) — withdrawn — answered, see [11-answered-questions.md](11-answered-questions.md#65-one-angle-unit-and-what-replaces-rotate-and-angle_between-found-2026-11-09-leaf-k4n9jx--withdrawn)

### 66. Is a task's by-value argument copied at the call? (found 2026-11-09, leaf k4N9jX) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#66-is-a-tasks-by-value-argument-copied-at-the-call-found-2026-11-09-leaf-k4n9jx--ruled)

### 67. Un-park 16-bit positions per kind for the shmup? (found 2026-11-09, leaf k4N9jX) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#67-un-park-16-bit-positions-per-kind-for-the-shmup-found-2026-11-09-leaf-k4n9jx--ruled)

### 68. The canvas: a declaration, a handle and pixel built-ins (found 2026-11-09, leaf oEJ1fu) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#68-the-canvas-a-declaration-a-handle-and-pixel-built-ins-found-2026-11-09-leaf-oej1fu--ruled)

### 69. How is a computed table written? (found 2026-11-10, leaf VUhtxg) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#69-how-is-a-computed-table-written-found-2026-11-10-leaf-vuhtxg--ruled)

### 70. What do two raster bands in one scene mean? (found 2026-11-10, leaf VUhtxg) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#70-what-do-two-raster-bands-in-one-scene-mean-found-2026-11-10-leaf-vuhtxg--ruled)

### 71. Does a sprite frame cost an object for an empty cell? (found 2026-11-10, leaf VUhtxg) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#71-does-a-sprite-frame-cost-an-object-for-an-empty-cell-found-2026-11-10-leaf-vuhtxg--ruled)

### 74. How a program plays the sound channels (found 2026-11-10, leaf `5vUXyz`) — ruled and applied — answered, see [11-answered-questions.md](11-answered-questions.md#74-how-a-program-plays-the-sound-channels-found-2026-11-10-leaf-5vuxyz--ruled-and-applied)

### 75. Who owns a voice when music and effects also play (found 2026-11-10, leaf `5vUXyz`) — ruled and applied — answered, see [11-answered-questions.md](11-answered-questions.md#75-who-owns-a-voice-when-music-and-effects-also-play-found-2026-11-10-leaf-5vuxyz--ruled-and-applied)

### 76. Hexadecimal in a text template (found 2026-11-10, leaf `5vUXyz`) — withdrawn — answered, see [11-answered-questions.md](11-answered-questions.md#76-hexadecimal-in-a-text-template-found-2026-11-10-leaf-5vuxyz--withdrawn)

### 77. What `play` is underneath (found 2026-11-10, leaf `5vUXyz`) — ruled and applied — answered, see [11-answered-questions.md](11-answered-questions.md#77-what-play-is-underneath-found-2026-11-10-leaf-5vuxyz--ruled-and-applied)

### 79. A raster target that blanks lines, `show` (found 2026-11-10, leaf ETnBkt) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#79-a-raster-target-that-blanks-lines-show-found-2026-11-10-leaf-etnbkt--ruled)

### 80. Four things 04 does not say about writing a map (found 2026-11-10, leaf ETnBkt) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#80-four-things-04-does-not-say-about-writing-a-map-found-2026-11-10-leaf-etnbkt--ruled)

### 81. Seeding a random stream at run time (found 2026-11-10, leaf ETnBkt) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#81-seeding-a-random-stream-at-run-time-found-2026-11-10-leaf-etnbkt--ruled)

### 82. A positional argument after a labeled one (found 2026-11-10, review of 42de835) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#82-a-positional-argument-after-a-labeled-one-found-2026-11-10-review-of-42de835--ruled)

### 83. The range of an rng stream's seed (found 2026-11-10, review of ea473b6) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#83-the-range-of-an-rng-streams-seed-found-2026-11-10-review-of-ea473b6--ruled)

### 84. `rand` on two bare literals with no expected type (found 2026-11-10, review of 60c664d) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#84-rand-on-two-bare-literals-with-no-expected-type-found-2026-11-10-review-of-60c664d--ruled)

### 85. A `let` of a union's only variant (found 2026-11-10, review of c1dae46) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#85-a-let-of-a-unions-only-variant-found-2026-11-10-review-of-c1dae46--ruled)

### 86. The music kernel's name (found 2026-11-10, leaf `9BWfvG`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#86-the-music-kernels-name-found-2026-11-10-leaf-9bwfvg--ruled)

### 87. Paused, do left and right move a step or a beat? (found 2026-11-10, leaf `9BWfvG`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#87-paused-do-left-and-right-move-a-step-or-a-beat-found-2026-11-10-leaf-9bwfvg--ruled)

### 88. Is sitting a creature out part of the song? (found 2026-11-10, leaf `9BWfvG`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#88-is-sitting-a-creature-out-part-of-the-song-found-2026-11-10-leaf-9bwfvg--ruled)

### 89. The tricks: one at a time, and what each does (found 2026-11-10, leaf `9BWfvG`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#89-the-tricks-one-at-a-time-and-what-each-does-found-2026-11-10-leaf-9bwfvg--ruled)

### 90. In the option screens, A and B step a row's choice (found 2026-11-10, leaf `9BWfvG`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#90-in-the-option-screens-a-and-b-step-a-rows-choice-found-2026-11-10-leaf-9bwfvg--ruled)

### 91. How does a program change screens without stopping its song? (found 2026-11-10, leaf `uBdrg8`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#91-how-does-a-program-change-screens-without-stopping-its-song-found-2026-11-10-leaf-ubdrg8--ruled)

### 92. How does a sprite's picture change at run time? (found 2026-11-10, leaf `uBdrg8`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#92-how-does-a-sprites-picture-change-at-run-time-found-2026-11-10-leaf-ubdrg8--ruled)

### 93. Do variable text's `speed max` and the canvas's trickle count the group header? (found 2026-11-10, review of `caf4c6b`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#93-do-variable-texts-speed-max-and-the-canvass-trickle-count-the-group-header-found-2026-11-10-review-of-caf4c6b--ruled)

### 94. What does `goto X fade N`, with no `seamless`, report? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (a), as built (rulings ▸ Thirty-ninth round) — answered, see [11-answered-questions.md](11-answered-questions.md#94-what-does-goto-x-fade-n-with-no-seamless-report-found-2026-11-10-leaf-wjobei--ruled-2026-11-10-option-a-as-built-rulings--thirty-ninth-round)

### 95. May a line start with `part`? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (b); applied (rulings ▸ Thirty-ninth round) — answered, see [11-answered-questions.md](11-answered-questions.md#95-may-a-line-start-with-part-found-2026-11-10-leaf-wjobei--ruled-2026-11-10-option-b-applied-rulings--thirty-ninth-round)

### 96. May a part's enum be written as a type? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (b); applied (rulings ▸ Thirty-ninth round) — answered, see [11-answered-questions.md](11-answered-questions.md#96-may-a-parts-enum-be-written-as-a-type-found-2026-11-10-leaf-wjobei--ruled-2026-11-10-option-b-applied-rulings--thirty-ninth-round)

### 97. How does a number a song stores become a part's variant? (found 2026-11-10, leaf `WjOBei`) — ruled 2026-11-10, option (b); applied (rulings ▸ Thirty-ninth round) — answered, see [11-answered-questions.md](11-answered-questions.md#97-how-does-a-number-a-song-stores-become-a-parts-variant-found-2026-11-10-leaf-wjobei--ruled-2026-11-10-option-b-applied-rulings--thirty-ninth-round)

### 106. When can a scene "hold two" actors showing one parted sprite? (found 2026-11-10, review of `1a34a6f`) — ruled — answered, see [11-answered-questions.md](11-answered-questions.md#106-when-can-a-scene-hold-two-actors-showing-one-parted-sprite-found-2026-11-10-review-of-1a34a6f--ruled)

### 107. Which calls make D-VOICES-UNDECLARED? (found 2026-11-10, leaf `5vUXyz`, applying question 75) — ruled 2026-11-10 (rulings ▸ Fortieth round 6); applied — answered, see [11-answered-questions.md](11-answered-questions.md#107-which-calls-make-d-voices-undeclared-found-2026-11-10-leaf-5vuxyz-applying-question-75--ruled-2026-11-10-rulings--fortieth-round-6-applied)

### 108. The interpreter's ownership stop needs a code (found 2026-11-10, leaf `5vUXyz`, applying question 75) — ruled 2026-11-10 (rulings ▸ Fortieth round 8); applied — answered, see [11-answered-questions.md](11-answered-questions.md#108-the-interpreters-ownership-stop-needs-a-code-found-2026-11-10-leaf-5vuxyz-applying-question-75--ruled-2026-11-10-rulings--fortieth-round-8-applied)

### 109. Who reads the `.sfx` text, and how is it spelled? (found 2026-11-10, leaf `5vUXyz`, applying question 77) — ruled 2026-11-10 (rulings ▸ Fortieth round 3); applied — answered, see [11-answered-questions.md](11-answered-questions.md#109-who-reads-the-sfx-text-and-how-is-it-spelled-found-2026-11-10-leaf-5vuxyz-applying-question-77--ruled-2026-11-10-rulings--fortieth-round-3-applied)

### 110. A voice named twice, or two `voices` in one scene (found 2026-11-10, leaf `5vUXyz`, applying question 75) — ruled 2026-11-10 (rulings ▸ Fortieth round 10); applied — answered, see [11-answered-questions.md](11-answered-questions.md#110-a-voice-named-twice-or-two-voices-in-one-scene-found-2026-11-10-leaf-5vuxyz-applying-question-75--ruled-2026-11-10-rulings--fortieth-round-10-applied)

### 113. A frame named `pending` on a sprite with parts (found 2026-11-10, review rv8 of `638f08a`, leaf `yLYYMw`) — ruled 2026-11-10 (rulings ▸ Fortieth round 8); applied — answered, see [11-answered-questions.md](11-answered-questions.md#113-a-frame-named-pending-on-a-sprite-with-parts-found-2026-11-10-review-rv8-of-638f08a-leaf-ylyymw--ruled-2026-11-10-rulings--fortieth-round-8-applied)

### 114. A statement word in an `if` standing as a match arm's body (found 2026-11-10, leaf `LUuocK`'s L3, leaf `yLYYMw`) — ruled 2026-11-10 (rulings ▸ Fortieth round 8); applied — answered, see [11-answered-questions.md](11-answered-questions.md#114-a-statement-word-in-an-if-standing-as-a-match-arms-body-found-2026-11-10-leaf-luuocks-l3-leaf-ylyymw--ruled-2026-11-10-rulings--fortieth-round-8-applied)

### 121. Is a test observable refused outside a test? (found 2026-11-10, leaf `MtMvWz`, applying question 19) — ruled 2026-11-10 (rulings ▸ Fortieth round 7); applied — answered, see [11-answered-questions.md](11-answered-questions.md#121-is-a-test-observable-refused-outside-a-test-found-2026-11-10-leaf-mtmvwz-applying-question-19--ruled-2026-11-10-rulings--fortieth-round-7-applied)

### 122. What shade does a color give on the DMG? (found 2026-11-10, leaf `MtMvWz`, applying question 19) — ruled 2026-11-10 (rulings ▸ Fortieth round 5); applied — answered, see [11-answered-questions.md](11-answered-questions.md#122-what-shade-does-a-color-give-on-the-dmg-found-2026-11-10-leaf-mtmvwz-applying-question-19--ruled-2026-11-10-rulings--fortieth-round-5-applied)

### 123. What does `bg.pal` hold before the first write, and across a scene change? (found 2026-11-10, leaf `MtMvWz`, applying question 19) — ruled 2026-11-10 (rulings ▸ Fortieth round 4); applied — answered, see [11-answered-questions.md](11-answered-questions.md#123-what-does-bgpal-hold-before-the-first-write-and-across-a-scene-change-found-2026-11-10-leaf-mtmvwz-applying-question-19--ruled-2026-11-10-rulings--fortieth-round-4-applied)

### 124. What is `angle_of((0, 0))`? (found 2026-11-10, leaf `MtMvWz`, applying question 19) — ruled 2026-11-10 (rulings ▸ Fortieth round 9); applied — answered, see [11-answered-questions.md](11-answered-questions.md#124-what-is-angle_of0-0-found-2026-11-10-leaf-mtmvwz-applying-question-19--ruled-2026-11-10-rulings--fortieth-round-9-applied)

### 125. May a local hide one of an outer scope? (found 2026-11-10, leaf `pdoED6`, applying rulings ▸ Fortieth round 12) — ruled 2026-11-10 (rulings ▸ Forty-first round 2); applied — answered, see [11-answered-questions.md](11-answered-questions.md#125-may-a-local-hide-one-of-an-outer-scope-found-2026-11-10-leaf-pdoed6-applying-rulings--fortieth-round-12--ruled-2026-11-10-rulings--forty-first-round-2-applied)

### 126. Should a part's enum named alone move to D-TYPE-AS-VALUE? (found 2026-11-10, leaf `pdoED6`, applying rulings ▸ Fortieth round 14) — ruled 2026-11-10 (rulings ▸ Forty-second round 1); applied — answered, see [11-answered-questions.md](11-answered-questions.md#126-should-a-parts-enum-named-alone-move-to-d-type-as-value-found-2026-11-10-leaf-pdoed6-applying-rulings--fortieth-round-14--ruled-2026-11-10-rulings--forty-second-round-1-applied)

### 127. Does `on hit` fire in every tick of an overlap, or once when it begins? (found 2026-11-10, review of `5f747fd`, the help pages) — ruled 2026-11-10 (rulings ▸ Forty-first round 1); applied — answered, see [11-answered-questions.md](11-answered-questions.md#127-does-on-hit-fire-in-every-tick-of-an-overlap-or-once-when-it-begins-found-2026-11-10-review-of-5f747fd-the-help-pages--ruled-2026-11-10-rulings--forty-first-round-1-applied)

### 128. How is the cartridge's save memory written in the `game` header? (found 2026-11-10, leaf `0qr9f8`) — ruled 2026-11-10 (rulings ▸ Forty-second round 2); applied — answered, see [11-answered-questions.md](11-answered-questions.md#128-how-is-the-cartridges-save-memory-written-in-the-game-header-found-2026-11-10-leaf-0qr9f8--ruled-2026-11-10-rulings--forty-second-round-2-applied)

### 129. Is `has_save` a proc? (found 2026-11-10, review of `5f747fd`) — ruled 2026-11-10 (rulings ▸ Forty-second round 3); applied — answered, see [11-answered-questions.md](11-answered-questions.md#129-is-has_save-a-proc-found-2026-11-10-review-of-5f747fd--ruled-2026-11-10-rulings--forty-second-round-3-applied)

### 130. Is an event declared, and how are its values typed? (found 2026-11-10, review of `5f747fd`) — ruled 2026-11-10 (rulings ▸ Forty-first round 3); applied — answered, see [11-answered-questions.md](11-answered-questions.md#130-is-an-event-declared-and-how-are-its-values-typed-found-2026-11-10-review-of-5f747fd--ruled-2026-11-10-rulings--forty-first-round-3-applied)

### 131. What is an actor's `pal`, and what does it do on the DMG? (found 2026-11-10, leaf `0qr9f8`) — held by Ben on 2026-11-10 until the GBC build

03 lists `pal` among an actor's built-in fields and 09 says "sprites take `pal` per actor", but no part gives its type (`palette`? `palette?`, with `none` for the sheet's own?) or says what a DMG build does with it (OBP0 or OBP1, a shade map as `bg.pal` is, or nothing). 09 Revision 17 says only that it "is not changed by this revision". The help pages leave `pal` unexplained. **Recommendation:** decide with the GBC build; until then say in 03 that `pal` is a `palette?` that edition 1 checks and the DMG ignores. **Update (2026-11-13, Seventy-third round, ballot ▸ Already settled, stale or held):** the type is ruled, `palette?`, where `none` means the sprite's own palette (rulings ▸ Sixty-seventh round 4 (4)), and reading it on a kind with no sprite is an error (Sixty-first round 2); what a DMG build does with it stays held for the GBC build.

### 132. What are the signatures of `shown` and `played`? (found 2026-11-10, leaf `0qr9f8`) — held by Ben on 2026-11-10 until the interpreter's test runner is built

07 ▸ `ldh test` names `shown` and `played` as test observables, and D-TEST-ONLY now guards them, but no part gives their arguments or results, and `builtins.rs` gives them no signature. The tests help page leaves them out. **Recommendation:** state them in 07 beside `scroll_x_at` when the interpreter's test runner is built (leaf `7v8RO7`'s successors), since what the harness can observe decides them.

### 133. How does the checker see inside a template hole? (found 2026-11-10, review rv13 L2, leaf `06tGCO`) — ruled 2026-11-10 (rulings ▸ Forty-second round 5); applied — answered, see [11-answered-questions.md](11-answered-questions.md#133-how-does-the-checker-see-inside-a-template-hole-found-2026-11-10-review-rv13-l2-leaf-06tgco--ruled-2026-11-10-rulings--forty-second-round-5-applied)

### 134. Inside an actor, does a bare frame name or a same-named declaration win? (found 2026-11-10, leaf `TffoXe`) — ruled 2026-11-10 (rulings ▸ Forty-second round 4); applied — answered, see [11-answered-questions.md](11-answered-questions.md#134-inside-an-actor-does-a-bare-frame-name-or-a-same-named-declaration-win-found-2026-11-10-leaf-tffoxe--ruled-2026-11-10-rulings--forty-second-round-4-applied)

### 140. Which strings are templates, where does a hole end, and what may a format hold? (found 2026-11-10, leaf `OWfXTx`, building question 133's part (a)) — ruled 2026-11-11 (rulings ▸ Forty-third round 7); applied — answered, see [11-answered-questions.md](11-answered-questions.md#140-which-strings-are-templates-where-does-a-hole-end-and-what-may-a-format-hold-found-2026-11-10-leaf-owfxtx-building-question-133s-part-a--ruled-2026-11-11-rulings--forty-third-round-7-applied)

### 141. Which formats fit which values, and may formats combine? (found 2026-11-10, leaf `OWfXTx`, building question 133's part (b)) — ruled 2026-11-11 (rulings ▸ Forty-third round 8); applied — answered, see [11-answered-questions.md](11-answered-questions.md#141-which-formats-fit-which-values-and-may-formats-combine-found-2026-11-10-leaf-owfxtx-building-question-133s-part-b--ruled-2026-11-11-rulings--forty-third-round-8-applied)

### 147. Is a bare unknown name where a frame is expected D-UNKNOWN-FRAME, and does that code cover animations? (found 2026-11-10, the [checker gap audit](../2026-11-10-checker-gap-audit.md)) — ruled 2026-11-11 (rulings ▸ Forty-third round 1); applied — answered, see [11-answered-questions.md](11-answered-questions.md#147-is-a-bare-unknown-name-where-a-frame-is-expected-d-unknown-frame-and-does-that-code-cover-animations-found-2026-11-10-the-checker-gap-audit--ruled-2026-11-11-rulings--forty-third-round-1-applied)

### 148. What code refuses an unknown palette color, kind, scene or button? (found 2026-11-10, the same audit) — ruled 2026-11-11 (rulings ▸ Forty-third round 2); applied — answered, see [11-answered-questions.md](11-answered-questions.md#148-what-code-refuses-an-unknown-palette-color-kind-scene-or-button-found-2026-11-10-the-same-audit--ruled-2026-11-11-rulings--forty-third-round-2-applied)

### 149. What is `settile`'s signature? (found 2026-11-10, the same audit) — ruled 2026-11-11 (rulings ▸ Forty-third round 3) — answered, see [11-answered-questions.md](11-answered-questions.md#149-what-is-settiles-signature-found-2026-11-10-the-same-audit--ruled-2026-11-11-rulings--forty-third-round-3)

### 150. Does an unknown field's message name the type or the written path? (found 2026-11-10, the same audit) — decided by the integrator 2026-11-10, a two-way door: the type; applied — answered, see [11-answered-questions.md](11-answered-questions.md#150-does-an-unknown-fields-message-name-the-type-or-the-written-path-found-2026-11-10-the-same-audit--decided-by-the-integrator-2026-11-10-a-two-way-door-the-type-applied)

### 151. What does D-TYPE-MISMATCH's remedy say where `as` cannot convert? (found 2026-11-10, leaf `Y4AjbJ`'s notes and the same audit) — decided by the integrator 2026-11-10, a two-way door; applied — answered, see [11-answered-questions.md](11-answered-questions.md#151-what-does-d-type-mismatchs-remedy-say-where-as-cannot-convert-found-2026-11-10-leaf-y4ajbjs-notes-and-the-same-audit--decided-by-the-integrator-2026-11-10-a-two-way-door-applied)

### 152. What type has an unannotated tuple, and is a table's tuple binder typed by its Index? (found 2026-11-10, the same audit) — ruled 2026-11-11 (rulings ▸ Forty-third round 4); applied — answered, see [11-answered-questions.md](11-answered-questions.md#152-what-type-has-an-unannotated-tuple-and-is-a-tables-tuple-binder-typed-by-its-index-found-2026-11-10-the-same-audit--ruled-2026-11-11-rulings--forty-third-round-4-applied)

### 153. Where is D-AMBIGUOUS-NAME reported? (found 2026-11-10, the same audit) — decided by the integrator 2026-11-10, a two-way door: at the use; applied — answered, see [11-answered-questions.md](11-answered-questions.md#153-where-is-d-ambiguous-name-reported-found-2026-11-10-the-same-audit--decided-by-the-integrator-2026-11-10-a-two-way-door-at-the-use-applied)

### 154. May a top-level `let` hold a template whose holes read a `var`? (found 2026-11-10, review rv16) — ruled 2026-11-11 (rulings ▸ Forty-third round 9); applied — answered, see [11-answered-questions.md](11-answered-questions.md#154-may-a-top-level-let-hold-a-template-whose-holes-read-a-var-found-2026-11-10-review-rv16--ruled-2026-11-11-rulings--forty-third-round-9-applied)

### 155. Is a name both declared and brought in by `use std.m { x }` legal? (found 2026-11-10, review rv16) — ruled 2026-11-11 (rulings ▸ Forty-third round 6); applied — answered, see [11-answered-questions.md](11-answered-questions.md#155-is-a-name-both-declared-and-brought-in-by-use-stdm--x--legal-found-2026-11-10-review-rv16--ruled-2026-11-11-rulings--forty-third-round-6-applied)

### 156. What does a task called in a hole of a top-level `let` draw? (found 2026-11-10, leaf `X0eepg`) — ruled 2026-11-11 (rulings ▸ Forty-third round 10); applied — answered, see [11-answered-questions.md](11-answered-questions.md#156-what-does-a-task-called-in-a-hole-of-a-top-level-let-draw-found-2026-11-10-leaf-x0eepg--ruled-2026-11-11-rulings--forty-third-round-10-applied)

### 160. What type does `props_at` return, and what fields has `TileProps`? (found 2026-11-11, leaf `LbZ4Us`) — ruled 2026-11-11 (rulings ▸ Forty-fourth round 2); applied — answered, see [11-answered-questions.md](11-answered-questions.md#160-what-type-does-props_at-return-and-what-fields-has-tileprops-found-2026-11-11-leaf-lbz4us--ruled-2026-11-11-rulings--forty-fourth-round-2-applied)

### 161. What does `center` take, and do `settile` and `center` have a result? (found 2026-11-11, leaf `LbZ4Us`) — ruled 2026-11-11 (rulings ▸ Forty-fourth round 3); applied — answered, see [11-answered-questions.md](11-answered-questions.md#161-what-does-center-take-and-do-settile-and-center-have-a-result-found-2026-11-11-leaf-lbz4us--ruled-2026-11-11-rulings--forty-fourth-round-3-applied)

### 162. What are `held`, `pressed` and `released` as values? (found 2026-11-11, leaf `LbZ4Us`) — ruled 2026-11-11 (rulings ▸ Forty-fourth round 4); applied — answered, see [11-answered-questions.md](11-answered-questions.md#162-what-are-held-pressed-and-released-as-values-found-2026-11-11-leaf-lbz4us--ruled-2026-11-11-rulings--forty-fourth-round-4-applied)

### 163. Does a tileset have members other than its kinds? (found 2026-11-11, leaf `LbZ4Us`) — ruled 2026-11-11 (rulings ▸ Forty-fourth round 5); applied — answered, see [11-answered-questions.md](11-answered-questions.md#163-does-a-tileset-have-members-other-than-its-kinds-found-2026-11-11-leaf-lbz4us--ruled-2026-11-11-rulings--forty-fourth-round-5-applied)

### 170. Is a top-level name declared twice refused? (found 2026-11-11, leaf `va2Fvz`) — ruled 2026-11-11 (rulings ▸ Forty-fourth round 1); applied — answered, see [11-answered-questions.md](11-answered-questions.md#170-is-a-top-level-name-declared-twice-refused-found-2026-11-11-leaf-va2fvz--ruled-2026-11-11-rulings--forty-fourth-round-1-applied)

### 171. With two typings of a cycle of relays, which one do the binders take? (found 2026-11-11, review rv17) — ruled 2026-11-11 (rulings ▸ Forty-fourth round 6); as built — answered, see [11-answered-questions.md](11-answered-questions.md#171-with-two-typings-of-a-cycle-of-relays-which-one-do-the-binders-take-found-2026-11-11-review-rv17--ruled-2026-11-11-rulings--forty-fourth-round-6-as-built)

### 172. Which way does a nested array type read? (found 2026-11-11, review rv18) — ruled 2026-11-11 (rulings ▸ Forty-fifth round 1); applied — answered, see [11-answered-questions.md](11-answered-questions.md#172-which-way-does-a-nested-array-type-read-found-2026-11-11-review-rv18--ruled-2026-11-11-rulings--forty-fifth-round-1-applied)

### 173. What is the typed index of an array of records longer than 256? (found 2026-11-11, review rv18) — ruled 2026-11-11 (rulings ▸ Forty-fifth round 2); applied — answered, see [11-answered-questions.md](11-answered-questions.md#173-what-is-the-typed-index-of-an-array-of-records-longer-than-256-found-2026-11-11-review-rv18--ruled-2026-11-11-rulings--forty-fifth-round-2-applied)

### 174. May a program declare its own `Choice`? (found 2026-11-11, review rv18) — ruled 2026-11-11 (rulings ▸ Forty-fifth round 5); applied — answered, see [11-answered-questions.md](11-answered-questions.md#174-may-a-program-declare-its-own-choice-found-2026-11-11-review-rv18--ruled-2026-11-11-rulings--forty-fifth-round-5-applied)

### 175. Do `min`, `max` and `abs` of typed indexes keep the index type? (found 2026-11-11, review rv18) — ruled 2026-11-11 (rulings ▸ Forty-fifth round 3); as built — answered, see [11-answered-questions.md](11-answered-questions.md#175-do-min-max-and-abs-of-typed-indexes-keep-the-index-type-found-2026-11-11-review-rv18--ruled-2026-11-11-rulings--forty-fifth-round-3-as-built)

### 176. Has a scene's or an actor's field array of records a typed index? (found 2026-11-11, review rv18) — ruled 2026-11-11 (rulings ▸ Forty-fifth round 4); as built — answered, see [11-answered-questions.md](11-answered-questions.md#176-has-a-scenes-or-an-actors-field-array-of-records-a-typed-index-found-2026-11-11-review-rv18--ruled-2026-11-11-rulings--forty-fifth-round-4-as-built)

### 180. Is a call that has no result refused as a value? (found 2026-11-11, leaf `Jo0dxB`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#180-is-a-call-that-has-no-result-refused-as-a-value-found-2026-11-11-leaf-jo0dxb--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 181. May a program declare its own `Dir` or `TileProps`? (found 2026-11-11, leaf `Jo0dxB`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#181-may-a-program-declare-its-own-dir-or-tileprops-found-2026-11-11-leaf-jo0dxb--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 190. Are a sprite's frames and its animations one type, and what type has an actor's `anim`? (found 2026-11-11, leaf `hMtGeg`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#190-are-a-sprites-frames-and-its-animations-one-type-and-what-type-has-an-actors-anim-found-2026-11-11-leaf-hmtgeg--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 191. What is a `play`, `music` or `on hit` name declared as another kind? (found 2026-11-11, leaf `hMtGeg`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#191-what-is-a-play-music-or-on-hit-name-declared-as-another-kind-found-2026-11-11-leaf-hmtgeg--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 192. Which names may a palette color be? (found 2026-11-11, leaf `hMtGeg`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#192-which-names-may-a-palette-color-be-found-2026-11-11-leaf-hmtgeg--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 193. Is a sprite's `frames` as long as its frame list, for a constant index? (found 2026-11-11, leaf `hMtGeg`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#193-is-a-sprites-frames-as-long-as-its-frame-list-for-a-constant-index-found-2026-11-11-leaf-hmtgeg--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 200. Does a literal-only local promote on a negative or wider initializer, or a negative literal assigned? (found 2026-11-11, leaf `Migi0K`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#200-does-a-literal-only-local-promote-on-a-negative-or-wider-initializer-or-a-negative-literal-assigned-found-2026-11-11-leaf-migi0k--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 201. Does a use of a literal-only local promote it, or only an assignment? (found 2026-11-11, leaf `Migi0K`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#201-does-a-use-of-a-literal-only-local-promote-it-or-only-an-assignment-found-2026-11-11-leaf-migi0k--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 202. Does a fixed-point literal assigned to an integer literal local promote it to `fx`? (found 2026-11-11, leaf `Migi0K`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#202-does-a-fixed-point-literal-assigned-to-an-integer-literal-local-promote-it-to-fx-found-2026-11-11-leaf-migi0k--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 203. What type has a range's binder, and a pair binder's index over a table, a pool or a byte array? (found 2026-11-11, leaf `Migi0K`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#203-what-type-has-a-ranges-binder-and-a-pair-binders-index-over-a-table-a-pool-or-a-byte-array-found-2026-11-11-leaf-migi0k--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 204. Does an operand give a tuple its type? (found 2026-11-11, leaf `Migi0K`) — ruled 2026-11-11 (rulings ▸ Forty-sixth round); applied — answered, see [11-answered-questions.md](11-answered-questions.md#204-does-an-operand-give-a-tuple-its-type-found-2026-11-11-leaf-migi0k--ruled-2026-11-11-rulings--forty-sixth-round-applied)

### 210. Does passing a literal-only local as `&x` promote it? (found 2026-11-11, leaf `nEpixS`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 1): option (a); applied by leaf `pwSnlo` (03 ▸ Revision 65) — answered, see [11-answered-questions.md](11-answered-questions.md#210-does-passing-a-literal-only-local-as-x-promote-it-found-2026-11-11-leaf-nepixs--ruled-2026-11-11-rulings--forty-eighth-round-1-option-a-applied-by-leaf-pwsnlo-03--revision-65)

### 211. Must the uses before a literal-only local's first typed assignment see its promoted type? (found 2026-11-11, leaf `nEpixS`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 19); applied by leaf `pwSnlo` (03 ▸ Revision 64, 08 ▸ Revision 64) — answered, see [11-answered-questions.md](11-answered-questions.md#211-must-the-uses-before-a-literal-only-locals-first-typed-assignment-see-its-promoted-type-found-2026-11-11-leaf-nepixs--ruled-2026-11-11-rulings--forty-eighth-round-19-applied-by-leaf-pwsnlo-03--revision-64-08--revision-64)

### 212. What type has a pair binder's index over an array of other elements than bytes or records? (found 2026-11-11, leaf `nEpixS`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 20 and 25); applied by leaf `pwSnlo` (03 ▸ Revision 66, 08 ▸ Revision 65) — answered, see [11-answered-questions.md](11-answered-questions.md#212-what-type-has-a-pair-binders-index-over-an-array-of-other-elements-than-bytes-or-records-found-2026-11-11-leaf-nepixs--ruled-2026-11-11-rulings--forty-eighth-round-20-and-25-applied-by-leaf-pwsnlo-03--revision-66-08--revision-65)

### 213. Is a fixed-point value in an integer place a mismatch? (found 2026-11-11, leaf `nEpixS`) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 12): an error, with a fix; not yet applied — answered, see [11-answered-questions.md](11-answered-questions.md#213-is-a-fixed-point-value-in-an-integer-place-a-mismatch-found-2026-11-11-leaf-nepixs--ruled-2026-11-11-rulings--forty-seventh-round-12-an-error-with-a-fix-not-yet-applied)

### 214. Is `t.Row` a type, so a pair binder over a table can be one? (found 2026-11-11, leaf `nEpixS`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 21): option (a); applied by leaf `pwSnlo` (03 ▸ Revision 67) — answered, see [11-answered-questions.md](11-answered-questions.md#214-is-trow-a-type-so-a-pair-binder-over-a-table-can-be-one-found-2026-11-11-leaf-nepixs--ruled-2026-11-11-rulings--forty-eighth-round-21-option-a-applied-by-leaf-pwsnlo-03--revision-67)

### 215. Does a tuple on the left of an operator take the right operand's type, and what type has `v2` arithmetic? (found 2026-11-11, leaf `nEpixS`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 2): option (a); applied by leaf `pwSnlo` (03 ▸ Revision 68, 04 ▸ Revision 47) — answered, see [11-answered-questions.md](11-answered-questions.md#215-does-a-tuple-on-the-left-of-an-operator-take-the-right-operands-type-and-what-type-has-v2-arithmetic-found-2026-11-11-leaf-nepixs--ruled-2026-11-11-rulings--forty-eighth-round-2-option-a-applied-by-leaf-pwsnlo-03--revision-68-04--revision-47)

### 216. Is a destructured tuple of other components D-ANNOTATION-NEEDED? (found 2026-11-11, leaf `nEpixS`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 3): option (b); applied by leaf `pwSnlo` (03 ▸ Revision 69, 08 ▸ Revision 66) — answered, see [11-answered-questions.md](11-answered-questions.md#216-is-a-destructured-tuple-of-other-components-d-annotation-needed-found-2026-11-11-leaf-nepixs--ruled-2026-11-11-rulings--forty-eighth-round-3-option-b-applied-by-leaf-pwsnlo-03--revision-69-08--revision-66)

### 302. Is a vector with a scalar typed by 04 §6's row now? (found 2026-11-11, leaf `pwSnlo`, building rulings ▸ Forty-eighth round 2) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 21) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#302-is-a-vector-with-a-scalar-typed-by-04-6s-row-now-found-2026-11-11-leaf-pwsnlo-building-rulings--forty-eighth-round-2--ruled-2026-11-11-rulings--forty-ninth-round-21--applied-2026-11-11-leaf-rzosi3)

### 220. Is `tile_at` typed through a handle whose maps share one tileset, and which handles are followed? (found 2026-11-11, leaf `6rUrBq`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 4); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#220-is-tile_at-typed-through-a-handle-whose-maps-share-one-tileset-and-which-handles-are-followed-found-2026-11-11-leaf-6rurbq--ruled-2026-11-11-rulings--forty-eighth-round-4-see-the-ruling-for-what-is-applied)

### 221. Which templates are stored, and which holes have no address? (found 2026-11-11, leaf `6rUrBq`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 5); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#221-which-templates-are-stored-and-which-holes-have-no-address-found-2026-11-11-leaf-6rurbq--ruled-2026-11-11-rulings--forty-eighth-round-5-see-the-ruling-for-what-is-applied)

### 222. Is a scene's field named from a proc an actor calls, or from another scene, D-SCENE-NOT-CURRENT? (found 2026-11-11, leaf `6rUrBq`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 6); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#222-is-a-scenes-field-named-from-a-proc-an-actor-calls-or-from-another-scene-d-scene-not-current-found-2026-11-11-leaf-6rurbq--ruled-2026-11-11-rulings--forty-eighth-round-6-see-the-ruling-for-what-is-applied)

### 223. Which flows narrow a `Kind?`, and does narrowing end at a wait? (found 2026-11-11, leaf `6rUrBq`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 7); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#223-which-flows-narrow-a-kind-and-does-narrowing-end-at-a-wait-found-2026-11-11-leaf-6rurbq--ruled-2026-11-11-rulings--forty-eighth-round-7-see-the-ruling-for-what-is-applied)

### 230. What type has a literal-only local assigned its own arithmetic, `k = k - 1`? (found 2026-11-11, review rv20 F4) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 4): option (a); applied by leaf `q7cxbM` (03 ▸ Revision 61, 08 ▸ Revision 60) — answered, see [11-answered-questions.md](11-answered-questions.md#230-what-type-has-a-literal-only-local-assigned-its-own-arithmetic-k--k---1-found-2026-11-11-review-rv20-f4--ruled-2026-11-11-rulings--forty-seventh-round-4-option-a-applied-by-leaf-q7cxbm-03--revision-61-08--revision-60)

### 231. Does a call with no result inside an expression draw D-PROC-IN-EXPRESSION beside D-NO-RESULT? (found 2026-11-11, review rv20 F2) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 1): D-NO-RESULT alone; applied by leaf `MhSE3w` (08 ▸ Revision 59) — answered, see [11-answered-questions.md](11-answered-questions.md#231-does-a-call-with-no-result-inside-an-expression-draw-d-proc-in-expression-beside-d-no-result-found-2026-11-11-review-rv20-f2--ruled-2026-11-11-rulings--forty-seventh-round-1-d-no-result-alone-applied-by-leaf-mhse3w-08--revision-59)

### 232. What does a declared name used as a palette color report? (found 2026-11-11, review rv20 F6) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 3): D-TYPE-MISMATCH; applied by leaf `MhSE3w` (08 ▸ Revision 59) — answered, see [11-answered-questions.md](11-answered-questions.md#232-what-does-a-declared-name-used-as-a-palette-color-report-found-2026-11-11-review-rv20-f6--ruled-2026-11-11-rulings--forty-seventh-round-3-d-type-mismatch-applied-by-leaf-mhse3w-08--revision-59)

### 233. Do uses of a refused built-in type's name report? (found 2026-11-11, review rv20 Q1) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 2): they go quiet; applied by leaf `MhSE3w` (08 ▸ Revision 59) — answered, see [11-answered-questions.md](11-answered-questions.md#233-do-uses-of-a-refused-built-in-types-name-report-found-2026-11-11-review-rv20-q1--ruled-2026-11-11-rulings--forty-seventh-round-2-they-go-quiet-applied-by-leaf-mhse3w-08--revision-59)

### 234. Are unit 6's diagnostics reported at every use, or once per cause? (found 2026-11-11, review rv21) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 5): the recommendation; applied by leaf `UdWh4z` (03 ▸ Revision 62, 08 ▸ Revision 61) — answered, see [11-answered-questions.md](11-answered-questions.md#234-are-unit-6s-diagnostics-reported-at-every-use-or-once-per-cause-found-2026-11-11-review-rv21--ruled-2026-11-11-rulings--forty-seventh-round-5-the-recommendation-applied-by-leaf-udwh4z-03--revision-62-08--revision-61)

### 235. What does D-TEMPLATE-HOLE-NOT-ADDRESSABLE's remedy say for a top-level or field-default template? (found 2026-11-11, review rv21 F8) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 6): option (a); applied by leaf `UdWh4z` (08 ▸ Revision 61) — answered, see [11-answered-questions.md](11-answered-questions.md#235-what-does-d-template-hole-not-addressables-remedy-say-for-a-top-level-or-field-default-template-found-2026-11-11-review-rv21-f8--ruled-2026-11-11-rulings--forty-seventh-round-6-option-a-applied-by-leaf-udwh4z-08--revision-61)

### 236. What does D-OPTIONAL-UNCHECKED's remedy say for a parameter or a declared optional? (found 2026-11-11, review rv21 F8) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 7): option (a); applied by leaf `UdWh4z` (08 ▸ Revision 61) — answered, see [11-answered-questions.md](11-answered-questions.md#236-what-does-d-optional-uncheckeds-remedy-say-for-a-parameter-or-a-declared-optional-found-2026-11-11-review-rv21-f8--ruled-2026-11-11-rulings--forty-seventh-round-7-option-a-applied-by-leaf-udwh4z-08--revision-61)

### 237. Does the guard take the short form too, `let b else { return }`? (found 2026-11-11, rulings ▸ Forty-seventh round 8) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 9): the chain, and a `guard` statement; grammar and parser applied (02 Revision 32), applied in the checker (03 Revision 72, 08 Revision 69), interpreter not yet (leaf `VFAGKn`) — answered, see [11-answered-questions.md](11-answered-questions.md#237-does-the-guard-take-the-short-form-too-let-b-else--return--found-2026-11-11-rulings--forty-seventh-round-8--ruled-2026-11-11-rulings--forty-seventh-round-9-the-chain-and-a-guard-statement-grammar-and-parser-applied-02-revision-32-applied-in-the-checker-03-revision-72-08-revision-69-interpreter-not-yet-leaf-vfagkn)

### 238. May a stored template's hole be any pure expression over state that outlives it? (found 2026-11-11, Ben's question on question 235) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 8); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#238-may-a-stored-templates-hole-be-any-pure-expression-over-state-that-outlives-it-found-2026-11-11-bens-question-on-question-235--ruled-2026-11-11-rulings--forty-eighth-round-8-see-the-ruling-for-what-is-applied)

### 240. Does a `wait release` entered by an `emit` wait for a later tick's release, as `wait press` does? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 9); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#240-does-a-wait-release-entered-by-an-emit-wait-for-a-later-ticks-release-as-wait-press-does-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-9-see-the-ruling-for-what-is-applied)

### 241. Does a `when c` handler that is waiting keep tracking its condition's edge? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 10); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#241-does-a-when-c-handler-that-is-waiting-keep-tracking-its-conditions-edge-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-10-see-the-ruling-for-what-is-applied)

### 242. When does the `finally` of a trail that stops itself with `goto` or its own `kill` run? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 11); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#242-when-does-the-finally-of-a-trail-that-stops-itself-with-goto-or-its-own-kill-run-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-11-see-the-ruling-for-what-is-applied)

### 243. Are a killed actor's trails aborted with their `finally` bodies, and in what order do aborted trails run them? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 12); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#243-are-a-killed-actors-trails-aborted-with-their-finally-bodies-and-in-what-order-do-aborted-trails-run-them-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-12-see-the-ruling-for-what-is-applied)

### 244. When does `every N` first fire for an actor, and does a frozen one count down? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 13); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#244-when-does-every-n-first-fire-for-an-actor-and-does-a-frozen-one-count-down-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-13-see-the-ruling-for-what-is-applied)

### 245. Does a slot's generation survive a scene change? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 14); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#245-does-a-slots-generation-survive-a-scene-change-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-14-see-the-ruling-for-what-is-applied)

### 246. What does the trace's `at` name a resume point by? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 15); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#246-what-does-the-traces-at-name-a-resume-point-by-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-15-see-the-ruling-for-what-is-applied)

### 247. How does the trace hold an actor-reference field or an array? (found 2026-11-11, leaf `7v8RO7`) — ruled 2026-11-11 (rulings ▸ Forty-eighth round 16); see the ruling for what is applied — answered, see [11-answered-questions.md](11-answered-questions.md#247-how-does-the-trace-hold-an-actor-reference-field-or-an-array-found-2026-11-11-leaf-7v8ro7--ruled-2026-11-11-rulings--forty-eighth-round-16-see-the-ruling-for-what-is-applied)

### 239. Do `if` and the guard take a chain of clauses, and how is the guard spelled? (found 2026-11-11, Ben, on rulings ▸ Forty-seventh round 8) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 9): the chain, and a `guard` statement; grammar and parser applied (02 Revision 32), applied in the checker (03 Revision 72, 08 Revision 69), interpreter not yet (leaf `VFAGKn`) — answered, see [11-answered-questions.md](11-answered-questions.md#239-do-if-and-the-guard-take-a-chain-of-clauses-and-how-is-the-guard-spelled-found-2026-11-11-ben-on-rulings--forty-seventh-round-8--ruled-2026-11-11-rulings--forty-seventh-round-9-the-chain-and-a-guard-statement-grammar-and-parser-applied-02-revision-32-applied-in-the-checker-03-revision-72-08-revision-69-interpreter-not-yet-leaf-vfagkn)

### 248. Does the language want a general `defer`? (found 2026-11-11, Ben, on rulings ▸ Forty-seventh round 10) — ruled 2026-11-11 (rulings ▸ Forty-seventh round 11): option (a), `finally` on any block; not yet applied — answered, see [11-answered-questions.md](11-answered-questions.md#248-does-the-language-want-a-general-defer-found-2026-11-11-ben-on-rulings--forty-seventh-round-10--ruled-2026-11-11-rulings--forty-seventh-round-11-option-a-finally-on-any-block-not-yet-applied)

### 270. Is `%` on fixed point an error, and under which code? (found 2026-11-11, leaf `BrXUtN`) — built provisionally as (a) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 3) — answered, see [11-answered-questions.md](11-answered-questions.md#270-is--on-fixed-point-an-error-and-under-which-code-found-2026-11-11-leaf-brxutn--built-provisionally-as-a--ruled-2026-11-11-rulings--forty-ninth-round-3)

### 271. Does D-SHADOWS-BUILTIN cover a record's or a protocol's field? (found 2026-11-11, leaf `QOglyj`) — built as (a) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 4) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#271-does-d-shadows-builtin-cover-a-records-or-a-protocols-field-found-2026-11-11-leaf-qoglyj--built-as-a--ruled-2026-11-11-rulings--forty-ninth-round-4--applied-2026-11-11-leaf-rzosi3)

### 272. How is an `inout` argument the callee only reads reported, and how is an actor argument checked against the callee's facts? (found 2026-11-11, leaf `FsvTEA`) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 5 and 6) — answered, see [11-answered-questions.md](11-answered-questions.md#272-how-is-an-inout-argument-the-callee-only-reads-reported-and-how-is-an-actor-argument-checked-against-the-callees-facts-found-2026-11-11-leaf-fsvtea--ruled-2026-11-11-rulings--forty-ninth-round-5-and-6)

### 260. Does `while` take a chain of clauses, or `while let`? (found 2026-11-11, leaf `VFAGKn`, building rulings ▸ Forty-seventh round 9) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 2) — answered, see [11-answered-questions.md](11-answered-questions.md#260-does-while-take-a-chain-of-clauses-or-while-let-found-2026-11-11-leaf-vfagkn-building-rulings--forty-seventh-round-9--ruled-2026-11-11-rulings--forty-ninth-round-2)

### 280. Does `b.alive` narrow `b`? (found 2026-11-11, leaf `U2NIKF`) — built provisionally as (a) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 7) — answered, see [11-answered-questions.md](11-answered-questions.md#280-does-balive-narrow-b-found-2026-11-11-leaf-u2nikf--built-provisionally-as-a--ruled-2026-11-11-rulings--forty-ninth-round-7)

### 281. Is `kill self` an exit for flow typing? (found 2026-11-11, leaf `U2NIKF`) — built provisionally as (b) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 8) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#281-is-kill-self-an-exit-for-flow-typing-found-2026-11-11-leaf-u2nikf--built-provisionally-as-b--ruled-2026-11-11-rulings--forty-ninth-round-8--applied-2026-11-11-leaf-rzosi3)

### 282. Does a wait end the narrowing of a kind nothing kills? (found 2026-11-11, leaf `U2NIKF`) — built as (a) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 9) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#282-does-a-wait-end-the-narrowing-of-a-kind-nothing-kills-found-2026-11-11-leaf-u2nikf--built-as-a--ruled-2026-11-11-rulings--forty-ninth-round-9--applied-2026-11-11-leaf-rzosi3)

### 283. Does a handler's `when target != none` narrow a field in its body? (found 2026-11-11, leaf `U2NIKF`) — built as (a) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 10) — answered, see [11-answered-questions.md](11-answered-questions.md#283-does-a-handlers-when-target--none-narrow-a-field-in-its-body-found-2026-11-11-leaf-u2nikf--built-as-a--ruled-2026-11-11-rulings--forty-ninth-round-10)

### 284. Does `b == c` with `c` narrowed narrow `b`? (found 2026-11-11, leaf `U2NIKF`) — built as no — ruled 2026-11-11 (rulings ▸ Forty-ninth round 11) — answered, see [11-answered-questions.md](11-answered-questions.md#284-does-b--c-with-c-narrowed-narrow-b-found-2026-11-11-leaf-u2nikf--built-as-no--ruled-2026-11-11-rulings--forty-ninth-round-11)

### 285. What survives a `par`? (found 2026-11-11, leaf `U2NIKF`) — built conservatively — ruled 2026-11-11 (rulings ▸ Forty-ninth round 12) — answered, see [11-answered-questions.md](11-answered-questions.md#285-what-survives-a-par-found-2026-11-11-leaf-u2nikf--built-conservatively--ruled-2026-11-11-rulings--forty-ninth-round-12)

### 286. Does an assignment of a narrowed optional in a loop's body end the narrowing at the loop's top? (found 2026-11-11, leaf `U2NIKF`) — built as yes — ruled 2026-11-11 (rulings ▸ Forty-ninth round 13) — answered, see [11-answered-questions.md](11-answered-questions.md#286-does-an-assignment-of-a-narrowed-optional-in-a-loops-body-end-the-narrowing-at-the-loops-top-found-2026-11-11-leaf-u2nikf--built-as-yes--ruled-2026-11-11-rulings--forty-ninth-round-13)

### 290. With an `emit`, is the first issuer of `suspend others` the first in walk order or the first in time? (found 2026-11-11, leaf `B1jbog`) — built as first in time — ruled 2026-11-11 (rulings ▸ Forty-ninth round 14) — answered, see [11-answered-questions.md](11-answered-questions.md#290-with-an-emit-is-the-first-issuer-of-suspend-others-the-first-in-walk-order-or-the-first-in-time-found-2026-11-11-leaf-b1jbog--built-as-first-in-time--ruled-2026-11-11-rulings--forty-ninth-round-14)

### 291. What is a scalar before a vector under `/` or `-`? (found 2026-11-11, review rv22 M13, leaf `B1jbog`) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 15) — answered, see [11-answered-questions.md](11-answered-questions.md#291-what-is-a-scalar-before-a-vector-under--or---found-2026-11-11-review-rv22-m13-leaf-b1jbog--ruled-2026-11-11-rulings--forty-ninth-round-15)

### 292. At its own depth limit, ldh-check leaves the innermost name unresolved and reports nothing (found 2026-11-11, leaf `B1jbog`) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 16) — answered, see [11-answered-questions.md](11-answered-questions.md#292-at-its-own-depth-limit-ldh-check-leaves-the-innermost-name-unresolved-and-reports-nothing-found-2026-11-11-leaf-b1jbog--ruled-2026-11-11-rulings--forty-ninth-round-16)

### 293. Should ldh-check bound fn-call chains and race nesting? (found 2026-11-11, leaf `B1jbog`) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 17) — answered, see [11-answered-questions.md](11-answered-questions.md#293-should-ldh-check-bound-fn-call-chains-and-race-nesting-found-2026-11-11-leaf-b1jbog--ruled-2026-11-11-rulings--forty-ninth-round-17)

### 294. Should `emit` nesting count against the interpreter's depth guard? (found 2026-11-11, leaf `B1jbog`) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 18) — answered, see [11-answered-questions.md](11-answered-questions.md#294-should-emit-nesting-count-against-the-interpreters-depth-guard-found-2026-11-11-leaf-b1jbog--ruled-2026-11-11-rulings--forty-ninth-round-18)

### 300. How is a `match` on a table's row written and judged? (found 2026-11-11, leaf `pwSnlo`, building rulings ▸ Forty-eighth round 21) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 19) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#300-how-is-a-match-on-a-tables-row-written-and-judged-found-2026-11-11-leaf-pwsnlo-building-rulings--forty-eighth-round-21--ruled-2026-11-11-rulings--forty-ninth-round-19--applied-2026-11-11-leaf-rzosi3)

### 301. Where its record is expected, does a row stand for its row? (found 2026-11-11, leaf `pwSnlo`, building rulings ▸ Forty-eighth round 21) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 20): option (a), as built — answered, see [11-answered-questions.md](11-answered-questions.md#301-where-its-record-is-expected-does-a-row-stand-for-its-row-found-2026-11-11-leaf-pwsnlo-building-rulings--forty-eighth-round-21--ruled-2026-11-11-rulings--forty-ninth-round-20-option-a-as-built)

### 310. Should D-NEVER-NONE offer a fix? (found 2026-11-11, leaf `VFAGKn`, building rulings ▸ Forty-eighth round 26) — built as no fix — ruled 2026-11-11 (rulings ▸ Forty-ninth round 22) — answered, see [11-answered-questions.md](11-answered-questions.md#310-should-d-never-none-offer-a-fix-found-2026-11-11-leaf-vfagkn-building-rulings--forty-eighth-round-26--built-as-no-fix--ruled-2026-11-11-rulings--forty-ninth-round-22)

### 311. Is a `match` with a `none =>` arm on a value known to exist D-NEVER-NONE? (found 2026-11-11, leaf `VFAGKn`) — built as not judged — ruled 2026-11-11 (rulings ▸ Forty-ninth round 23) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#311-is-a-match-with-a-none--arm-on-a-value-known-to-exist-d-never-none-found-2026-11-11-leaf-vfagkn--built-as-not-judged--ruled-2026-11-11-rulings--forty-ninth-round-23--applied-2026-11-11-leaf-rzosi3)

### 312. May `let b` unwrap a field or a top-level `var`? (found 2026-11-11, leaf `VFAGKn`, building rulings ▸ Forty-seventh round 8) — built as refused (D-UNWRAP-NOT-LOCAL) — ruled 2026-11-11 (rulings ▸ Forty-ninth round 24) — answered, see [11-answered-questions.md](11-answered-questions.md#312-may-let-b-unwrap-a-field-or-a-top-level-var-found-2026-11-11-leaf-vfagkn-building-rulings--forty-seventh-round-8--built-as-refused-d-unwrap-not-local--ruled-2026-11-11-rulings--forty-ninth-round-24)

### 313. Is the unwrapped `b` of `if let b` the reference type or the optional narrowed? (found 2026-11-11, leaf `VFAGKn`) — built as the optional narrowed — ruled 2026-11-11 (rulings ▸ Forty-ninth round 26) — answered, see [11-answered-questions.md](11-answered-questions.md#313-is-the-unwrapped-b-of-if-let-b-the-reference-type-or-the-optional-narrowed-found-2026-11-11-leaf-vfagkn--built-as-the-optional-narrowed--ruled-2026-11-11-rulings--forty-ninth-round-26)

### 340. Should the language state a numeric bound on `emit` nesting? (found 2026-11-11, leaf `1RMWGH`, building ruling 2's compile-time depth bound) — ruled 2026-11-11 (rulings ▸ Fiftieth round 7) — answered, see [11-answered-questions.md](11-answered-questions.md#340-should-the-language-state-a-numeric-bound-on-emit-nesting-found-2026-11-11-leaf-1rmwgh-building-ruling-2s-compile-time-depth-bound--ruled-2026-11-11-rulings--fiftieth-round-7)

### 341. Is D-NESTING-TOO-DEEP the right code for ldh-check's own depth limit? (found 2026-11-11, leaf `1RMWGH`, building rulings ▸ Forty-ninth round 16) — built as D-NESTING-TOO-DEEP — ruled 2026-11-11 (rulings ▸ Fiftieth round 7) — answered, see [11-answered-questions.md](11-answered-questions.md#341-is-d-nesting-too-deep-the-right-code-for-ldh-checks-own-depth-limit-found-2026-11-11-leaf-1rmwgh-building-rulings--forty-ninth-round-16--built-as-d-nesting-too-deep--ruled-2026-11-11-rulings--fiftieth-round-7)

### 342. Which types may count a `wait N`? (found 2026-11-11, leaf `1RMWGH`) — built as unsigned integers only — ruled 2026-11-11 (rulings ▸ Fiftieth round 7) — answered, see [11-answered-questions.md](11-answered-questions.md#342-which-types-may-count-a-wait-n-found-2026-11-11-leaf-1rmwgh--built-as-unsigned-integers-only--ruled-2026-11-11-rulings--fiftieth-round-7)

### 343. Should literal shifts past 64 bits and literal division by zero be refused? (found 2026-11-11, leaf `1RMWGH`) — ruled 2026-11-11 (rulings ▸ Fiftieth round 8 and 9; the run-time shift rule and the `% -1` fold applied 2026-11-11, the compile errors applied 2026-11-11 by leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#343-should-literal-shifts-past-64-bits-and-literal-division-by-zero-be-refused-found-2026-11-11-leaf-1rmwgh--ruled-2026-11-11-rulings--fiftieth-round-8-and-9-the-run-time-shift-rule-and-the---1-fold-applied-2026-11-11-the-compile-errors-applied-2026-11-11-by-leaf-rzosi3)

### 320. Does a trail stop when its own slot is killed mid-turn by a handler its `emit` entered? (found 2026-11-11, review rv25 S1, leaf `eSKQC0`) — built provisionally as (b) — ruled 2026-11-11 (rulings ▸ Fiftieth round 1) — answered, see [11-answered-questions.md](11-answered-questions.md#320-does-a-trail-stop-when-its-own-slot-is-killed-mid-turn-by-a-handler-its-emit-entered-found-2026-11-11-review-rv25-s1-leaf-eskqc0--built-provisionally-as-b--ruled-2026-11-11-rulings--fiftieth-round-1)

### 321. What does a run-time `wait n` do when `n` is 0? (found 2026-11-11, review rv25 S2, leaf `eSKQC0`) — built as (a) — ruled 2026-11-11 (rulings ▸ Fiftieth round 2) — applied 2026-11-11 — answered, see [11-answered-questions.md](11-answered-questions.md#321-what-does-a-run-time-wait-n-do-when-n-is-0-found-2026-11-11-review-rv25-s2-leaf-eskqc0--built-as-a--ruled-2026-11-11-rulings--fiftieth-round-2--applied-2026-11-11)

### 322. Is an `every N` firing lost to a freeze that starts after phase 2 dropped or delayed? (found 2026-11-11, review rv25 S3, leaf `eSKQC0`) — built as dropped — ruled 2026-11-11 (rulings ▸ Fiftieth round 3) — applied 2026-11-11 — answered, see [11-answered-questions.md](11-answered-questions.md#322-is-an-every-n-firing-lost-to-a-freeze-that-starts-after-phase-2-dropped-or-delayed-found-2026-11-11-review-rv25-s3-leaf-eskqc0--built-as-dropped--ruled-2026-11-11-rulings--fiftieth-round-3--applied-2026-11-11)

### 323. How does a trace path name an actor when one kind has both a pool and a single slot? (found 2026-11-11, review rv25 S5, leaf `eSKQC0`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 10: (b)) — answered, see [11-answered-questions.md](11-answered-questions.md#323-how-does-a-trace-path-name-an-actor-when-one-kind-has-both-a-pool-and-a-single-slot-found-2026-11-11-review-rv25-s5-leaf-eskqc0--ruled-2026-11-13-rulings--seventy-third-round-10-b)

### 324. Is the per-tick step budget right, and at what figure? (found 2026-11-11, review rv25 F7, leaf `eSKQC0`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 9: (a), later (c)) — answered, see [11-answered-questions.md](11-answered-questions.md#324-is-the-per-tick-step-budget-right-and-at-what-figure-found-2026-11-11-review-rv25-f7-leaf-eskqc0--ruled-2026-11-13-rulings--seventy-third-round-9-a-later-c)

### 325. When does an actor spawned by a scene's field default go live? (found 2026-11-11, leaf `eSKQC0`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 3: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#325-when-does-an-actor-spawned-by-a-scenes-field-default-go-live-found-2026-11-11-leaf-eskqc0--ruled-2026-11-13-rulings--seventy-third-round-3-a)

### 330. Does `var r = foes.SLIME`, with no type written, hold a row or a copy of the record? (found 2026-11-11, review rv26 F9, leaf `mPaBV2`) — built as a row, provisionally, for Ben — ruled 2026-11-11 (rulings ▸ Fiftieth round 4) — answered, see [11-answered-questions.md](11-answered-questions.md#330-does-var-r--foesslime-with-no-type-written-hold-a-row-or-a-copy-of-the-record-found-2026-11-11-review-rv26-f9-leaf-mpabv2--built-as-a-row-provisionally-for-ben--ruled-2026-11-11-rulings--fiftieth-round-4)

### 331. Does a row variable, not only a row name, stand for its record where the record is expected? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — built as yes — ruled 2026-11-11 (rulings ▸ Fiftieth round 6, the integrator's decision) — answered, see [11-answered-questions.md](11-answered-questions.md#331-does-a-row-variable-not-only-a-row-name-stand-for-its-record-where-the-record-is-expected-found-2026-11-11-review-rv26-suspected-leaf-mpabv2--built-as-yes--ruled-2026-11-11-rulings--fiftieth-round-6-the-integrators-decision)

### 332. May a table or an array be indexed by another table's row or another array's index? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — built as D-TYPE-MISMATCH — ruled 2026-11-11 (rulings ▸ Fiftieth round 5) — answered, see [11-answered-questions.md](11-answered-questions.md#332-may-a-table-or-an-array-be-indexed-by-another-tables-row-or-another-arrays-index-found-2026-11-11-review-rv26-suspected-leaf-mpabv2--built-as-d-type-mismatch--ruled-2026-11-11-rulings--fiftieth-round-5)

### 333. Is a row compared with an integer literal refused? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — not built — ruled 2026-11-11 (rulings ▸ Fiftieth round 5) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#333-is-a-row-compared-with-an-integer-literal-refused-found-2026-11-11-review-rv26-suspected-leaf-mpabv2--not-built--ruled-2026-11-11-rulings--fiftieth-round-5--applied-2026-11-11-leaf-rzosi3)

### 334. May an emit after a `for` or `repeat n` whose body waits nest in the event that entered it? (found 2026-11-11, review rv26 F1, leaf `mPaBV2`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 14: (a), later (b)) — answered, see [11-answered-questions.md](11-answered-questions.md#334-may-an-emit-after-a-for-or-repeat-n-whose-body-waits-nest-in-the-event-that-entered-it-found-2026-11-11-review-rv26-f1-leaf-mpabv2--ruled-2026-11-13-rulings--seventy-third-round-14-a-later-b)

### 335. What is a tuple added to a number, or to another tuple, with no expected type? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — settled 2026-11-13 (already settled; part 12 ▸ Sugar and ▸ Typing, rulings ▸ Fifty-fifth round 3) — answered, see [11-answered-questions.md](11-answered-questions.md#335-what-is-a-tuple-added-to-a-number-or-to-another-tuple-with-no-expected-type-found-2026-11-11-review-rv26-suspected-leaf-mpabv2--settled-2026-11-13-already-settled-part-12--sugar-and--typing-rulings--fifty-fifth-round-3)

### 350. What does a proc's `suspend others` do when it must wait to issue? (found 2026-11-11, review rv27 suspected, leaf `cLnmx7`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 8: (b)) — answered, see [11-answered-questions.md](11-answered-questions.md#350-what-does-a-procs-suspend-others-do-when-it-must-wait-to-issue-found-2026-11-11-review-rv27-suspected-leaf-clnmx7--ruled-2026-11-13-rulings--seventy-third-round-8-b)

### 351. When is a constant's fault reported? (found 2026-11-11, review rv27 F2, leaf `cLnmx7`) — built as (a), provisionally, for Ben — ruled 2026-11-11 (rulings ▸ Fifty-first round 1: (c), and `ldh check` reports it; not yet applied, leaf `ei6pny`) — answered, see [11-answered-questions.md](11-answered-questions.md#351-when-is-a-constants-fault-reported-found-2026-11-11-review-rv27-f2-leaf-clnmx7--built-as-a-provisionally-for-ben--ruled-2026-11-11-rulings--fifty-first-round-1-c-and-ldh-check-reports-it-not-yet-applied-leaf-ei6pny)

### 352. Does question 320's rule cover a stop reached through a proc called in an expression? (found 2026-11-11, review rv27 F3, leaf `cLnmx7`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 1: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#352-does-question-320s-rule-cover-a-stop-reached-through-a-proc-called-in-an-expression-found-2026-11-11-review-rv27-f3-leaf-clnmx7--ruled-2026-11-13-rulings--seventy-third-round-1-a)

### 353. Does an `every` timer restart at a delayed firing? (found 2026-11-11, leaf `cLnmx7`, building question 322) — ruled 2026-11-13 (rulings ▸ Seventy-third round 2: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#353-does-an-every-timer-restart-at-a-delayed-firing-found-2026-11-11-leaf-clnmx7-building-question-322--ruled-2026-11-13-rulings--seventy-third-round-2-a)

### 360. Is an enum compared with a number refused? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Fiftieth round 5) — settled 2026-11-13 (already settled; rulings ▸ Fifty-third round 3) — answered, see [11-answered-questions.md](11-answered-questions.md#360-is-an-enum-compared-with-a-number-refused-found-2026-11-11-leaf-rzosi3-building-rulings--fiftieth-round-5--settled-2026-11-13-already-settled-rulings--fifty-third-round-3)

### 361. Should D-MATCH-NOT-EXHAUSTIVE's fix be built? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Forty-ninth round 19) — ruled 2026-11-13 (rulings ▸ Seventy-third round 16: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#361-should-d-match-not-exhaustives-fix-be-built-found-2026-11-11-leaf-rzosi3-building-rulings--forty-ninth-round-19--ruled-2026-11-13-rulings--seventy-third-round-16-a)

### 362. After a wait that cannot kill a kind, is a recheck D-NEVER-NONE? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Forty-ninth round 9) — ruled 2026-11-11 (rulings ▸ Fifty-first round 2: (a), as built) — answered, see [11-answered-questions.md](11-answered-questions.md#362-after-a-wait-that-cannot-kill-a-kind-is-a-recheck-d-never-none-found-2026-11-11-leaf-rzosi3-building-rulings--forty-ninth-round-9--ruled-2026-11-11-rulings--fifty-first-round-2-a-as-built)

### 363. Is a scalar before a `Dir` under `/` or `-` refused? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Forty-ninth round 21) — settled 2026-11-13 (already settled; question 368's rule, rulings ▸ Fifty-first round 6) — answered, see [11-answered-questions.md](11-answered-questions.md#363-is-a-scalar-before-a-dir-under--or---refused-found-2026-11-11-leaf-rzosi3-building-rulings--forty-ninth-round-21--settled-2026-11-13-already-settled-question-368s-rule-rulings--fifty-first-round-6)

### 364. Should `if var b { … }` exist? (asked by Ben 2026-11-11, twenty-eighth session) — ruled 2026-11-11 (rulings ▸ Fifty-first round 3: (a); not yet applied, leaf `Xy9jaw`) — answered, see [11-answered-questions.md](11-answered-questions.md#364-should-if-var-b----exist-asked-by-ben-2026-11-11-twenty-eighth-session--ruled-2026-11-11-rulings--fifty-first-round-3-a-not-yet-applied-leaf-xy9jaw)

### 365. Is a `finally` that reaches `goto`, `emit`, `spawn` or `kill` through a proc refused? (found 2026-11-11, review rv28 of ldh-interp, leaf `IBkQ65`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 4: (a)) — applied 2026-11-11 (leaves `ItxAsF` and `9sdZhS`; 04 §3 Revision 81, 08 Revision 81) — answered, see [11-answered-questions.md](11-answered-questions.md#365-is-a-finally-that-reaches-goto-emit-spawn-or-kill-through-a-proc-refused-found-2026-11-11-review-rv28-of-ldh-interp-leaf-ibkq65--ruled-2026-11-11-rulings--fifty-first-round-4-a--applied-2026-11-11-leaves-itxasf-and-9sdzhs-04-3-revision-81-08-revision-81)

### 366. Does a trail stop when its slot is killed mid-statement by something other than its own `emit` or `kill`? (found 2026-11-11, review rv28 of ldh-interp, SUSPECTED, no probe) — ruled 2026-11-11 (rulings ▸ Fifty-first round 5: (a)) — applied 2026-11-12 (leaf `j3Lh57`; 04 §3 Revision 91) — answered, see [11-answered-questions.md](11-answered-questions.md#366-does-a-trail-stop-when-its-slot-is-killed-mid-statement-by-something-other-than-its-own-emit-or-kill-found-2026-11-11-review-rv28-of-ldh-interp-suspected-no-probe--ruled-2026-11-11-rulings--fifty-first-round-5-a--applied-2026-11-12-leaf-j3lh57-04-3-revision-91)

### 367. Is `(1 << c) == y` compared exactly? (found 2026-11-11, review rv28 of ldh-interp, SUSPECTED) — built as (a), provisionally (leaf `TYlzXN`, 04 §6 Revision 78; test `rv28_fixes::shifts::a_shift_compares_in_its_written_type, as renamed by leaf `Y9BjfP`` in crates/ldh-interp) — superseded 2026-11-11 (rulings ▸ Fifty-first round 7: the literal's type is written, so there is no context type to ask about; leaf `Y9BjfP`) — answered, see [11-answered-questions.md](11-answered-questions.md#367-is-1--c--y-compared-exactly-found-2026-11-11-review-rv28-of-ldh-interp-suspected--built-as-a-provisionally-leaf-tylzxn-04-6-revision-78-test-rv28_fixesshiftsa_shift_compares_in_its_written_type-as-renamed-by-leaf-y9bjfp-in-cratesldh-interp--superseded-2026-11-11-rulings--fifty-first-round-7-the-literals-type-is-written-so-there-is-no-context-type-to-ask-about-leaf-y9bjfp)

### 368. Are `v * v`, `v % 2` on a `v2`, and `b * 2` on a `bool` refused? (found 2026-11-11, review rv28 of ldh-check, SUSPECTED) — ruled 2026-11-11 (rulings ▸ Fifty-first round 6: (a), after a survey; not yet applied, leaf `6BdOqA`) — answered, see [11-answered-questions.md](11-answered-questions.md#368-are-v--v-v--2-on-a-v2-and-b--2-on-a-bool-refused-found-2026-11-11-review-rv28-of-ldh-check-suspected--ruled-2026-11-11-rulings--fifty-first-round-6-a-after-a-survey-not-yet-applied-leaf-6bdoqa)

### 380. What type is an untyped top-level `let` of literals, `let ONE = 1`? (found 2026-11-11, leaf `Y9BjfP`) — ruled 2026-11-11 (rulings ▸ Fifty-second round 4: (a), its literal at each use) — answered, see [11-answered-questions.md](11-answered-questions.md#380-what-type-is-an-untyped-top-level-let-of-literals-let-one--1-found-2026-11-11-leaf-y9bjfp--ruled-2026-11-11-rulings--fifty-second-round-4-a-its-literal-at-each-use)

### 381. What does a saturating operation on literals alone saturate in, `r = 250 +| 10`? (found 2026-11-11, review rv29 F8, leaf `Y9BjfP`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 9: it saturates, in the smallest type both literals fit, neither option as written) — applied 2026-11-11 (leaf `ZR44pw`; 04 §6 Revision 80, 08 Revision 78) — answered, see [11-answered-questions.md](11-answered-questions.md#381-what-does-a-saturating-operation-on-literals-alone-saturate-in-r--250--10-found-2026-11-11-review-rv29-f8-leaf-y9bjfp--ruled-2026-11-11-rulings--fifty-first-round-9-it-saturates-in-the-smallest-type-both-literals-fit-neither-option-as-written--applied-2026-11-11-leaf-zr44pw-04-6-revision-80-08-revision-78)

### 382. Is a fixed-point literal shifted by a literal count exact? (found 2026-11-11, leaf `Y9BjfP`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 10: (a)) — applied 2026-11-11 (leaf `ZR44pw`; 04 §6 Revision 80, 08 Revision 78) — answered, see [11-answered-questions.md](11-answered-questions.md#382-is-a-fixed-point-literal-shifted-by-a-literal-count-exact-found-2026-11-11-leaf-y9bjfp--ruled-2026-11-11-rulings--fifty-first-round-10-a--applied-2026-11-11-leaf-zr44pw-04-6-revision-80-08-revision-78)

### 383. Can a pool subscript be none, `bs[0]`? (found 2026-11-11, review rv29 of ldh-check, SUSPECTED, leaf `Sz1FbC`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 11: (a), an optional access everywhere, with optional chaining, round item 12; not yet applied, leaf `munIAl`) — answered, see [11-answered-questions.md](11-answered-questions.md#383-can-a-pool-subscript-be-none-bs0-found-2026-11-11-review-rv29-of-ldh-check-suspected-leaf-sz1fbc--ruled-2026-11-11-rulings--fifty-first-round-11-a-an-optional-access-everywhere-with-optional-chaining-round-item-12-not-yet-applied-leaf-munial)

### 384. The hard line on mixed-type arithmetic: what exactly? (rulings ▸ Fifty-first round 8, 2026-11-11; survey first, leaf `3uMXtv`) — ruled 2026-11-11 (rulings ▸ Fifty-second round 1 to 4 and 9) — answered, see [11-answered-questions.md](11-answered-questions.md#384-the-hard-line-on-mixed-type-arithmetic-what-exactly-rulings--fifty-first-round-8-2026-11-11-survey-first-leaf-3umxtv--ruled-2026-11-11-rulings--fifty-second-round-1-to-4-and-9)

### 390. Is a mix of `&`, `^` and `|` without parentheses refused? (found 2026-11-11, leaf `5cLxUf`) — ruled 2026-11-11 (rulings ▸ Fifty-second round 6: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#390-is-a-mix-of---and--without-parentheses-refused-found-2026-11-11-leaf-5clxuf--ruled-2026-11-11-rulings--fifty-second-round-6-a)

### 391. Lending through a chain: is `inc(&b?.hp)` refused? (found 2026-11-11, review rv31 F5, leaf `iszpwA`) — settled 2026-11-13 (already settled; rulings ▸ Fifty-first round 16) — answered, see [11-answered-questions.md](11-answered-questions.md#391-lending-through-a-chain-is-incbhp-refused-found-2026-11-11-review-rv31-f5-leaf-iszpwa--settled-2026-11-13-already-settled-rulings--fifty-first-round-16)

### 392. What does `kill` of an optional reference do, `kill bs[0]` or `kill c` with `c: Ball?`? (found 2026-11-11, review rv31, SUSPECTED, leaf `iszpwA`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 6: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#392-what-does-kill-of-an-optional-reference-do-kill-bs0-or-kill-c-with-c-ball-found-2026-11-11-review-rv31-suspected-leaf-iszpwa--ruled-2026-11-13-rulings--seventy-third-round-6-a)

### 399. Does the overflow check cover `fx` and `px`? (found 2026-11-11, the hard-line plan, leaf `POnmeh`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 11: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#399-does-the-overflow-check-cover-fx-and-px-found-2026-11-11-the-hard-line-plan-leaf-ponmeh--ruled-2026-11-13-rulings--seventy-third-round-11-a)

### 400. Are unary `-` and `/` at a signed minimum checked? (found 2026-11-11, the hard-line plan, leaf `POnmeh`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 12: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#400-are-unary---and--at-a-signed-minimum-checked-found-2026-11-11-the-hard-line-plan-leaf-ponmeh--ruled-2026-11-13-rulings--seventy-third-round-12-a)

### 401. Is overflow in a typed constant's folded value a compile error? (found 2026-11-11, the hard-line plan, leaf `POnmeh`) — ruled 2026-11-13 (rulings ▸ Sixty-seventh round 7: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#401-is-overflow-in-a-typed-constants-folded-value-a-compile-error-found-2026-11-11-the-hard-line-plan-leaf-ponmeh--ruled-2026-11-13-rulings--sixty-seventh-round-7-a)

### 402. What is `Dir * s` under the hard line? (found 2026-11-11, leaf `ERLZt9`, the hard line's design text) — settled 2026-11-13 (already settled; rulings ▸ Fifty-fourth round 3) — answered, see [11-answered-questions.md](11-answered-questions.md#402-what-is-dir--s-under-the-hard-line-found-2026-11-11-leaf-erlzt9-the-hard-lines-design-text--settled-2026-11-13-already-settled-rulings--fifty-fourth-round-3)

### 407. Is `pos + d` a `v2`, a `Dir` added to a vector? (found 2026-11-12, leaf `6BdOqA`, the survey for question 368) — ruled 2026-11-12 (rulings ▸ Fifty-third round 1: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#407-is-pos--d-a-v2-a-dir-added-to-a-vector-found-2026-11-12-leaf-6bdoqa-the-survey-for-question-368--ruled-2026-11-12-rulings--fifty-third-round-1-a)

### 408. Do two frames compare with `==`? (found 2026-11-12, leaf `6BdOqA`, the survey for question 368) — ruled 2026-11-12 (rulings ▸ Fifty-third round 2: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#408-do-two-frames-compare-with--found-2026-11-12-leaf-6bdoqa-the-survey-for-question-368--ruled-2026-11-12-rulings--fifty-third-round-2-a)

### 413. Is a proc call that is the whole of a field's default, or of a top-level `var`'s initializer, a whole right-hand side? (found 2026-11-09, leaf `r400yN`; filed 2026-11-12, leaf `FmVzKb`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 5: (b)) — answered, see [11-answered-questions.md](11-answered-questions.md#413-is-a-proc-call-that-is-the-whole-of-a-fields-default-or-of-a-top-level-vars-initializer-a-whole-right-hand-side-found-2026-11-09-leaf-r400yn-filed-2026-11-12-leaf-fmvzkb--ruled-2026-11-13-rulings--seventy-third-round-5-b)

### 414. Does a spawn on a full pool still evaluate its arguments? (found 2026-11-09, leaf `r400yN`; filed 2026-11-12, leaf `FmVzKb`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 4: (b)) — answered, see [11-answered-questions.md](11-answered-questions.md#414-does-a-spawn-on-a-full-pool-still-evaluate-its-arguments-found-2026-11-09-leaf-r400yn-filed-2026-11-12-leaf-fmvzkb--ruled-2026-11-13-rulings--seventy-third-round-4-b)

### 415. Is a ring's `pop` inside an expression D-PROC-IN-EXPRESSION? (found 2026-11-09, leaf `r400yN`; filed 2026-11-12, leaf `FmVzKb`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 15: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#415-is-a-rings-pop-inside-an-expression-d-proc-in-expression-found-2026-11-09-leaf-r400yn-filed-2026-11-12-leaf-fmvzkb--ruled-2026-11-13-rulings--seventy-third-round-15-a)

### 419. Does a union with no payload compare with `==`? (found 2026-11-12, leaf `iTNfN0`, the rows for question 408) — ruled 2026-11-13 (rulings ▸ Seventy-third round 13: (b)) — answered, see [11-answered-questions.md](11-answered-questions.md#419-does-a-union-with-no-payload-compare-with--found-2026-11-12-leaf-itnfn0-the-rows-for-question-408--ruled-2026-11-13-rulings--seventy-third-round-13-b)

### 420. Is an argument wider than its parameter D-NARROWING? (found 2026-11-12, leaf `iTNfN0`, review rv36's suspected S1) — ruled 2026-11-12 (rulings ▸ Fifty-fourth round 6: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#420-is-an-argument-wider-than-its-parameter-d-narrowing-found-2026-11-12-leaf-itnfn0-review-rv36s-suspected-s1--ruled-2026-11-12-rulings--fifty-fourth-round-6-a)

### 425. May a local hold a ring's `T?` unnarrowed, and is its read judged? (found 2026-11-12, leaf `3gw6qr`) — ruled 2026-11-13 (rulings ▸ Seventy-third round 7: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#425-may-a-local-hold-a-rings-t-unnarrowed-and-is-its-read-judged-found-2026-11-12-leaf-3gw6qr--ruled-2026-11-13-rulings--seventy-third-round-7-a)

### 426. Is a raster band's line past the screen refused? (found 2026-11-13, leaf `WqA48L`)

A band's lines are scanlines, a `u8` (04 §7 ▸ Raster bands, Revision 106), and the elaborator now refuses a line past a `u8` (`lines 16..300`) as D-LITERAL-RANGE (12 Revision 48). A line from 145 to 255 fits a `u8` and no screen shows it: `lines 100..200` checks clean, and its lines past 144 never run. Options: (a) as built, only the `u8` bound; (b) D-LITERAL-RANGE past 144 too, the screen's height on every edition-1 target, with the remedy already written (`write a line from 0 to 144, the screen's`). **Recommendation: (b)**: a band naming lines no screen draws is a mistake, and the remedy already says so; the half-open end 144 stays legal.

### 427. Which values does a manifest's `edition:` take? (found 2026-11-13, leaf `WqA48L`)

No part designs the manifest's `edition:` beyond the examples' `edition: 1`. The elaborator now types it as an unsigned constant (12 Revision 49), so `edition: 7` checks clean and `edition: true` is D-TYPE-MISMATCH; ldh-ir's `Game::edition` is a `u32`. Options: (a) as built, any unsigned constant; (b) the editions this toolchain builds, 1 today, any other refused with a new code naming them, as D-UNKNOWN-TARGET names the targets; (c) drop the setting until a second edition exists. **Recommendation: (b)**: a program written for an edition the toolchain does not know should say so at `ldh check`, not build as if it were edition 1.

### 428. Where do the walk's checks no judge owns live once its typing goes? (found 2026-11-13, leaf `kVipam`, the cut-over)

Part 12 ▸ What this retires deletes today's judging paths and the walk's typing, and ▸ The pipeline keeps the effects pass, the flow walk, exclusivity and the CFG checks on the CST. It does not place the walk's other checks: 44 codes the elaborator never emits (D-MATCH-NOT-EXHAUSTIVE, D-PROC-IN-EXPRESSION, D-PATTERN-MISSING-PAYLOAD, D-ARG-COUNT's walk half, D-TEST-ONLY for a call, the name-level refusals of declarations), and the facts only the walk records (`optional_passed`, `exclusive_calls`, the event types the effect pass reads, `first_voice_call`). Each reads the walk's own working types, so the walk cannot be deleted until they move. At the cut-over (12 Revision 61) the walk stays for them, its tables private, and the elaborator's other refusals stand where the walk gives no error. Options: (a) move each into the elaborator, under its position, with today's wording; (b) keep them on the CST as post-passes reading the elaborator's side tables, as the effects pass does; (c) a mix: the type-dependent ones (D-MATCH-NOT-EXHAUSTIVE, D-PATTERN-MISSING-PAYLOAD, D-PROC-IN-EXPRESSION) into the elaborator, the declaration-level ones as post-passes. **Recommendation: (c)**: a check that needs a node's type belongs where the type is decided, which keeps one typing; a check of declarations alone needs no types and already runs after the walk. **Ruled (c) by Ben, 2026-11-13; leaf `n3OK3g`, after the Error-node leaf `48599m`.**

### 429. What does `suspend K, … { … }` freeze? (found 2026-11-13, leaf `qNbiK8`)

The grammar and the elaborator accept `suspend` with kind names (`Suspended::Kinds` in ldh-ir), but 04 ▸ 5 designs only `suspend others`, and the S2 prototype has no named form. The interpreter now runs the reading closest to `suspend others`: while the body runs, the trails, handlers, timers and `when`s of every actor of the named kinds (single and pooled) are frozen, at the statement and until it, as `others` freezes; the scene and other kinds run; an `emit` and phase 4 do not enter a frozen actor; a second suspension waits for the first, as two `others` do; and a nested `suspend` by the same trail keeps the outer one's set. Options: (a) as built; (b) a nested `suspend` by the same trail freezes the union of the sets; (c) refuse the named form (D-SYNTAX or a new code) until it is designed. **Recommendation: (a)**, with (b) once a corpus program nests one; the open part is only nesting.

> **Correction (2026-11-13, the integrator):** the premise is wrong. 04 ▸ 5 does design the named form: "`suspend walkers, shots { }` freezes named pools or kinds. Nested suspensions union." So the named form freezes pools as well as kinds, and a nested `suspend` freezes the union of the sets, (b) above, not the outer set as built; and whether a second named suspension waits for the first (the two-issuer rule names `suspend others`) is the only part left open here. The interpreter's fix to pools and the union is leaf `oijvPJ`.

### 430. What does a full recycling pool's spawn do when its oldest member is the spawner? (found 2026-11-13, leaf `qNbiK8`)

04 ▸ 3 (Revision 21) has the spawn replace the pool's oldest member at the statement, its trails' `finally` bodies run there. When that member is the actor running the `spawn`, its own running trail would be aborted mid-statement, which the design does not describe. The interpreter stops the run with an Unsupported naming the statement. Options: (a) the spawner dies at the statement as any replaced member does, its trail stopping there as at its own `kill self` (04 ▸ 3), and the new member takes the slot; (b) the spawn replaces the next-oldest member instead; (c) a debug check. **Recommendation: (a)**: it is the rule as written, and a trail already stops at the statement that killed its slot.


### 431. May a pool parameter be subscripted? (found 2026-11-13, leaf `nGXwvM`)

03 ▸ Pool parameters lists what a `pool K` or `pool P` parameter allows and never lists `xs[i]`, yet both the elaborator and the walk type it, and the effects pass counts `xs[i]` among the pool's members. Since leaf `nGXwvM` it is `K?` or `P?`, as `xs.first` is (03 Revision 151), so a read or write through it must be unwrapped. Options: (a) allow it as built, optional like `first`, and list it in 03; (b) refuse it (D-TYPE-MISMATCH or a new code), leaving `first` and `for x in xs` as the ways in. **Recommendation: (a)**: a slot index is how a game names one member it already knows, and the optional keeps it safe.


### 432. Which diagnostic does each form D-CHECKER-GAP names today deserve? (found 2026-11-13, leaf `48599m`)

Since 12 Revision 65 a form the elaborator cannot type, which nothing else refuses, is D-CHECKER-GAP (08 Revision 153), so no such program is accepted with a tree the interpreter cannot run (the integrator's fail-closed rule). That code names a gap in the checker, not a rule, and review rv70 F5 asks that each form get a real diagnostic or be typed. The forms it reaches today, none of them ruled: (1) a pool's slot assigned whole, `shots[i] = none` or `xs[i] = none` with `xs: pool Shot` ("an index of Shot[?] in a place", "the place shots"); (2) a range as a value, `let r = 0..3`, `n = (0..3)`, `for i in 0..(0..3) {}`; (3) `&` passed to a parameter that is not `inout`, `q(&n)`; (4) `let x = back` outside a menu ("a construction"); (5) a call of an `asm proc` (the typed AST holds no `asm` item; rv66a M1); (6) any member of a std module ldh-std does not embed (std.blocks, std.topdown: 03 Revision 136 keeps them unknown and unreported, so spikes s4 blocks, round3-blocks and topdown are refused only by D-CHECKER-GAP); (7) the elaborator's refusals of a rule no judge owns where the walk accepts (`play` of a sound held in a value, `music` of a song held in one, an `if let` binder of a value the elaborator reads as no optional, a member written bare where the walk resolves it): tests in rv20_probes, forty_sixth_names, round48_known_to_exist, rv26_probes and review_r24_probes check these programs clean, and filter D-CHECKER-GAP since this leaf. Options per form: (a) a real diagnostic under an existing code (D-TYPE-MISMATCH for (1)–(4), as an `&` to a non-`inout` parameter is a value meeting a place it cannot fill), with its wording ruled here; (b) type it, where the design allows it ((5) once `asm` items enter the typed AST, (6) by embedding the module, (7) by fixing the elaborator, since the walk is right there); (c) keep D-CHECKER-GAP until the leaf that builds the form. **Recommendation:** (a) for (1) to (4), whose programs are wrong; (b) for (5) to (7), whose programs are right and the checker is not; (c) only meanwhile.
