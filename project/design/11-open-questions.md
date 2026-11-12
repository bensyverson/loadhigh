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

03 lists `pal` among an actor's built-in fields and 09 says "sprites take `pal` per actor", but no part gives its type (`palette`? `palette?`, with `none` for the sheet's own?) or says what a DMG build does with it (OBP0 or OBP1, a shade map as `bg.pal` is, or nothing). 09 Revision 17 says only that it "is not changed by this revision". The help pages leave `pal` unexplained. **Recommendation:** decide with the GBC build; until then say in 03 that `pal` is a `palette?` that edition 1 checks and the DMG ignores.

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

### 323. How does a trace path name an actor when one kind has both a pool and a single slot? (found 2026-11-11, review rv25 S5, leaf `eSKQC0`) — built as the first group

`actors.P[0].hp` names slot 0 of kind P, but a kind with a pool `ps` and a single slot has two slot 0s. trace.rs takes the first group in walk order (the pool's), and the record lists both as kind P, slot 0, so a poke at the single slot is impossible and a reader cannot tell the two apart (`rv25_probes.rs` ▸ s5_…). Options: (a) **as built: the first group's slot**; (b) the path names the group, `actors.ps[0]` for a pool and `actors.P` for the single slot, and the record carries the group; (c) the checker refuses a kind with both. **Recommendation: (b)** in the next change to ldh-ir's trace format (question 247 is one), which regenerates the frozen traces; the format is unchanged until then.

### 324. Is the per-tick step budget right, and at what figure? (found 2026-11-11, review rv25 F7, leaf `eSKQC0`) — built as (a) at 4,194,304

The interpreter stops a tick that runs more than `STEPS_PER_TICK` steps (statements, loop heads and block ends) with `Limit::StepBudget`, so an `emit` cycle or loop the checker should refuse cannot run for minutes. It was 262,144, justified as "18 times a frame's statements"; but a tick is not bounded by a frame (a long tick lags, 04 §3), so `repeat 300 { repeat 300 { x += 1 } }`, legal, stopped. Options: (a) **a runaway guard only, far past any sane tick: 4,194,304 steps, about 1.4 million loop statements, some 200 DMG frames of the ROM's fastest statements in one tick** (exec.rs ▸ STEPS_PER_TICK); (b) no budget, the checker's loop and `emit` bounds trusted; (c) (a) with the figure a run option (`ldh run --max-steps`). **Recommendation: (a) now, (c) when `ldh run` is built**; (b) only once the checker refuses every unbounded `emit` cycle (04 §3, leaf `1RMWGH`). A debug build reaches the budget in about 4 to 7 s, so the test that runs to it is now a pre-release test (`rv22::limits` ▸ prerelease_a_self_emitting_pool_handler_stops_at_the_step_budget).

### 325. When does an actor spawned by a scene's field default go live? (found 2026-11-11, leaf `eSKQC0`) — built as the next phase 5

A scene's defaults run when it starts (now after its pools are emptied, review rv25 F6), and a default may call a proc that spawns. For the start scene that is at power-on, so the actor goes live in tick 0's phase 5 and runs from tick 1. For a scene a `goto` starts, it is the last step of phase 5, after that tick's spawns went live, so the actor is reserved but not live through the next tick: the trace omits it for one tick and it runs from the tick after (`tests/it/rv25/flow.rs` ▸ an_actor_spawned_by_a_scene_default_lives_in_that_scene). 04 §3 ▸ Lifecycle does not say. Options: (a) **as built: live at the next phase 5**, which is the end of the scene's first tick, so a default's actor runs from the scene's second tick exactly as one its main script spawns in its first tick does; (b) live at once, so it runs in the scene's first tick, one tick ahead of the script's; (c) refuse a spawn in a scene's default. **Recommendation: (a)**: one rule for every actor a scene starts with; the only oddity is that the record of the `goto`'s tick, which lists live actors, does not show it, and 04 should say so.

### 330. Does `var r = foes.SLIME`, with no type written, hold a row or a copy of the record? (found 2026-11-11, review rv26 F9, leaf `mPaBV2`) — built as a row, provisionally, for Ben — ruled 2026-11-11 (rulings ▸ Fiftieth round 4) — answered, see [11-answered-questions.md](11-answered-questions.md#330-does-var-r--foesslime-with-no-type-written-hold-a-row-or-a-copy-of-the-record-found-2026-11-11-review-rv26-f9-leaf-mpabv2--built-as-a-row-provisionally-for-ben--ruled-2026-11-11-rulings--fiftieth-round-4)

### 331. Does a row variable, not only a row name, stand for its record where the record is expected? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — built as yes — ruled 2026-11-11 (rulings ▸ Fiftieth round 6, the integrator's decision) — answered, see [11-answered-questions.md](11-answered-questions.md#331-does-a-row-variable-not-only-a-row-name-stand-for-its-record-where-the-record-is-expected-found-2026-11-11-review-rv26-suspected-leaf-mpabv2--built-as-yes--ruled-2026-11-11-rulings--fiftieth-round-6-the-integrators-decision)

### 332. May a table or an array be indexed by another table's row or another array's index? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — built as D-TYPE-MISMATCH — ruled 2026-11-11 (rulings ▸ Fiftieth round 5) — answered, see [11-answered-questions.md](11-answered-questions.md#332-may-a-table-or-an-array-be-indexed-by-another-tables-row-or-another-arrays-index-found-2026-11-11-review-rv26-suspected-leaf-mpabv2--built-as-d-type-mismatch--ruled-2026-11-11-rulings--fiftieth-round-5)

### 333. Is a row compared with an integer literal refused? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — not built — ruled 2026-11-11 (rulings ▸ Fiftieth round 5) — applied 2026-11-11 (leaf `RZoSi3`) — answered, see [11-answered-questions.md](11-answered-questions.md#333-is-a-row-compared-with-an-integer-literal-refused-found-2026-11-11-review-rv26-suspected-leaf-mpabv2--not-built--ruled-2026-11-11-rulings--fiftieth-round-5--applied-2026-11-11-leaf-rzosi3)

### 334. May an emit after a `for` or `repeat n` whose body waits nest in the event that entered it? (found 2026-11-11, review rv26 F1, leaf `mPaBV2`) — built as no

D-EVENT-CYCLE (effects/emit_cycles.rs) reads a `for` or `repeat n` whose body waits on every path as never falling through wait-free, as cfg.rs reads it for D-LOOP-WITHOUT-WAIT (rulings ▸ Twenty-fifth round 6, question 24: "the loops are read as running at least once, so the static check reports only what is certainly wrong"). But an empty pool or array, or a count of 0, runs the body never, so an `emit` after the loop runs wait-free, and an event that relays through it may nest without the bound ruling 2 promises. Question 24 ruled a lint with the interpreter's watchdog behind it; D-EVENT-CYCLE is the compile-time depth bound itself, which a compiled ROM's stack would rely on. Options: (a) **as built: a loop runs its body at least once here too, one reading for both rules**; (b) a loop may run zero times for D-EVENT-CYCLE, so such an `emit` is a cycle unless a wait precedes the loop. **Recommendation: (b)** once the backend sizes its stack from this bound (question 340's (c)): a missed cycle there is a stack overflow at run time, not a slow frame; until then (a) keeps the two rules consistent.

### 335. What is a tuple added to a number, or to another tuple, with no expected type? (found 2026-11-11, review rv26 suspected, leaf `mPaBV2`) — not built

`n + (1, 2)` with `n: u8`, and `(4, -8) + (1, 1)`, are untyped and silent, so `let a: bool = n + (1, 2)` checks clean. A tuple takes a `v2` or `vel2` from the other operand (rulings ▸ Forty-third round 4; Forty-eighth round 2), and a lone tuple with no expected type is D-ANNOTATION-NEEDED. Options: (a) a tuple beside a number is D-TYPE-MISMATCH (`n + (1, 2)`), and two tuples with no expected type are D-ANNOTATION-NEEDED as a lone tuple is, both typed by an expected `v2` or `vel2` where one exists (`let a: v2 = (4, -8) + (1, 1)`); (b) as now. **Recommendation: (a)**: each is a mistake or an ambiguity the checker can name. Not built: tuples.rs is outside the findings, and the expected type reaching both operands is a typing change of its own.

### 350. What does a proc's `suspend others` do when it must wait to issue? (found 2026-11-11, review rv27 suspected, leaf `cLnmx7`) — built as a typed Unsupported

A proc runs as its calling trail and never waits (04 §4), and a `suspend others` in its body issues as that trail (review rv25 F4). But a handler the caller's own `emit` entered earlier in the same turn can issue first, so the proc's `suspend others` must wait to issue (04 §5: a later issuer is frozen at its statement until the first ends), which would make the proc wait. Built: the interpreter stops with Unsupported "a fn or proc that waits or leaves its body" (call.rs ▸ run_body; `rv27_probes.rs` ▸ split_a_procs_suspend_that_must_wait_to_issue_is_typed pins it). Options: (a) **as built: a typed Unsupported**, which reads as a gap in the interpreter rather than an error in the program; (b) a run-time debug check (04 §6's kind): the program did something the language gives no meaning, and the interpreter stops naming it; (c) the checker refuses `suspend` in a proc, so a proc never issues and the case cannot arise. **Recommendation: (b)**: the case needs a run-time fact (who issued first this turn), so the checker can refuse it only by refusing every `suspend` in a proc, which (c) does at the cost of a pattern the kernels may want; a debug check states the rule and keeps the pattern. Not changed here.

### 351. When is a constant's fault reported? (found 2026-11-11, review rv27 F2, leaf `cLnmx7`) — built as (a), provisionally, for Ben — ruled 2026-11-11 (rulings ▸ Fifty-first round 1: (c), and `ldh check` reports it; not yet applied, leaf `ei6pny`) — answered, see [11-answered-questions.md](11-answered-questions.md#351-when-is-a-constants-fault-reported-found-2026-11-11-review-rv27-f2-leaf-clnmx7--built-as-a-provisionally-for-ben--ruled-2026-11-11-rulings--fifty-first-round-1-c-and-ldh-check-reports-it-not-yet-applied-leaf-ei6pny)

### 352. Does question 320's rule cover a stop reached through a proc called in an expression? (found 2026-11-11, review rv27 F3, leaf `cLnmx7`) — built as yes

Question 320 (b) stops a trail whose own slot is killed by a handler its `emit` entered, when that `emit` returns. A proc called as a statement whose body emits so passed the stop to its caller (`Called::Stopped`), but one called in an expression (`v = fire()`, a whole right-hand side, the only place 04 lets a proc stand in an expression) stopped the run with Unsupported "a call in an expression that stops its trail", and so did a `goto` or a bare `kill` in such a proc. Options: (a) **yes: the trail stops at the statement, its `finally` bodies running there, the assignment not made**, the same as for the call as a statement; (b) the expression completes with the proc's return value and the trail stops after the statement; (c) refuse at compile time a proc in an expression whose body can stop its caller. **Recommendation: (a)**: one place to stop for every way a proc stops its caller, and (b) would give a value from a body that never reached its `return`. Built as (a): the stop unwinds the expression as an internal fault (`Fault::Stopped`) that the statement's run turns into the trail's stop; where no trail is running (a field default, a spawn's argument, a guard, a race branch's `wait until` tested again), it stays the typed Unsupported, which no checked program reaches but the first (tests/it/rv27/expr_stop.rs). Stated in [04-semantics.md](04-semantics.md) §3 (Revision 72).

### 353. Does an `every` timer restart at a delayed firing? (found 2026-11-11, leaf `cLnmx7`, building question 322) — built as no

Question 322 (b) delays an `every N` firing that comes due in a tick frozen after phase 2 to the handler's first unfrozen turn. Two readings give the timer's next period: (a) **the timer is reloaded when it comes due, as always, and keeps counting (frozen phase 2s not counting), so the firings after a delayed one keep their phase**; (b) the timer restarts at the delayed firing, so the next comes N counted ticks after it. They differ only when the delayed firing's own tick counts in phase 2, as when the freeze ends in phase 5 (an issuer killed inside its own body): with `every 3` due in tick 4 and the freeze ending in tick 5's phase 5, (a) fires in ticks 6 and 8, (b) in 6 and 9 (tests/it/fiftieth/every_frozen.rs). **Recommendation: (a)**, built: a ROM implements it with one due bit beside the timer, set by phase 2 and cleared at the handler's unfrozen turn, and the schedule stays a function of counted ticks alone; (b) needs the timer reloaded from phase 3, so the reload's place depends on whether a freeze intervened. Stated in [04-semantics.md](04-semantics.md) §3 (Revision 72).

### 360. Is an enum compared with a number refused? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Fiftieth round 5)

Question 333's ruling refuses `r == 1` for a row "as an enum compared with a number is", but `m == 1` with `m: Mood` checks clean (binary.rs ▸ compared_operands judges no enum against a literal), while `let m: Mood = 1` is D-TYPE-MISMATCH. Built for rows only (literal_compared.rs). Options: (a) refuse an enum compared with an integer literal too, D-TYPE-MISMATCH at the literal, remedy `compare with a member: m == Mood.calm`, in the same rule; (b) leave enums as they are. **Recommendation: (a)**: it is the reading the ruling took for granted, the mistake is the same, and `m as u8 == 1` stays the way to compare the number.

### 361. Should D-MATCH-NOT-EXHAUSTIVE's fix be built? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Forty-ninth round 19)

08 marks D-MATCH-NOT-EXHAUSTIVE `fixable` ("fix inserts them with empty bodies") and the catalog says `Always`, but no `match` gets a fix: patterns.rs ▸ exhaustive reports the missing members with the remedy only, for enums, unions and now rows. Options: (a) build it: insert one arm per missing member before the `match`'s closing brace, `.GHOST => { }`, indented as the arms are (a union's payload variant with `_` for each field); (b) unmark it in 08 and the catalog until it is built. **Recommendation: (a)**, Ben's rule being "if we can offer a fixit, we should" (rulings ▸ Forty-seventh round 1); not built here because it is a change to every `match`, not to rows.

### 362. After a wait that cannot kill a kind, is a recheck D-NEVER-NONE? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Forty-ninth round 9) — ruled 2026-11-11 (rulings ▸ Fifty-first round 2: (a), as built) — answered, see [11-answered-questions.md](11-answered-questions.md#362-after-a-wait-that-cannot-kill-a-kind-is-a-recheck-d-never-none-found-2026-11-11-leaf-rzosi3-building-rulings--forty-ninth-round-9--ruled-2026-11-11-rulings--fifty-first-round-2-a-as-built)

### 363. Is a scalar before a `Dir` under `/` or `-` refused? (found 2026-11-11, leaf `RZoSi3`, building rulings ▸ Forty-ninth round 21)

04 §6 calls `Dir` a unit `v2` with a scalar, and `Dir * s`, `s * Dir` and `Dir / s` are now typed as `v2`; but arith_refusals.rs ▸ scalar_before_vector refuses only a `v2` or `vel2` after a scalar under `/` or `-`, so `64 / d` and `1 - d` with `d: Dir` stay untyped and silent. Options: (a) refuse them as for `v2` (question 291); (b) leave them. **Recommendation: (a)**, one rule for every vector; not built here, since the brief kept question 291's refusals as they are.

### 364. Should `if var b { … }` exist? (asked by Ben 2026-11-11, twenty-eighth session) — ruled 2026-11-11 (rulings ▸ Fifty-first round 3: (a); not yet applied, leaf `Xy9jaw`) — answered, see [11-answered-questions.md](11-answered-questions.md#364-should-if-var-b----exist-asked-by-ben-2026-11-11-twenty-eighth-session--ruled-2026-11-11-rulings--fifty-first-round-3-a-not-yet-applied-leaf-xy9jaw)

### 365. Is a `finally` that reaches `goto`, `emit`, `spawn` or `kill` through a proc refused? (found 2026-11-11, review rv28 of ldh-interp, leaf `IBkQ65`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 4: (a)) — applied 2026-11-11 (leaves `ItxAsF` and `9sdZhS`; 04 §3 Revision 81, 08 Revision 81) — answered, see [11-answered-questions.md](11-answered-questions.md#365-is-a-finally-that-reaches-goto-emit-spawn-or-kill-through-a-proc-refused-found-2026-11-11-review-rv28-of-ldh-interp-leaf-ibkq65--ruled-2026-11-11-rulings--fifty-first-round-4-a--applied-2026-11-11-leaves-itxasf-and-9sdzhs-04-3-revision-81-08-revision-81)

### 366. Does a trail stop when its slot is killed mid-statement by something other than its own `emit` or `kill`? (found 2026-11-11, review rv28 of ldh-interp, SUSPECTED, no probe) — ruled 2026-11-11 (rulings ▸ Fifty-first round 5: (a); not yet applied, leaf `j3Lh57`) — answered, see [11-answered-questions.md](11-answered-questions.md#366-does-a-trail-stop-when-its-slot-is-killed-mid-statement-by-something-other-than-its-own-emit-or-kill-found-2026-11-11-review-rv28-of-ldh-interp-suspected-no-probe--ruled-2026-11-11-rulings--fifty-first-round-5-a-not-yet-applied-leaf-j3lh57)

### 367. Is `(1 << c) == y` compared exactly? (found 2026-11-11, review rv28 of ldh-interp, SUSPECTED) — built as (a), provisionally (leaf `TYlzXN`, 04 §6 Revision 78; test `rv28_fixes::shifts::a_shift_compares_in_its_written_type, as renamed by leaf `Y9BjfP`` in crates/ldh-interp) — superseded 2026-11-11 (rulings ▸ Fifty-first round 7: the literal's type is written, so there is no context type to ask about; leaf `Y9BjfP`) — answered, see [11-answered-questions.md](11-answered-questions.md#367-is-1--c--y-compared-exactly-found-2026-11-11-review-rv28-of-ldh-interp-suspected--built-as-a-provisionally-leaf-tylzxn-04-6-revision-78-test-rv28_fixesshiftsa_shift_compares_in_its_written_type-as-renamed-by-leaf-y9bjfp-in-cratesldh-interp--superseded-2026-11-11-rulings--fifty-first-round-7-the-literals-type-is-written-so-there-is-no-context-type-to-ask-about-leaf-y9bjfp)

### 368. Are `v * v`, `v % 2` on a `v2`, and `b * 2` on a `bool` refused? (found 2026-11-11, review rv28 of ldh-check, SUSPECTED) — ruled 2026-11-11 (rulings ▸ Fifty-first round 6: (a), after a survey; not yet applied, leaf `6BdOqA`) — answered, see [11-answered-questions.md](11-answered-questions.md#368-are-v--v-v--2-on-a-v2-and-b--2-on-a-bool-refused-found-2026-11-11-review-rv28-of-ldh-check-suspected--ruled-2026-11-11-rulings--fifty-first-round-6-a-after-a-survey-not-yet-applied-leaf-6bdoqa)

### 380. What type is an untyped top-level `let` of literals, `let ONE = 1`? (found 2026-11-11, leaf `Y9BjfP`) — ruled 2026-11-11 (rulings ▸ Fifty-second round 4: (a), its literal at each use) — answered, see [11-answered-questions.md](11-answered-questions.md#380-what-type-is-an-untyped-top-level-let-of-literals-let-one--1-found-2026-11-11-leaf-y9bjfp--ruled-2026-11-11-rulings--fifty-second-round-4-a-its-literal-at-each-use)

### 381. What does a saturating operation on literals alone saturate in, `r = 250 +| 10`? (found 2026-11-11, review rv29 F8, leaf `Y9BjfP`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 9: it saturates, in the smallest type both literals fit, neither option as written) — applied 2026-11-11 (leaf `ZR44pw`; 04 §6 Revision 80, 08 Revision 78) — answered, see [11-answered-questions.md](11-answered-questions.md#381-what-does-a-saturating-operation-on-literals-alone-saturate-in-r--250--10-found-2026-11-11-review-rv29-f8-leaf-y9bjfp--ruled-2026-11-11-rulings--fifty-first-round-9-it-saturates-in-the-smallest-type-both-literals-fit-neither-option-as-written--applied-2026-11-11-leaf-zr44pw-04-6-revision-80-08-revision-78)

### 382. Is a fixed-point literal shifted by a literal count exact? (found 2026-11-11, leaf `Y9BjfP`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 10: (a)) — applied 2026-11-11 (leaf `ZR44pw`; 04 §6 Revision 80, 08 Revision 78) — answered, see [11-answered-questions.md](11-answered-questions.md#382-is-a-fixed-point-literal-shifted-by-a-literal-count-exact-found-2026-11-11-leaf-y9bjfp--ruled-2026-11-11-rulings--fifty-first-round-10-a--applied-2026-11-11-leaf-zr44pw-04-6-revision-80-08-revision-78)

### 383. Can a pool subscript be none, `bs[0]`? (found 2026-11-11, review rv29 of ldh-check, SUSPECTED, leaf `Sz1FbC`) — ruled 2026-11-11 (rulings ▸ Fifty-first round 11: (a), an optional access everywhere, with optional chaining, round item 12; not yet applied, leaf `munIAl`) — answered, see [11-answered-questions.md](11-answered-questions.md#383-can-a-pool-subscript-be-none-bs0-found-2026-11-11-review-rv29-of-ldh-check-suspected-leaf-sz1fbc--ruled-2026-11-11-rulings--fifty-first-round-11-a-an-optional-access-everywhere-with-optional-chaining-round-item-12-not-yet-applied-leaf-munial)

### 384. The hard line on mixed-type arithmetic: what exactly? (rulings ▸ Fifty-first round 8, 2026-11-11; survey first, leaf `3uMXtv`) — ruled 2026-11-11 (rulings ▸ Fifty-second round 1 to 4 and 9) — answered, see [11-answered-questions.md](11-answered-questions.md#384-the-hard-line-on-mixed-type-arithmetic-what-exactly-rulings--fifty-first-round-8-2026-11-11-survey-first-leaf-3umxtv--ruled-2026-11-11-rulings--fifty-second-round-1-to-4-and-9)

### 390. Is a mix of `&`, `^` and `|` without parentheses refused? (found 2026-11-11, leaf `5cLxUf`) — ruled 2026-11-11 (rulings ▸ Fifty-second round 6: (a)) — answered, see [11-answered-questions.md](11-answered-questions.md#390-is-a-mix-of---and--without-parentheses-refused-found-2026-11-11-leaf-5clxuf--ruled-2026-11-11-rulings--fifty-second-round-6-a)

### 391. Lending through a chain: is `inc(&b?.hp)` refused? (found 2026-11-11, review rv31 F5, leaf `iszpwA`) — built as (a)

`&b?.hp` passed to an `inout` parameter was typed as the plain `u8` and accepted, though there is no `hp` to lend when `b` is none. The optional-chaining design's P7 covers `=` and compound writes through a chain (they do nothing when it is none), not a lend. Options: (a) **refuse it**, D-OPTIONAL-RESULT `b?.hp may be none, so it cannot be lent to inc`, remedy `unwrap it: if let b { inc(&b.hp) }`; (b) skip the call when the chain is empty, as a write through one does nothing (Swift's `inc(&b?.hp)` with an optional base is a compile error, so (b) would be LoadHigh's own). **Recommendation: (a)**: it is the design's P6 reading (a call is not cancelled by one of its arguments), and `if let b` is one line; (b) can come later without breaking a program. Built as (a) on 2026-11-11 pending Ben's ruling (chain_misuse.rs ▸ lent_through_chain; 03 ▸ Optional references, Revision 83; 08 Revision 87).

### 392. What does `kill` of an optional reference do, `kill bs[0]` or `kill c` with `c: Ball?`? (found 2026-11-11, review rv31, SUSPECTED, leaf `iszpwA`)

Both check clean, as does `kill b?.target`, and no part says what killing none does. Options: (a) refuse it, D-OPTIONAL-UNCHECKED at the reference, remedy `unwrap it: if let b = bs[0] { kill b }`; (b) allow it, killing none does nothing, as a write through an empty chain does (design ▸ P7). **Recommendation: (a)**: `kill` is a statement with an effect, like a proc call taking the actor, which P6 keeps behind `if let`; and a game that kills an empty slot by mistake is the bug a test should catch (P4's reason). Not built: neither ldh-check nor 04 has a rule yet.
