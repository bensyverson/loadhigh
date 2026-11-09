; Spike S2: patterns.md Errata 8's case (programs.py ▸ R19_SCENES), kinds
; shared by a scene with a suspend site (A, where L suspends others) and a
; scene without one (B), lowered from spikes/patterns.md with
; spikes/s1/include/cw.inc's shapes. Each row used is named by its patterns.md
; id; code that is not a row is the runtime's (§10: the spawn, the phase-5
; lifecycle and the scene change, reduced to this program's slots) and says
; so. The runtime is r19.inc's, copied.
;
; The including main.asm sets PROG:
;   1 as Errata 8 lowers it: wSuspend and wRaisedH are program-fixed, outside
;     the scene union; K8's dispatch is per scene, reached from K's shared
;     code through the scene's vector `wEmitGo`; A's dispatch carries the
;     freeze test and the mark, B's neither; RAISE_UNMARK runs in A only,
;     the one scene whose dispatch can mark.
;   2 as the review read Errata 7: one dispatch, K's own code, carrying A's
;     freeze test and mark into B; wSuspend and wRaisedH in A's scene record
;     (Errata 7's "in the scene record"; §9's "in the scene union"), where B
;     keeps its fields x and y; RAISE_UNMARK in A only ("a scene with a
;     suspend site"). The calibration, which must diverge: in B the mark
;     writes B's y.
;
; Each owner sits at the same address in both scenes' arms of the union, so
; one layout file serves both ROMs and PROG 2's shared dispatch enters the
; right slot; only the suspension words' placement differs.
;
; One tick per frame: wait for LY 144, phase 1 reads the pad, phase 3 walks
; the current scene, RAISE_UNMARK in A, phase 5 applies kills, makes spawns
; live, then applies a pending `goto`; then wTicks (u32) += 1 as the tick's
; last write, the oracle's stop.

DEF rP1 EQU $FF00
DEF rLY EQU $FF44
DEF BTN_A EQU 0
DEF BTN_SELECT EQU 2
DEF BTN_START EQU 3
DEF RST_JPHL EQU $08

INCLUDE "cw.inc"

DEF E8 EQU PROG == 1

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
IF E8
; Errata 8: the suspension words are program-fixed, outside the scene union,
; since code shared by both scenes (K's handler and walk) addresses them.
wSuspend:: db           ; §9 ▸ Suspension: one bit per suspend site
wRaisedH:: ds 2         ; K8 raise's chain head (idle $FFFF)
wEmitGo:: ds 3          ; K8: `jp` the current scene's dispatch for `go`
ENDC
wEnd::

; The scene union: one arm per scene, each owner on a 16-byte boundary.
; A: +0 id, (PROG 2: +1 wSuspend, +2 wRaisedH), +4 main R.
; B: +0 id, +1 x, +2 y (u16), +4 main R.
DEF SC_MAIN EQU 4
DEF SB_X EQU 1
DEF SB_Y EQU 2
DEF LK_PRESS EQU 14     ; L: `on press a`, an R record (its body yields)
DEF JK_GO EQU 16        ; J: `on go`, a T record after its link at +14
DEF SITE EQU %00000001  ; L's suspend site: bit 0
DEF SITE_BIT EQU 0
SECTION "r19s union", WRAM0, ALIGN[8]
wUnion::
wSceneRec:: db
IF E8
	ds 3
ELSE
wSuspend:: db           ; Errata 7 as read: in A's scene record
wRaisedH:: ds 2
ENDC
	ds 12
wK:: ds 16              ; K: no record (its handler never waits)
wL:: ds 16              ; L (A only)
wJ:: ds 20              ; J: link +14, `on go` T record +16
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
IF E8
	ld a, $FF           ; Errata 7: the chain's head starts empty; Errata 8:
	ld [wRaisedH + 1], a ; set once, since RAISE_UNMARK leaves it so
	ld a, $C3           ; `jp nn`
	ld [wEmitGo], a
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
	jr .g
.b
	P5_SLOT wK
	P5_SLOT wJ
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
; Runtime (§10's scene change, reduced): A = the scene. The union cleared
; (Errata 8: and wSuspend with it, which now lies outside it; wRaisedH is
; $FFFF here already, since RAISE_UNMARK has run), then the new scene's
; records initialized, the dispatch vector set (Errata 8), and its main's
; first block run, as the interpreter's start_scene does.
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
IF E8
	ld [wSuspend], a
ENDC
	ld a, c
	ld [wSceneRec], a   ; +0 the scene id
	ld de, wSceneRec
	and a
	jr nz, .b
IF E8
	ld a, LOW(EmitGoA)
	ld [wEmitGo + 1], a
	ld a, HIGH(EmitGoA)
	ld [wEmitGo + 2], a
ELSE
	ld a, $FF           ; Errata 7 §10: a new scene's wRaisedH starts $FFFF
	ld [wRaisedH], a
	ld [wRaisedH + 1], a
ENDC
	jp ScnAMain
.b
IF E8
	ld a, LOW(EmitGoB)
	ld [wEmitGo + 1], a
	ld a, HIGH(EmitGoB)
	ld [wEmitGo + 2], a
ENDC
	ld a, 6             ; x: u8 = 6 (y: u16 = 0, cleared)
	ld [wSceneRec + SB_X], a
	jp ScnBMain

Phase3:
	ld a, [wScene]
	and a
	jp z, Phase3A
	jp Phase3B

; ================================================================ scene A
; scene A { on press select { goto B }
;           main { spawn K; spawn L; spawn J; loop { yield } } }
; The first walk: CW_SUSP at the top, and CW_SUSP at the statement after L's
; slot, which holds the site; J, whose record K8 raise can reach, lies later,
; so the test jumps into the second walk at J (Errata 6).
Phase3A:
	ld a, [wSuspend]    ; CW_SUSP
	and a
	jp nz, Phase3AS
	ld de, wSceneRec
	ON_PRESS BTN_SELECT, ScnASelect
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
ScnALoop:
	T7_ SC_MAIN, ScnALoop

; K8's dispatch for `go` in A: J lies ahead of K (static), behind K8's freeze
; test (A has a suspend site that can freeze J) and slot test, then the idle
; test (its T record's resume hi), the entry and the raise, which marks.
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
	EMIT_RAISE_M JK_GO
.s
	pop de
	ret

; ================================================================ scene B
; scene B { x: u8 = 6; y: u16 = 0
;           every frame { by = y }
;           on press start { goto A }
;           main { spawn K; spawn J; loop { yield } } }
; No suspend site: no CW_SUSP, no second walk, no RAISE_UNMARK.
Phase3B:
	ld de, wSceneRec
	CW_D ScnBEvery
	ON_PRESS BTN_START, ScnBStart
	CW_R SC_MAIN
	CW_SLOT wK, KWalk
	CW_SLOT wJ, JWalk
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
ScnBLoop:
	T7_ SC_MAIN, ScnBLoop

IF E8
; K8's dispatch for `go` in B: no suspend site, so no freeze test, and a raise
; with no mark (EMIT_RAISE): nothing in B can freeze J's turn, so CW_T takes
; the count back there.
EmitGoB:
	push de
	EMIT_SLOT wJ, .s
	ld de, wJ
	A1K JK_GO + 2
	ld a, [hl]
	and a
	jr nz, .s
	call JGo
	EMIT_RAISE JK_GO
.s
	pop de
	ret
ENDC

; ================================================================ the kinds
; Shared by both scenes: each kind's walk and handlers are one copy in ROM0.
; actor K { on press a { emit go } }
KWalk:
	ON_PRESS BTN_A, KPressA
	ret
KPressA:
.v                      ; (r19_cost.py: K8 through the scene's vector)
IF E8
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
