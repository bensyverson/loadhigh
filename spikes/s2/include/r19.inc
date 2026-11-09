; Spike S2: the Nineteenth round's cases (programs.py ▸ R19_SUSP, R19_KILL,
; R19_PRESS) lowered from spikes/patterns.md as re-frozen by Errata 5
; (2026-11-09), the compiled walk being spikes/s1/include/cw.inc. Each row
; used is named by its patterns.md id; code that is not a row is the
; runtime's (§10: the spawn, the phase-4 pass and the phase-5 lifecycle,
; reduced to these programs' slots) and says so. The runtime is r13.inc's.
;
; The including main.asm sets PROG:
;   1 r19-susp as Errata 5 lowers it: the second walk carries every trail,
;     each run of frozen trails under a CW_SUSP guard (a suspension ends at
;     the statement), and K8 tests the freeze bits before each entry.
;   2 r19-susp as Errata 4 lowered it: the second walk holds only the
;     issuer's script (the end from the next tick) and K8 has no freeze test:
;     the calibration, which must diverge.
;   3 r19-susp with Errata 5's walks but no K8 freeze test: must diverge, on
;     the emits alone.
;   4 r19-kill as Errata 5 lowers it: K8's and phase 4's slot test is F1's.
;   5 r19-kill with Errata 4's liveness test (K6's `add a` / `jr z` / `jr c`,
;     which passes a kill-pending slot): must diverge.
;   6 r19-press as Errata 5 lowers it: Late's `wait press` handler is a T
;     record, raised by K8 (the yield's branch) when the scene's emit enters it.
;   7 r19-press as Errata 4 lowered it (an R record, no raise): must diverge.
;   8 r19-freeze as Errata 7 lowers it (Errata 6 did, with its raise list,
;     until Errata 7): each raise marks its record (the link before it), the
;     first walk's test at the statement jumps into the second walk, and the
;     guard over Late takes back each marked record's raise when it skips, so
;     a record frozen in the tick an emit raised it is not late.
;   9 r19-freeze as Errata 5 lowered it (no raise list; the test at the
;     statement to the end): the calibration, which must diverge.
;  10 r19-owner as Errata 7 lowers it: the CW_SUSP owner test's skip path
;     takes back the skipped slot's raise, and K8's freeze test on W's `on
;     go` holds the site's own bit.
;  11 r19-owner as Errata 6 lowered it (the owner test skips with no take-back;
;     no freeze test, the only site being the entered script's own): must
;     diverge.
;  12 r19-self as Errata 7 lowers it (PROG 10's code, the leader in slot 0).
;  13 r19-self as Errata 6 lowered it (PROG 11's code): must diverge.
;
; One tick per frame: wait for LY 144, phase 1 reads the pad, phase 3 walks,
; phase 4 (r19-kill only) collides, phase 5 applies kills then makes spawns
; live, then wTicks (u32) += 1 as the tick's last write, the oracle's stop.

DEF rP1 EQU $FF00
DEF rLY EQU $FF44
DEF BTN_A EQU 0
DEF BTN_B EQU 1
DEF RST_JPHL EQU $08

INCLUDE "cw.inc"

; Errata 7's raise marks (8, 10, 12); Errata 6's raise list (11, 13).
DEF CHAIN EQU PROG == 8 || PROG == 10 || PROG == 12
DEF LIST6 EQU PROG == 11 || PROG == 13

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

SECTION "r19 wram", WRAM0
wReady:: db
wTicks:: ds 4
wHeld:: db
wPressed:: db
wScene:: db             ; one scene, id 0
wV0:: db                ; the program's vars, in programs.py order
wV1:: db
wV2:: db
wV3:: db
wV4:: db
wV5:: db
wV6:: db
wSuspend:: db           ; §9 ▸ Suspension: one bit per suspend site
wEnd::

DEF SC_MAIN EQU 1       ; the scene record: +0 id, +1 main (R)
SECTION "r19 scene", WRAM0, ALIGN[8]
wSceneRec:: ds 5         ; r19-freeze's has two records; the others' one
wRaisedH:: ds 2          ; Errata 7: the raise chain's head (idle $FFFF)

; ---------------------------------------------------------------- layouts
IF PROG <= 3
; r19-susp. Pre: two D handlers, 14 bytes. Mid: `every frame` D, `on press
; a` T at +14 (its body waits 3), `every frame` D: 18. Post: `every frame` D,
; `on ping` D, main T at +14: 18. The one suspend site has bit 0.
DEF wPreV EQUS "wV0"
DEF wMb EQUS "wV1"
DEF wMa EQUS "wV2"
DEF wPostV EQUS "wV3"
DEF wPt EQUS "wV4"
DEF wS EQUS "wV5"
DEF wPg EQUS "wV6"
DEF MK_PRESS EQU 14
DEF PK_MAIN EQU 14
DEF SITE EQU %00000001
DEF SITE_BIT EQU 0
SECTION "r19 actors", WRAM0, ALIGN[8]
wActors::
wPre:: ds 14
wMid:: ds 18
wPost:: ds 18
wActorsEnd::
ELIF PROG <= 5
; r19-kill. Mortal: id at +14, `every frame` D, `on ping` D, `on hit` D: 15
; bytes. Caller: `on press a` D: 14.
DEF wVictim EQUS "wV0"
DEF wHv EQUS "wV1"
DEF wPinged EQUS "wV2"
DEF wHits EQUS "wV3"
DEF M_ID EQU 14
DEF M_SIZE EQU 15
SECTION "r19 actors", WRAM0, ALIGN[8]
wActors::
wMs:: ds 3 * M_SIZE
wCaller:: ds 14
wActorsEnd::
DEF MS0 EQUS "wMs"
DEF MS1 EQUS "(wMs + M_SIZE)"
DEF MS2 EQUS "(wMs + 2 * M_SIZE)"
ELIF PROG <= 7
; r19-press. Early: `on back` R at +14: 16 bytes. Late: `on go` (g) at +14,
; T in PROG 6 (an emit enters it ahead and it can reach `wait press`), R in
; PROG 7 with +16..17 unused, so the layouts align; `on go` (u) R at +18 (its
; only wait is `wait until`); `on press b` D: 20.
DEF wG EQUS "wV0"
DEF wU EQUS "wV1"
DEF wE EQUS "wV2"
DEF wFlag EQUS "wV3"
DEF EK_BACK EQU 14
DEF LK_G EQU 14
IF PROG == 6
DEF LK_G_RES EQU LK_G + 2   ; a T record's resume hi
ELSE
DEF LK_G_RES EQU LK_G
ENDC
DEF LK_U EQU 18
SECTION "r19 actors", WRAM0, ALIGN[8]
wActors::
wEarly:: ds 16
wLate:: ds 20
wActorsEnd::
ELIF PROG <= 9
; r19-freeze. The scene record: +0 id, +1 `on press a` R (its only wait is the
; body's yield), +3 main R. Late: `every frame` D; three `on go`s, each a T
; record (an emit enters it ahead and it can reach a yield, a `wait N` or a
; `wait press`) at +16, +22, +28, each after its Errata 7 link (+14, +20,
; +26; unused in PROG 9, so the layouts align): 32 bytes. The one suspend
; site has bit 0.
DEF wGy EQUS "wV0"
DEF wGw EQUS "wV1"
DEF wGp EQUS "wV2"
DEF wC EQUS "wV3"
DEF SC_PRESS EQU 1
DEF SC_MAIN_F EQU 3
DEF LK_Y EQU 16
DEF LK_W EQU 22
DEF LK_P EQU 28
DEF SITE EQU %00000001
DEF SITE_BIT EQU 0
SECTION "r19 actors", WRAM0, ALIGN[8]
wActors::
wLate:: ds 32
wActorsEnd::
ELSE
; r19-owner (10, 11), r19-self (12, 13). W: lead at +14; `on go`, a T record
; (an emit enters it ahead and it can reach a yield and a `wait N`), at +17,
; after its Errata 7 link at +15 (unused in 11 and 13): 21 bytes. Pool ws: two
; slots. The one suspend site, a pooled `suspend others` in `on go`, has bit 0.
DEF wGy EQUS "wV0"
DEF wSus EQUS "wV1"
DEF W_LEAD EQU 14
DEF WK_GO EQU 17
DEF W_SIZE EQU 21
DEF SITE EQU %00000001
DEF SITE_BIT EQU 0
SECTION "r19 actors", WRAM0, ALIGN[8]
wActors::
wWs:: ds 2 * W_SIZE
wActorsEnd::
DEF W0 EQUS "wWs"
DEF W1 EQUS "(wWs + W_SIZE)"
SECTION "r19 owner", WRAM0, ALIGN[1]
wSuspOwner:: ds 2       ; T16: the issuing slot's base, one word in one page
IF LIST6
; Errata 6's raise list: at most one entry per record K8 raise can reach
SECTION "r19 raised", WRAM0, ALIGN[8]
wRaisedN:: db
wRaised:: ds 2 * 2
ENDC
ENDC

; ---------------------------------------------------------------- runtime
SECTION "r19", ROM0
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
	ld hl, wSceneRec
	ld [hl+], a
	ld [hl+], a
	ld [hl+], a
	ld [hl+], a
	ld [hl], a
	ld hl, wActors
	ld b, wActorsEnd - wActors
.clra
	ld [hl+], a
	dec b
	jr nz, .clra
IF CHAIN
	ld a, $FF           ; Errata 7: the chain's head starts empty
	ld [wRaisedH + 1], a
ENDC
IF PROG <= 7 || PROG >= 10
	ld hl, wSceneRec + SC_MAIN
ELSE
	ld hl, wSceneRec + SC_PRESS ; `on press a`'s idle resume: its edge block
	ld [hl], HIGH(ScnPressAE)
	inc l
	ld [hl], LOW(ScnPressAE)
	ld hl, wSceneRec + SC_MAIN_F
ENDC
	ld [hl], HIGH(ScnMain)
	inc l
	ld [hl], LOW(ScnMain)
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
.um                     ; (r19_cost.py)
IF CHAIN
	RAISE_UNMARK        ; Errata 7: after phase 3, this tick's marks cleared
ENDC
.ume
	call Phase4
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
; T6 on a T record at k: timer first, then `ret`.
MACRO T6_ ; k, resume, n
	A1K \1
	ld [hl], LOW(\3)
	inc l
	ld [hl], HIGH(\3)
	inc l
	ld [hl], HIGH(\2)
	inc l
	ld [hl], LOW(\2)
	ret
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
; K4: kill self; in a D handler, then `ret`.
MACRO K4_D
	ld a, [de]
	or $40
	ld [de], a
	ret
ENDM
; Errata 4's liveness test before an entry (K6's: a kill-pending slot passes).
MACRO K8_LIVE ; slot, skip label
	ld a, [\1]
	add a
	jr z, \2
	jr c, \2
ENDM
; The slot test before an emit's or phase 4's entry: Errata 5's (EMIT_SLOT,
; F1's test) or, in the calibrations, Errata 4's.
MACRO SLOT_TEST ; slot, skip label
IF PROG == 5 || PROG == 7
	K8_LIVE \1, \2
ELSE
	EMIT_SLOT \1, \2
ENDC
ENDM

; ================================================================ r19-susp
IF PROG <= 3
; scene S { on press b { emit ping }
;           main { spawn Pre; spawn Mid; spawn Post; loop { yield } } }
; The first walk: CW_SUSP at the top, and CW_SUSP at the statement after
; Mid's slot (phase 3's form) and after Mid's `on press a` (the kind walk's).
Phase3:
	ld a, [wSuspend]    ; CW_SUSP
	and a
	jp nz, Phase3S
	ld de, wSceneRec
	ON_PRESS BTN_B, ScnPressB
	CW_R SC_MAIN
	CW_SLOT wPre, PreWalk
	CW_SLOT wMid, MidWalk
.st                     ; (labels for r19_cost.py's spans)
	ld a, [wSuspend]    ; CW_SUSP at the statement
	and SITE
	jp nz, .end
.ste
	CW_SLOT wPost, PostWalk
.end
	ret

IF PROG != 2
; The second walk (Errata 5): every trail of the first, each run of trails
; the suspension freezes under a CW_SUSP guard tested at its turn, so the
; trails after Mid run in the tick its body ends. Mid's `on press a` is the
; issuing script: no other site can freeze it, so it has no guard.
Phase3S:
	ld de, wSceneRec
.g0
	SUSP_GUARD 0, SITE, .g0e
	ON_PRESS BTN_B, ScnPressB
	CW_R SC_MAIN
.g0e
	SUSP_GUARD 0, SITE, .g1e
	CW_SLOT wPre, PreWalk
.g1e
	CW_SLOT wMid, MidWalkS
.g2
	SUSP_GUARD 0, SITE, .g2e
.g2r
	CW_SLOT wPost, PostWalk
.g2e
	ret
MidWalkS:
	SUSP_GUARD 0, SITE, .a
	CW_D MidBefore
.a
	CW_T MK_PRESS
	SUSP_GUARD 0, SITE, .c
	CW_D MidAfter
.c
	ret
ELSE
; Errata 3's and 4's second walk: the issuing script's block alone (`ld de,
; n` for a single actor). With one site its guard on that site's bit always
; passes here, so it is left out.
Phase3S:
	ld de, wMid
	CW_T MK_PRESS
	ret
ENDC

ScnMain:
	ld hl, wPre
	ld a, 1
	call SpawnAt
	ld hl, wMid
	ld a, 2
	call SpawnAt
	ld a, l             ; `on press a`'s idle resume: its edge block, timer 0
	add MK_PRESS + 2
	ld l, a
	ld [hl], HIGH(MidPressE)
	inc l
	ld [hl], LOW(MidPressE)
	ld hl, wPost
	ld a, 3
	call SpawnAt
	ld a, l             ; main's record starts at its entry block
	add PK_MAIN + 2
	ld l, a
	ld [hl], HIGH(PostMain)
	inc l
	ld [hl], LOW(PostMain)
ScnLoop:
	T7_ SC_MAIN, ScnLoop

ScnPressB:
	jp EmitPing

; emit ping (K8's dispatch): Pre's and Post's `on ping`, D handlers (no idle
; test, no raise), each behind the freeze test (PROG 1; the scene has a
; suspend site, so a suspension can be active at an emit) and the slot test.
MACRO PING_ENTRY ; slot, entry[, label after the freeze test]
IF PROG == 1
	EMIT_FREEZE 0, SITE, .s\@
ENDC
IF _NARG > 2
\3:
ENDC
	SLOT_TEST \1, .s\@
	ld de, \1
	call \2
.s\@
ENDM
EmitPing:
	push de
.e0                     ; (r19_cost.py: .e0..e0f is Pre's freeze test)
	PING_ENTRY wPre, PrePing, .e0f
.e1
	PING_ENTRY wPost, PostPing
	pop de
	ret

; actor Pre { every frame { pre += 1 }  on ping { pg += 1 } }
PreWalk:
	CW_D PreEvery
	ret
PreEvery:
	ld hl, wPreV        ; B5
	inc [hl]
	ret
PrePing:
	ld hl, wPg
	inc [hl]
	ret

; actor Mid { every frame { mb += 1 }
;             on press a { suspend others { s += 1; emit ping; wait 3; emit ping; s += 1 } }
;             every frame { ma += 1 } }
MidWalk:
	CW_D MidBefore
	CW_T MK_PRESS
.st
	ld a, [wSuspend]    ; CW_SUSP at the statement, the kind walk's form
	and SITE
	ret nz
.ste
	CW_D MidAfter
	ret
MidBefore:
	ld hl, wMb
	inc [hl]
	ret
MidAfter:
	ld hl, wMa
	inc [hl]
	ret
; `on press a`, a waiting handler: its idle resume is T9's edge block.
MidPressE:
	ld a, [wPressed]
	bit BTN_A, a
	ret z
	ld hl, wSuspend     ; T16: the site's own bit
	set SITE_BIT, [hl]
	ld hl, wS           ; B5
	inc [hl]
	call EmitPing       ; K8
	T6_ MK_PRESS, MidPress1, 3
MidPress1:
	call EmitPing
	ld hl, wS
	inc [hl]
	ld hl, wSuspend     ; T16: the body's end clears only that bit
	res SITE_BIT, [hl]
	A1K MK_PRESS + 2    ; T11: a waiting `on press` returns to its edge block
	ld [hl], HIGH(MidPressE)
	inc l
	ld [hl], LOW(MidPressE)
	ret

; actor Post { every frame { post += 1 }  on ping { pg += 10 }
;              main { loop { wait 2; pt += 1 } } }
PostWalk:
	CW_D PostEvery
	CW_T PK_MAIN
	ret
PostEvery:
	ld hl, wPostV
	inc [hl]
	ret
PostPing:
	ld a, [wPg]         ; B3 with an imm
	add 10
	ld [wPg], a
	ret
PostMain:
	T6_ PK_MAIN, PostMain1, 2
PostMain1:
	ld hl, wPt
	inc [hl]
	T6_ PK_MAIN, PostMain1, 2

Phase4:
	ret                 ; no `on hit` handler in r19-susp

Phase5:
	P5_SLOT wPre
	P5_SLOT wMid
	P5_SLOT wPost
	ret

; ================================================================ r19-kill
ELIF PROG <= 5
; scene K { every frame { hits = 0 }  on press a { victim = 2 }  on press b { hv = 1 }
;           main { spawn Mortal(id: 1) in ms (and 2, 4); spawn Caller at (100, 100); loop { yield } } }
Phase3:
	ld de, wSceneRec
	CW_D ScnEvery
	ON_PRESS BTN_A, ScnPressA
	ON_PRESS BTN_B, ScnPressB
	CW_R SC_MAIN
	CW_SLOT MS0, MortalWalk
	CW_SLOT MS1, MortalWalk
	CW_SLOT MS2, MortalWalk
	CW_SLOT wCaller, CallerWalk
	ret

ScnEvery:
	ld a, 0             ; S6
	ld [wHits], a
	ret
ScnPressA:
	ld a, 2
	ld [wVictim], a
	ret
ScnPressB:
	ld a, 1
	ld [wHv], a
	ret

ScnMain:
FOR I, 3
	ld hl, wMs + I * M_SIZE
	ld a, 1
	call SpawnAt
	ld a, l
	add M_ID
	ld l, a
	ld [hl], (1 << I)   ; ids 1, 2, 4
ENDR
	ld hl, wCaller
	ld a, 2
	call SpawnAt
	ld a, 100           ; pos.x, pos.y = 100 (px: frac, lo, hi)
	ld [wCaller + 3], a
	ld [wCaller + 6], a
ScnLoop:
	T7_ SC_MAIN, ScnLoop

; actor Mortal { id: u8
;   every frame { if id == victim { kill } }       D; the walk's last trail
;   on ping { pinged += id }                        D, entered by emit only
;   on hit Mortal as o { hits += id; if id == hv { kill } } }  D, by phase 4
MortalWalk:
	CW_D MortalEvery
	ret
MortalEvery:
	A1K M_ID            ; L3
	ld a, [hl]
	ld b, a             ; C7 with a var
	ld a, [wVictim]
	ld c, a
	ld a, b
	cp c
	ret nz
	K4_D
MortalPing:
	A1K M_ID
	ld a, [hl]
	ld b, a             ; B3
	ld a, [wPinged]
	add b
	ld [wPinged], a
	ret
MortalHit:
	A1K M_ID
	ld a, [hl]
	ld b, a
	ld a, [wHits]
	add b
	ld [wHits], a
	A1K M_ID
	ld a, [hl]
	ld b, a
	ld a, [wHv]
	ld c, a
	ld a, b
	cp c
	ret nz
	K4_D

; actor Caller { on press a { emit ping } }
CallerWalk:
	ON_PRESS BTN_A, CallerPressA
	ret
; emit ping: Mortal's `on ping` (D) in each slot, in index order, behind the
; slot test. No suspend site in the scene, so no freeze test.
MACRO PING_SLOT ; slot[, label after the slot test]
	SLOT_TEST \1, .s\@
IF _NARG > 1
\2:
ENDC
	ld de, \1
	call MortalPing
.s\@
ENDM
CallerPressA:
	push de
.e0                     ; (r19_cost.py: slot 0 live, .e0..e0t; slot 1
	PING_SLOT MS0, .e0t     ; kill-pending at tick 5, .e1..e2)
.e1
	PING_SLOT MS1
.e2
	PING_SLOT MS2
	pop de
	ret

; Runtime (§10's phase-4 pass, reduced to the Mortal pairs, older first): an
; AABB test on the 8 by 8 boxes at the px integer's low byte (these actors sit
; in 0-255), then each side's `on hit` (D: no idle test; hT6 is not set, since
; the handler never reads `o`), each entry behind the slot test of both slots
; (Errata 5: F1's, so a pair with a slot killed this tick, in phase 3 or by
; the first side's handler, fires no further side).
MACRO OVERLAP_AXIS ; a byte, b byte, skip label
	ld a, [\1]
	ld hl, \2
	sub [hl]
	jr nc, .p\@
	cpl
	inc a
.p\@
	cp 8
	jr nc, \3
ENDM
MACRO HIT_PAIR ; slot a, slot b
	SLOT_TEST \1, .n\@
	SLOT_TEST \2, .n\@
	OVERLAP_AXIS \1 + 3, \2 + 3, .n\@
	OVERLAP_AXIS \1 + 6, \2 + 6, .n\@
	ld de, \1
	call MortalHit
	SLOT_TEST \1, .n\@
	SLOT_TEST \2, .n\@
	ld de, \2
	call MortalHit
.n\@
ENDM
Phase4:
	HIT_PAIR MS0, MS1
	HIT_PAIR MS0, MS2
	HIT_PAIR MS1, MS2
	ret

Phase5:
	P5_SLOT MS0
	P5_SLOT MS1
	P5_SLOT MS2
	P5_SLOT wCaller
	ret

; ================================================================ r19-press
ELIF PROG <= 7
; scene P { on press a { emit go; flag = 1 }
;           main { spawn Early; spawn Late; loop { yield } } }
Phase3:
	ld de, wSceneRec
	ON_PRESS BTN_A, ScnPressA
	CW_R SC_MAIN
	CW_SLOT wEarly, EarlyWalk
	CW_SLOT wLate, LateWalk
	ret

ScnMain:
	ld hl, wEarly
	ld a, 1
	call SpawnAt
	ld hl, wLate
	ld a, 2
	call SpawnAt
ScnLoop:
	T7_ SC_MAIN, ScnLoop

; emit go into Late, which lies ahead of the scene (static): `on go` (g),
; whose entry leaves a `wait press`, is raised in PROG 6 (EMIT_RAISE's
; yield branch, Errata 5); `on go` (u), whose entry can leave only a `wait
; until`, is not raised in either PROG.
ScnPressA:
	push de
	SLOT_TEST wLate, .x
	ld de, wLate
	A1K LK_G_RES        ; K8's idle test
	ld a, [hl]
	and a
	jr nz, .b0
	call LateGo
.r0                     ; (r19_cost.py: the raise after a `wait press`)
IF PROG == 6
	EMIT_RAISE LK_G
ENDC
.r0e
.b0
	A1K LK_U
	ld a, [hl]
	and a
	jr nz, .x
	call LateGoU
.x
	pop de
	ld a, 1             ; S6
	ld [wFlag], a
	ret

; actor Early { on back { e += 1; wait press b; e += 1 } }   R at +14
EarlyWalk:
	CW_R EK_BACK
	ret
EarlyBack:
	ld hl, wE
	inc [hl]
	T7_ EK_BACK, EarlyBackE     ; T9: T7 to the edge block, `ret`
EarlyBackE:
	ld a, [wPressed]
	bit BTN_B, a
	ret z
	ld hl, wE
	inc [hl]
	T10_ EK_BACK

; actor Late { on go { g += 1; wait press a; g += 1 }
;              on go { u += 1; wait until flag == 1; u += 1; flag = 0 }
;              on press b { emit back } }
LateWalk:
IF PROG == 6
	CW_T LK_G
ELSE
	CW_R LK_G
ENDC
	CW_R LK_U
	ON_PRESS BTN_B, LatePressB
	ret
LateGo:
	ld hl, wG
	inc [hl]
	T7_ LK_G_RES, LateGoE       ; T9 (on a T record, the resume at t + 2)
LateGoE:
	ld a, [wPressed]
	bit BTN_A, a
	ret z
	ld hl, wG
	inc [hl]
	T10_ LK_G_RES
LateGoU:
	ld hl, wU
	inc [hl]
	A1K LK_U            ; T8: T7's stores to b_c, then into b_c at once
	ld [hl], HIGH(LateGoUC)
	inc l
	ld [hl], LOW(LateGoUC)
LateGoUC:
	ld a, [wFlag]       ; C1
	cp 1
	jr z, .t            ; If(c, b, ret)
	ret
.t
	ld hl, wU
	inc [hl]
	ld a, 0             ; S6
	ld [wFlag], a
	T10_ LK_U
; emit back into Early, which the walk has passed (static): no raise.
LatePressB:
	push de
	SLOT_TEST wEarly, .x
	ld de, wEarly
	A1K EK_BACK
	ld a, [hl]
	and a
	jr nz, .x
	call EarlyBack
.x
	pop de
	ret

Phase4:
	ret

Phase5:
	P5_SLOT wEarly
	P5_SLOT wLate
	ret

; ================================================================ r19-freeze
ELIF PROG <= 9
; scene F { on press a { emit go; suspend others { yield } }
;           main { spawn Late; loop { yield } } }
; The first walk: CW_SUSP at the top, and CW_SUSP at the statement after the
; scene's `on press a`, which holds the site; the scene's main and Late follow.
Phase3:
	ld a, [wSuspend]    ; CW_SUSP
	and a
	jp nz, Phase3S
	ld de, wSceneRec
	CW_R SC_PRESS
.st                     ; (r19_cost.py)
	ld a, [wSuspend]    ; CW_SUSP at the statement
	and SITE
IF PROG == 8
	jp nz, Phase3S.g0   ; Errata 6, 7: a record K8 raise can reach lies later
ELSE
	jp nz, .end         ; Errata 5: to the end
ENDC
.ste
	CW_R SC_MAIN_F
	CW_SLOT wLate, LateWalk
.end
	ret

; The second walk: every trail of the first. The scene's `on press a` is the
; issuing script, with no other site to freeze it, so it has no guard; the
; main and Late each have one, tested at their turn.
Phase3S:
	ld de, wSceneRec
	CW_R SC_PRESS
.g0
	SUSP_GUARD 0, SITE, .g0e
	CW_R SC_MAIN_F
.g0e
.g1
IF PROG == 8
	SUSP_GUARD 0, SITE, .u1
ELSE
	SUSP_GUARD 0, SITE, .g1e
ENDC
	CW_SLOT wLate, LateWalk
.g1e
	ret
IF PROG == 8
; Errata 7: the guard's skip path over a run holding records K8 raise can
; reach takes back each one's raise if it is marked this tick (r19_cost.py:
; .u1..g1e at tick 5). Late is a single actor: its records' static addresses.
.u1
	RAISE_TAKE_TEST .g1e
	RAISE_TAKE_A wLate + LK_Y
	RAISE_TAKE_A wLate + LK_W
	RAISE_TAKE_A wLate + LK_P
	jr .g1e
	RAISE_UNMARK_ROUTINE
ENDC

ScnMain:
	ld hl, wLate
	ld a, 1
	call SpawnAt        ; Late's `on go` records start null
ScnLoop:
	T7_ SC_MAIN_F, ScnLoop

; `on press a`, a waiting handler: its idle resume is T9's edge block.
ScnPressAE:
	ld a, [wPressed]
	bit BTN_A, a
	ret z
	call EmitGo         ; K8
	ld hl, wSuspend     ; T16: the site's own bit
	set SITE_BIT, [hl]
	T7_ SC_PRESS, ScnPressA1    ; the body's yield
ScnPressA1:
	ld hl, wSuspend     ; T16: the body's end clears only that bit
	res SITE_BIT, [hl]
	T7_ SC_PRESS, ScnPressAE    ; T11: back to the edge block

; emit go into Late, which lies ahead of the scene (static): each `on go`
; behind K8's freeze test (the scene has a suspend site) and slot test, then
; the idle test (its T record's resume hi), the entry and the raise; in PROG 8
; the raise marks the record (Errata 7).
MACRO GO_ENTRY ; k, entry[, label before the raise, label after it]
	EMIT_FREEZE 0, SITE, .s\@
	SLOT_TEST wLate, .s\@
	ld de, wLate
	A1K \1 + 2
	ld a, [hl]
	and a
	jr nz, .s\@
	call \2
IF _NARG > 2
\3:
ENDC
IF PROG == 8
	EMIT_RAISE_M \1
ELSE
	EMIT_RAISE \1
ENDC
IF _NARG > 2
\4:
ENDC
.s\@
ENDM
EmitGo:
	push de
	GO_ENTRY LK_Y, LateGoY, .r0, .r0e   ; (r19_cost.py: the raise and mark after a yield)
	GO_ENTRY LK_W, LateGoW, .r1, .r1e   ; (and after a wait N)
	GO_ENTRY LK_P, LateGoP
	pop de
	ret

; actor Late { every frame { c += 1 }
;              on go { yield; gy += 1 }
;              on go { wait 2; gw += 1 }
;              on go { wait press b; gp += 1 } }
LateWalk:
	CW_D LateEvery
	CW_T LK_Y
	CW_T LK_W
	CW_T LK_P
	ret
LateEvery:
	ld hl, wC
	inc [hl]
	ret
LateGoY:
	T7_ LK_Y + 2, LateGoY1      ; T7 on a T record
LateGoY1:
	ld hl, wGy
	inc [hl]
	T10_ LK_Y + 2
LateGoW:
	T6_ LK_W, LateGoW1, 2
LateGoW1:
	ld hl, wGw
	inc [hl]
	T10_ LK_W + 2
LateGoP:
	T7_ LK_P + 2, LateGoPE      ; T9: T7 to the edge block, `ret`
LateGoPE:
	ld a, [wPressed]
	bit BTN_B, a
	ret z
	ld hl, wGp
	inc [hl]
	T10_ LK_P + 2

Phase4:
	ret

Phase5:
	P5_SLOT wLate
	ret

; ================================================================ r19-owner, r19-self
ELSE
; pool ws: W[2]
; scene F { on press a { emit go }
;           main { spawn W(lead) in ws; spawn W(lead) in ws; loop { yield } } }
; The first walk: CW_SUSP at the top. The scene's `on press a`, a D handler
; that reaches W's site only through its emit, is followed by the test at the
; statement into the second walk (Errata 5's emit-reached form); W's slot 0,
; which holds the site, by the test into the second walk too, since slot 1's
; record, which K8 raise can reach, lies later (Errata 6). Slot 1 is the
; walk's last, and `on go` its kind walk's last trail, so neither needs one.
Phase3:
IF LIST6
	RAISE_CLEAR         ; Errata 6: this tick's raise list starts empty
ENDC
	ld a, [wSuspend]    ; CW_SUSP
	and a
	jp nz, Phase3S
	ld de, wSceneRec
	ON_PRESS BTN_A, ScnPressA
	ld a, [wSuspend]    ; CW_SUSP at the statement, emit-reached
	and SITE
	jp nz, Phase3S.g1
	CW_R SC_MAIN
	CW_SLOT W0, WWalk
	ld a, [wSuspend]    ; CW_SUSP at the statement, a record later
	and SITE
	jp nz, Phase3S.w1
	CW_SLOT W1, WWalk
	ret

; The second walk: every trail of the first. The scene's trails are frozen
; by the site's bit; W's `on go` is the issuing script, with no other site to
; guard it on, so each slot visits it behind the CW_SUSP owner test.
Phase3S:
	ld de, wSceneRec
	SUSP_GUARD 0, SITE, .g1
	ON_PRESS BTN_A, ScnPressA
.g1
	SUSP_GUARD 0, SITE, .g1e
	CW_R SC_MAIN
.g1e
	CW_SLOT W0, WWalkS
.w1
	CW_SLOT W1, WWalkS
	ret

WWalk:
	CW_T WK_GO
	ret
; The CW_SUSP owner test (Errata 5): the slot is the issuer, or the site's bit
; is clear. Its skip path takes back the slot's raise in PROG 10 and 12
; (Errata 7); Errata 6's skipped with none (r19_cost.py: .ot..run for the
; issuer, .ot..skip for another slot, .skip..done for the take-back).
WWalkS:
.ot
	ld a, [wSuspend]
	and SITE
	jr z, .run
	ld hl, wSuspOwner
	ld a, [hl+]
	cp e
	jr nz, .skip
	ld a, [hl]
	cp d
	jr nz, .skip
.run
	CW_T WK_GO
	ret
.skip
IF CHAIN
	RAISE_TAKE_TEST .done
	RAISE_TAKE WK_GO
ENDC
.done
	ret
IF CHAIN
	RAISE_UNMARK_ROUTINE
ENDC

DEF LEAD0 EQU PROG >= 12   ; r19-self: the leader in slot 0
ScnMain:
	ld hl, W0
	ld a, 1
	call SpawnAt
	ld a, l             ; lead (S4 by the spawn's arguments)
	add W_LEAD
	ld l, a
	ld [hl], LEAD0
	ld hl, W1
	ld a, 1
	call SpawnAt
	ld a, l
	add W_LEAD
	ld l, a
	ld [hl], 1 - LEAD0
ScnLoop:
	T7_ SC_MAIN, ScnLoop

ScnPressA:
	jp EmitGo

; emit go into W's slots, which lie ahead of the scene (static): each behind
; K8's freeze test (Errata 7: FREEZE holds the site's own bit, the site being
; in the entered script; Errata 6 left that bit out, which left no bit, so no
; test) and slot test, then the idle test, the entry and the raise, which
; marks the record (Errata 7) or notes it in the list (Errata 6).
MACRO W_GO ; slot[, label before the raise, label after it]
IF CHAIN
	EMIT_FREEZE 0, SITE, .s\@
ENDC
	SLOT_TEST \1, .s\@
	ld de, \1
	A1K WK_GO + 2
	ld a, [hl]
	and a
	jr nz, .s\@
	call WGo
IF _NARG > 1
\2:
ENDC
IF CHAIN
	EMIT_RAISE_M WK_GO
ELSE
	EMIT_RAISE_L WK_GO
ENDC
IF _NARG > 1
\3:
ENDC
.s\@
ENDM
EmitGo:
	push de
	W_GO W0, .r0, .r0e      ; (r19_cost.py: r19-owner's follower, a yield)
	W_GO W1, .r1, .r1e      ; (and its leader, a wait 3)
	pop de
	ret

; actor W { lead: bool
;   on go { if lead { suspend others { wait 3 }; sus += 1; lead = false }
;           else { yield; gy += 1 } } }
WGo:
	A1K W_LEAD          ; T3 on a stored bool
	ld a, [hl]
	and a
	jr z, .f
	ld hl, wSuspOwner   ; T16, a pooled `others`: the owner first
	ld [hl], e
	inc l
	ld [hl], d
	ld hl, wSuspend     ; the site's own bit
	set SITE_BIT, [hl]
	T6_ WK_GO, WGo1, 3
.f
	T7_ WK_GO + 2, WGoY1        ; T7 on a T record
WGo1:
	ld hl, wSuspend     ; T16: the body's end clears only that bit
	res SITE_BIT, [hl]
	ld hl, wSus         ; B5
	inc [hl]
	A1K W_LEAD          ; S5
	ld [hl], 0
	T10_ WK_GO + 2
WGoY1:
	ld hl, wGy
	inc [hl]
	T10_ WK_GO + 2

Phase4:
	ret

Phase5:
	P5_SLOT W0
	P5_SLOT W1
	ret
ENDC
