; Spike S2: patterns.md Errata 8's to 10's cases (programs.py ▸ R19_SCENES and
; the cases built on it), kinds shared by a scene with a suspend site (A,
; where L suspends others) and a scene without one (B), lowered from
; spikes/patterns.md with spikes/s1/include/cw.inc's shapes. Each row used is
; named by its patterns.md id; code that is not a row is the runtime's (§10:
; the spawn, phase 4, the phase-5 lifecycle and the scene change, reduced to
; this program's slots) and says so. The runtime is r19.inc's, copied.
;
; The including main.asm sets PROG, a program and a lowering:
;   1 r19-scenes, Errata 9 (and 10). Every emitter of `go` lies ahead of J, so no
;     dispatch compares the emitter's position, and the code is Errata 8's:
;     wSuspend and wRaisedH program-fixed, outside the scene union; K8's
;     dispatch per scene, reached from K's shared code through the vector
;     `wEmitGo`; A's dispatch carries the freeze test and the mark, B's
;     neither; RAISE_UNMARK in A only, the one scene whose dispatch can mark.
;   2 r19-scenes as the review read Errata 7: one dispatch, K's own code,
;     carrying A's freeze test and mark into B; wSuspend and wRaisedH in A's
;     scene record (Errata 7's "in the scene record"; §9's "in the scene
;     union"), where B keeps its fields x and y; RAISE_UNMARK in A only. The
;     calibration, which must diverge: in B the mark writes B's y.
;   3 r19-scenes, Errata 9 without the scene change's clear of wSuspend: the
;     calibration for r19-sw, whose goto lands while L's bit is set.
;   4 r19-vec, Errata 9: B's dispatch also enters scene B's `on go`.
;   5 r19-vec with B's vector never written, so B runs A's dispatch: the
;     calibration that observes the vector.
;   6 r19-m, Errata 9: M (after J, in B) emits `go` too, so B's dispatch
;     compares the emitter's position, wEmitPos, before J's raise.
;   7 r19-m, Errata 8: one dispatch per scene and event, whose raise is fixed
;     at compile time from K's side of J, so M's entry is raised too.
;   8 r19-nest, Errata 9: M emits `ping`, and scene B's `on ping` emits `go`
;     inside it; the inner emit stores no position and inherits M's.
;   9 r19-nest, Errata 8: the inner emit is scene code, "always ahead".
;  10 r19-hit, Errata 9: H's `on hit J` emits `go` in phase 4 and stores
;     the phase-4 position, so A's dispatch neither raises nor marks.
;  11 r19-hit, Errata 8: A's one dispatch raises and marks in phase 4,
;     after RAISE_UNMARK.
;  12 r19-start, Errata 10: scene B's main emits `go` in its first block,
;     which runs at the main's first turn and stores the main's number, so
;     B's dispatch does not raise the scene's `on go` (behind it).
;  13 r19-start, with this include's earlier runtime: the first block run in
;     the scene change, nothing stored, so its emit reads a stale position
;     (K's, after K emitted in A). The calibration.
;  14 r19-start, the earlier runtime with 0 stored first (the review's patch).
;
; Every PROG but 13 and 14 starts a scene's main at its first turn (Errata
; 10); until Errata 10 they ran its first block in the scene change.
;
; Each owner sits at the same address in both scenes' arms of the union, so
; one layout file serves both scenes and PROG 2's shared dispatch enters the
; right slot; only the rule differs between ROMs of one program.
;
; One tick per frame: wait for LY 144, phase 1 reads the pad, phase 3 walks
; the current scene, RAISE_UNMARK in A, phase 4 (r19-hit), phase 5 applies
; kills, makes spawns live, then applies a pending `goto`; then wTicks (u32)
; += 1 as the tick's last write, the oracle's stop.

DEF rP1 EQU $FF00
DEF rLY EQU $FF44
DEF BTN_A EQU 0
DEF BTN_B EQU 1
DEF BTN_SELECT EQU 2
DEF BTN_START EQU 3
DEF RST_JPHL EQU $08

INCLUDE "cw.inc"

DEF E7 EQU PROG == 2
DEF E8 EQU PROG == 7 || PROG == 9 || PROG == 11
DEF E9 EQU !E7 && !E8
DEF FIXED EQU !E7               ; Errata 8 and 9: program-fixed words, the vector
DEF NOCLR EQU PROG == 3
DEF STALE EQU PROG == 5
DEF VEC EQU PROG == 4 || PROG == 5
DEF M_ON EQU PROG >= 6 && PROG <= 9
DEF NEST EQU PROG == 8 || PROG == 9
DEF HIT EQU PROG == 10 || PROG == 11
DEF CMP_A EQU E9 && HIT         ; A's dispatch: K (ahead of J) and phase 4 emit `go`
DEF CMP_B EQU E9 && M_ON        ; B's: K (ahead of J) and M (behind it)
DEF ST EQU PROG >= 12 && PROG <= 14 ; r19-start: B's main emits in its first block
; Errata 10: a scene's main's first block runs at the main's first turn, in
; the scene's first tick (04 §3 ▸ Lifecycle; the interpreter's start_scene
; makes the generator and its first turn steps it). Until Errata 10 this
; include ran it in the scene change itself (phase 5, or before tick 0),
; which PROG 13 and 14 keep as calibrations.
DEF EARLY EQU PROG == 13 || PROG == 14
DEF ST_MAIN EQU PROG == 12      ; main stores its own number, at its turn
DEF ST_ZERO EQU PROG == 14      ; the review's patch to the early run: 0 first
DEF CMP_SB EQU ST               ; B's dispatch compares before the scene's `on go` raise
DEF POSW EQU CMP_A || CMP_B || CMP_SB ; some dispatch reads wEmitPos

; Errata 9: walk positions, numbered in walk order where a compare needs
; them: a scene's own trails per scene, each kind's program-wide above
; every scene's. Errata 10: 0 is before every turn (a new scene's main's
; first block, run by the scene change).
DEF POS_START EQU 0
DEF POS_BPB EQU 3               ; scene B's `on press b` (r19-start)
DEF POS_BGO EQU 4               ; scene B's `on go`, a record a raise reaches
DEF POS_BMAIN EQU 5             ; scene B's main
DEF POS_K EQU 8                 ; K's `on press a`
DEF POS_J EQU 10                ; J's `on go`, the record a raise reaches
DEF POS_M EQU 11                ; M's `on press b`
DEF POS_P4 EQU $FF              ; phase 4: after every turn

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "rst08 jp hl", ROM0[$08]
	jp hl
; A resume label below $0100 would read as null (project/gotchas.md).
SECTION "low guard", ROM0[$09]
	ds $100 - $09, 0

DEF A_VISIBLE EQU 11
DEF A_FIELDS EQU 14

SECTION "r19s wram", WRAM0
wReady:: db
wTicks:: ds 4
wHeld:: db
wPressed:: db
wScene:: db             ; 0 A, 1 B
wNextScene:: db         ; a pending `goto`: 0 none, 1 A, 2 B (runtime)
wGy:: db                ; the program's vars, in programs.py order
wBy:: ds 2
IF HIT
wArm:: db
ENDC
IF FIXED
; Errata 8: the suspension words are program-fixed, outside the scene union,
; since code shared by both scenes (K's handler and walk) addresses them.
wSuspend:: db           ; §9 ▸ Suspension: one bit per suspend site
wRaisedH:: ds 2         ; K8 raise's chain head (idle $FFFF)
wEmitGo:: ds 3          ; K8: `jp` the current scene's dispatch for `go`
ENDC
IF POSW
wEmitPos:: db           ; Errata 9: the emitting trail's walk position
ENDC
wEnd::
IF FIXED
; Errata 9: RAISE_MARK steps from the head's high byte to its low with
; `dec l`, so the two share a page.
	ASSERT HIGH(wRaisedH) == HIGH(wRaisedH + 1), "wRaisedH crosses a page"
ENDC

; The scene union: one arm per scene, each owner on a 16-byte boundary.
; A: +0 id, (PROG 2: +1 wSuspend, +2 wRaisedH), +4 main R.
; B: +0 id, +1 x, +2 y (u16), +4 main R.
DEF SC_MAIN EQU 4
DEF SB_X EQU 1
DEF SB_Y EQU 2
DEF SC_GO EQU 6         ; B (r19-start): the scene's `on go`, a T record
DEF LK_PRESS EQU 14     ; L: `on press a`, an R record (its body yields)
DEF JK_GO EQU 16        ; J: `on go`, a T record after its link at +14
DEF SITE EQU %00000001  ; L's suspend site: bit 0
DEF SITE_BIT EQU 0
SECTION "r19s union", WRAM0, ALIGN[8]
wUnion::
wSceneRec:: db
IF FIXED
	ds 3
ELSE
wSuspend:: db           ; Errata 7 as read: in A's scene record
wRaisedH:: ds 2
ENDC
	ds 12
wK:: ds 16              ; K: no record (its handler never waits)
wL:: ds 16              ; L (A only)
wJ:: ds 20              ; J: link +14, `on go` T record +16
IF M_ON
	ds 12
wM:: ds 16              ; M (B only): no record
ENDC
IF HIT
	ds 12
wH:: ds 16              ; H (A only): no record (its `on hit` never waits)
ENDC
wUnionEnd::

; ---------------------------------------------------------------- runtime
SECTION "r19s", ROM0
Start:
	di
	ld sp, $E000
	xor a
	ld hl, wReady
	ld b, wEnd - wReady
.clr
	ld [hl+], a
	dec b
	jr nz, .clr
IF FIXED
	ld a, $FF           ; Errata 7: the chain's head starts empty; Errata 8:
	ld [wRaisedH + 1], a ; set once, since RAISE_UNMARK leaves it so
	ld a, $C3           ; Errata 9 states it: the vector's `jp nn` opcode,
	ld [wEmitGo], a     ; written once, since power-on WRAM is random
ENDC
	xor a
	call SceneStart     ; scene A, before tick 0
	ld a, 1
	ld [wReady], a
.tick
.notvb
	ldh a, [rLY]
	cp 144
	jr z, .notvb
.vb
	ldh a, [rLY]
	cp 144
	jr nz, .vb
	call Phase1
	call Phase3
	ld a, [wScene]      ; RAISE_UNMARK in A: the one scene that marks
	and a
	jr nz, .ume
.um
	RAISE_UNMARK
.ume
IF HIT
	call Phase4
ENDC
	call Phase5
	ld hl, wTicks
	inc [hl]
	jr nz, .tick
	inc hl
	inc [hl]
	jr nz, .tick
	inc hl
	inc [hl]
	jr nz, .tick
	inc hl
	inc [hl]
	jr .tick

; held: bits 0-3 A B Select Start, bits 4-7 Right Left Up Down (1 = down)
Phase1:
	ld a, $20
	ldh [rP1], a
	ldh a, [rP1]
	ldh a, [rP1]
	cpl
	and $0F
	swap a
	ld b, a
	ld a, $10
	ldh [rP1], a
	ldh a, [rP1]
	ldh a, [rP1]
	ldh a, [rP1]
	ldh a, [rP1]
	cpl
	and $0F
	or b
	ld b, a
	ld a, $30
	ldh [rP1], a
	ld a, [wHeld]
	cpl
	and b
	ld [wPressed], a
	ld a, b
	ld [wHeld], a
	ret

; Runtime (§10's __spawn, reduced): HL = the slot, A = the kind id. The slot
; is reserved (bit 7) until phase 5; its base is zeroed but for gen, and
; visible = 1. Returns HL = the slot.
SpawnAt:
	push hl
	or $80
	ld [hl+], a
	inc l               ; gen kept
	ld b, A_FIELDS - 2
	xor a
.z
	ld [hl+], a
	dec b
	jr nz, .z
	pop hl
	push hl
	ld a, l
	add A_VISIBLE
	ld l, a
	ld [hl], 1
	pop hl
	ret

; Runtime (§10's phase-5 pass, reduced): one slot.
MACRO P5_SLOT ; slot
	ld hl, \1
	ld a, [hl]
	bit 6, a
	jr z, .nk\@
	xor a
	ld [hl+], a
	inc [hl]
	jr .d\@
.nk\@
	res 7, [hl]
.d\@
ENDM

; A D `on press X` inline at its turn (CW_D, `on press b`).
MACRO ON_PRESS ; button bit, entry
	ld a, [wPressed]
	bit \1, a
	call nz, \2
ENDM

; A1 at k (§2).
MACRO A1K ; k
	ld h, d
	ld a, e
	add \1
	ld l, a
ENDM
; T7 on a record whose resume hi is at k (R: t; T: t + 2).
MACRO T7_ ; k, resume
	A1K \1
	ld [hl], HIGH(\2)
	inc l
	ld [hl], LOW(\2)
	ret
ENDM
; T10 on a record whose resume hi is at k.
MACRO T10_ ; k
	A1K \1
	ld [hl], 0
	ret
ENDM

; Runtime (§10's phase 5, reduced): kills, then spawns made live, then a
; pending `goto`: the old scene's slots are this program's whole union.
Phase5:
	ld a, [wScene]
	and a
	jr nz, .b
	P5_SLOT wK
	P5_SLOT wL
	P5_SLOT wJ
IF HIT
	P5_SLOT wH
ENDC
	jr .g
.b
	P5_SLOT wK
	P5_SLOT wJ
IF M_ON
	P5_SLOT wM
ENDC
.g
	ld a, [wNextScene]
	and a
	ret z
	dec a
	push af
	xor a
	ld [wNextScene], a
	pop af
	; fall through
; Runtime (§10's scene change, reduced): A = the scene. The union cleared,
; and (Errata 8, 9) wSuspend by its own store, since it lies outside the
; union, beside the vars; wRaisedH is $FFFF here already, since RAISE_UNMARK
; has run. Then the new scene's records initialized, its main's R record
; with its resume at the main's entry, and the dispatch vector set (Errata
; 8). Errata 10: the main's first block runs at the main's first turn, in
; the new scene's first tick (04 §3 ▸ Lifecycle: the new scene starts next
; tick), as the interpreter's does; until Errata 10 this said "and its main's
; first block run, as the interpreter's start_scene does", which was untrue
; (start_scene only makes the generator), and ran it here (EARLY keeps it).
SceneStart:
	ld [wScene], a
	ld c, a
	xor a
	ld hl, wUnion
	ld b, wUnionEnd - wUnion
.clr
	ld [hl+], a
	dec b
	jr nz, .clr
IF FIXED && !NOCLR
	ld [wSuspend], a
ENDC
IF ST_ZERO
	ld [wEmitPos], a    ; PROG 14: 0, before every turn, for the early-run
ENDC                    ; main's first block (the review's patch)
	ld a, c
	ld [wSceneRec], a   ; +0 the scene id
	ld de, wSceneRec
	and a
	jr nz, .b
IF FIXED
	ld a, LOW(EmitGoA)
	ld [wEmitGo + 1], a
	ld a, HIGH(EmitGoA)
	ld [wEmitGo + 2], a
ELSE
	ld a, $FF           ; Errata 7 §10: a new scene's wRaisedH starts $FFFF
	ld [wRaisedH], a
	ld [wRaisedH + 1], a
ENDC
	ld hl, ScnAMain
	jr .main
.b
IF FIXED && !STALE
	ld a, LOW(EmitGoB)
	ld [wEmitGo + 1], a
	ld a, HIGH(EmitGoB)
	ld [wEmitGo + 2], a
ENDC
	ld a, 6             ; x: u8 = 6 (y: u16 = 0, cleared)
	ld [wSceneRec + SB_X], a
	ld hl, ScnBMain
.main
IF EARLY
	jp hl               ; the first block run here, in the scene change
ELSE
	ld a, h             ; main's R record: its entry, run at its first turn
	ld [wSceneRec + SC_MAIN], a
	ld a, l
	ld [wSceneRec + SC_MAIN + 1], a
	ret
ENDC

Phase3:
	ld a, [wScene]
	and a
	jp z, Phase3A
	jp Phase3B

; ================================================================ scene A
; scene A { on press select { goto B }
;           (r19-hit: on press b { arm = 1 })
;           main { spawn K; spawn L; spawn J; (r19-hit: spawn H;) loop { yield } } }
; The first walk: CW_SUSP at the top, and CW_SUSP at the statement after L's
; slot, which holds the site; J, whose record K8 raise can reach, lies later,
; so the test jumps into the second walk at J (Errata 6). H has no trail.
Phase3A:
	ld a, [wSuspend]    ; CW_SUSP
	and a
	jp nz, Phase3AS
	ld de, wSceneRec
	ON_PRESS BTN_SELECT, ScnASelect
IF HIT
	ON_PRESS BTN_B, ScnAPressB
ENDC
	CW_R SC_MAIN
	CW_SLOT wK, KWalk
	CW_SLOT wL, LWalk
	ld a, [wSuspend]    ; CW_SUSP at the statement, a raisable record later
	and SITE
	jp nz, Phase3AS.j
	CW_SLOT wJ, JWalk
	ret

; The second walk: every trail of the first. The scene's trails and K are
; one run under the site's bit; L is the issuing script, with no other site
; to guard it on; J is under the guard, whose skip path takes back J's raise
; if it is marked (Errata 7).
Phase3AS:
	ld de, wSceneRec
	SUSP_GUARD 0, SITE, .g0e
	ON_PRESS BTN_SELECT, ScnASelect
IF HIT
	ON_PRESS BTN_B, ScnAPressB
ENDC
	CW_R SC_MAIN
	CW_SLOT wK, KWalk
.g0e
	CW_SLOT wL, LWalk
.j
	SUSP_GUARD 0, SITE, .u
	CW_SLOT wJ, JWalk
.je
	ret
.u
	RAISE_TAKE_TEST .je
	RAISE_TAKE_A wJ + JK_GO
	jr .je
	RAISE_UNMARK_ROUTINE

ScnASelect:
	ld a, 2             ; goto B: phase 5's (§10); the D handler ends
	ld [wNextScene], a
	ret

IF HIT
ScnAPressB:
	ld a, 1             ; arm = 1
	ld [wArm], a
	ret
ENDC

ScnAMain:
	ld hl, wK
	ld a, 1
	call SpawnAt
	ld hl, wL
	ld a, 2
	call SpawnAt
	ld hl, wL + LK_PRESS ; L's `on press a` idle resume: its edge block
	ld [hl], HIGH(LPressAE)
	inc l
	ld [hl], LOW(LPressAE)
	ld hl, wJ
	ld a, 3
	call SpawnAt        ; J's link and `on go` record start 0 and null
IF HIT
	ld hl, wH
	ld a, 5
	call SpawnAt
ENDC
ScnALoop:
	T7_ SC_MAIN, ScnALoop

; K8's dispatch for `go` in A: behind K8's freeze test (A has a suspend site
; that can freeze J) and slot test, then the idle test (its T record's resume
; hi), the entry and the raise, which marks. In r19-hit (Errata 9) the raise
; is behind the position compare, since K, ahead of J, and phase 4, after the
; walk, both emit `go` in A; elsewhere every emitter in A is K, and the raise
; is static.
EmitGoA:
	push de
	EMIT_FREEZE 0, SITE, .s
	EMIT_SLOT wJ, .s
	ld de, wJ
	A1K JK_GO + 2
	ld a, [hl]
	and a
	jr nz, .s
	call JGo
IF CMP_A
.c
	ld a, [wEmitPos]    ; Errata 9: J's turn is still to come this tick
	cp POS_J
	jr nc, .s
.ce
ENDC
	EMIT_RAISE_M JK_GO
.s
	pop de
	ret

IF HIT
; Runtime (§10's phase-4 pass, reduced to the one pair with an `on hit`):
; skipped while an `others` bit is set; F1's slot test on both slots, before
; each side (the side J -> H has no handler). Every actor is 8x8 at (0, 0)
; and nothing moves them, so every pair overlaps and the AABB test is left
; out. No freeze test: H's `on hit` reaches no site (§10, Errata 7).
Phase4:
	ld a, [wScene]
	and a
	ret nz              ; B has no `on hit`
	ld a, [wSuspend]
	and SITE
	ret nz
	EMIT_SLOT wJ, .x
	EMIT_SLOT wH, .x
	EMIT_SLOT wJ, .x
	EMIT_SLOT wH, .x
	ld a, [wArm]        ; `when arm == 1`
	cp 1
	jr nz, .x
	ld de, wH
	jp HHitJ
.x
	ret
ENDC

; ================================================================ scene B
; scene B { x: u8 = 6; y: u16 = 0
;           every frame { by = y }
;           on press start { goto A }
;           (r19-vec: on go { y += 1 })
;           (r19-nest: on ping { emit go })
;           main { spawn K; spawn J; (r19-m, r19-nest: spawn M;) loop { yield } } }
; No suspend site: no CW_SUSP, no second walk, no RAISE_UNMARK.
Phase3B:
	ld de, wSceneRec
	CW_D ScnBEvery
	ON_PRESS BTN_START, ScnBStart
IF ST
	ON_PRESS BTN_B, ScnBPressB
	CW_T SC_GO
ENDC
	CW_R SC_MAIN
	CW_SLOT wK, KWalk
	CW_SLOT wJ, JWalk
IF M_ON
	CW_SLOT wM, MWalk
ENDC
	ret

ScnBEvery:
	ld a, [wSceneRec + SB_Y]
	ld [wBy], a
	ld a, [wSceneRec + SB_Y + 1]
	ld [wBy + 1], a
	ret

ScnBStart:
	ld a, 1             ; goto A
	ld [wNextScene], a
	ret

ScnBMain:
	ld hl, wK
	ld a, 1
	call SpawnAt
	ld hl, wJ
	ld a, 3
	call SpawnAt
IF M_ON
	ld hl, wM
	ld a, 4
	call SpawnAt
ENDC
IF ST
	; r19-start: `emit go` in main's first block. Errata 10: the block runs
	; at main's first turn, so it stores main's number like any block at its
	; turn, behind the scene's `on go`. PROG 13 runs it in the scene change
	; with nothing stored (a stale position); PROG 14 there with 0 stored.
IF ST_MAIN
	ld a, POS_BMAIN
	ld [wEmitPos], a
ENDC
	ld de, wSceneRec
	call EmitGoB
ENDC
ScnBLoop:
	T7_ SC_MAIN, ScnBLoop

IF FIXED
; K8's dispatch for `go` in B: no suspend site, so no freeze test, and a raise
; with no mark (EMIT_RAISE): nothing in B can freeze J's turn, so CW_T takes
; the count back there. In r19-vec it first enters scene B's own `on go`, a
; D handler (the scene, first in the walk: no slot or idle test). In r19-m
; and r19-nest (Errata 9) the raise is behind the position compare, since K,
; ahead of J, and M, behind it, both emit `go` in B.
EmitGoB:
	push de
IF VEC
	ld de, wSceneRec
	call ScnBGo
ENDC
IF ST
	; r19-start: scene B's `on go`, a T record: the idle test, the entry,
	; and the raise behind the position compare, since the scene's `on press
	; b` (ahead), K (behind) and main's first block (0, ahead) emit `go`.
	; J's raise stays static: every emitter lies ahead of J.
	ld de, wSceneRec
	A1K SC_GO + 2
	ld a, [hl]
	and a
	jr nz, .sg
	call ScnBGoT
.c2
	ld a, [wEmitPos]
	cp POS_BGO
	jr nc, .sg
	EMIT_RAISE SC_GO
.sg
ENDC
	EMIT_SLOT wJ, .s
	ld de, wJ
	A1K JK_GO + 2
	ld a, [hl]
	and a
	jr nz, .s
	call JGo
IF CMP_B
.c
	ld a, [wEmitPos]    ; Errata 9: J's turn is still to come this tick
	cp POS_J
	jr nc, .s
.ce
ENDC
	EMIT_RAISE JK_GO
.s
	pop de
	ret
ENDC

IF ST
ScnBPressB:             ; scene B's `on press b { emit go }`, at its turn
	ld a, POS_BPB
	ld [wEmitPos], a
	call EmitGoB
	ret
ScnBGoT:                ; scene B's `on go { yield; gy += 1 }`
	T7_ SC_GO + 2, ScnBGoT1
ScnBGoT1:
	ld hl, wGy
	inc [hl]
	T10_ SC_GO + 2
ENDC

IF VEC
ScnBGo:                 ; scene B's `on go { y += 1 }`
	ld hl, wSceneRec + SB_Y
	inc [hl]
	ret nz
	inc l
	inc [hl]
	ret
ENDC

IF NEST
; K8's dispatch for `ping` in B, called directly: only M, which lives in B
; alone, emits it.
EmitPingB:
	push de
	ld de, wSceneRec
	call ScnBPing
	pop de
	ret
; scene B's `on ping { emit go }`: an event handler's entry block runs inside
; the emit that entered it, so (Errata 9) it stores no position and the
; compare reads M's. Scene code calls its scene's dispatch directly.
ScnBPing:
	call EmitGoB
	ret
ENDC

; ================================================================ the kinds
; Shared by both scenes: each kind's walk and handlers are one copy in ROM0.
; actor K { on press a { emit go } }
KWalk:
	ON_PRESS BTN_A, KPressA
	ret
KPressA:
IF POSW
	ld a, POS_K         ; Errata 9: a block at its own turn stores its
	ld [wEmitPos], a    ; position before its first emit
ENDC
.v                      ; (r19_cost.py: K8 through the scene's vector)
IF FIXED
	call wEmitGo        ; Errata 8: the current scene's dispatch
ELSE
	call EmitGoA        ; the review's reading: one dispatch, A's
ENDC
	ret

; actor L { on press a { suspend others { yield } } }
LWalk:
	CW_R LK_PRESS
	ret
LPressAE:               ; T9's edge block, `on press a`'s idle resume
	ld a, [wPressed]
	bit BTN_A, a
	ret z
	ld hl, wSuspend     ; T16: the site's own bit
	set SITE_BIT, [hl]
	T7_ LK_PRESS, LPressA1      ; the body's yield
LPressA1:
	ld hl, wSuspend     ; T16: the body's end clears only that bit
	res SITE_BIT, [hl]
	T7_ LK_PRESS, LPressAE      ; T11: back to the edge block

; actor J { on go { yield; gy += 1 } }
JWalk:
	CW_T JK_GO
	ret
JGo:
	T7_ JK_GO + 2, JGo1         ; T7 on a T record
JGo1:
	ld hl, wGy
	inc [hl]
	T10_ JK_GO + 2

IF M_ON
; actor M { on press b { emit go } }, or in r19-nest { emit ping }; declared
; after J, living in B only, so it calls B's dispatch directly (K8).
MWalk:
	ON_PRESS BTN_B, MPressB
	ret
MPressB:
IF POSW
	ld a, POS_M         ; Errata 9: M's position, behind J's
	ld [wEmitPos], a
ENDC
IF NEST
	call EmitPingB
ELSE
	call EmitGoB
ENDC
	ret
ENDC

IF HIT
; actor H { on hit J when arm == 1 { arm = 0; emit go } }, declared after J,
; living in A only; entered by phase 4 with DE = H.
HHitJ:
	xor a
	ld [wArm], a
IF POSW
	ld a, POS_P4        ; Errata 9: an `on hit` entry block runs in phase 4,
	ld [wEmitPos], a    ; after every turn
ENDC
	call EmitGoA
	ret
ENDC
