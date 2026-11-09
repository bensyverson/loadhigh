; Spike S2: R13's order cases (programs.py ▸ R13_WAIT, R13_FOR, R13_WALK)
; lowered from spikes/patterns.md as re-frozen by Errata 4 (2026-11-09), the
; compiled walk being spikes/s1/include/cw.inc. Each row used is named by its
; patterns.md id; code that is not a row is the runtime's (§10: the spawn and
; the phase-5 lifecycle, reduced to these programs' slots) and says so.
;
; The including main.asm sets PROG:
;   1 r13-wait as Errata 4 lowers it: K8 raise (EMIT_RAISE) after an emit's
;     entry into a record ahead of the emitter; Late's yielding `on ping` is
;     a T record (§8: a handler entered ahead of the walk that yields).
;   2 r13-wait as Errata 3 lowered it (no raise): the calibration, which must
;     diverge (both the wait's and the yield's branch resume a tick early).
;   3 r13-for: F1's slot test, which skips a kill-pending slot.
;   4 r13-for with Errata 3's test (S7's convention 6: CW_POOL's `add a` /
;     `jr z` / `jr c`), which visits it: the calibration, must diverge.
;   5 r13-walk: CW_SLOT's Errata 4 test and CW_KILL after each trail that
;     can kill its own slot.
;   6 r13-walk with Errata 3's CW_SLOT and no CW_KILL: must diverge.
;   7 r13-walk with Errata 4's CW_SLOT but no CW_KILL: must diverge (a kill
;     in a slot's own trail), and agree on the kill through an emit.
;
; One tick per frame, as order.inc: wait for LY 144, phase 1 reads the pad,
; phase 3 walks, phase 5 applies kills then makes spawns live, then wTicks
; (u32) += 1 as the tick's last write, the boundary the oracle stops on.

DEF rP1 EQU $FF00
DEF rLY EQU $FF44
DEF BTN_A EQU 0
DEF BTN_B EQU 1
DEF BTN_START EQU 3
DEF RST_JPHL EQU $08

INCLUDE "cw.inc"

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "rst08 jp hl", ROM0[$08]
	jp hl
; A resume label below $0100 would read as null (project/gotchas.md).
SECTION "low guard", ROM0[$09]
	ds $100 - $09, 0

; Actor base (§8): kind, gen, pos.x px, pos.y px, frame, flip, pal, visible,
; anim, anim_t; kind fields from +14.
DEF A_VISIBLE EQU 11
DEF A_FIELDS EQU 14

SECTION "r13 wram", WRAM0
wReady:: db
wTicks:: ds 4
wHeld:: db
wPressed:: db
wScene:: db             ; one scene, id 0
wV0:: db                ; the program's vars, in programs.py order
wV1:: db
wV2:: db
wV3:: db
wForN:: db              ; F1's static count byte
wEnd::

; ---------------------------------------------------------------- layouts
IF PROG <= 2
; r13-wait. Scene record: +0 id, +1 main (R). Early: `on press b` D, `on back`
; T at +14. Late: `on ping` (b) T at +14, `on ping` (c) T at +18 (it yields
; and is entered ahead of the walk: T, not R), `on pong` T at +22, `on press
; start` D.
DEF wB EQUS "wV0"
DEF wC EQUS "wV1"
DEF wD EQUS "wV2"
DEF wE EQUS "wV3"
DEF SC_MAIN EQU 1
DEF EK_BACK EQU 14
DEF LK_B EQU 14
DEF LK_C EQU 18
DEF LK_D EQU 22
SECTION "r13 scene", WRAM0, ALIGN[8]
wSceneRec:: ds 3
SECTION "r13 actors", WRAM0, ALIGN[8]
wActors::
wEarly:: ds 18
wLate:: ds 26
wActorsEnd::
ELIF PROG <= 4
; r13-for. Mortal: id at +14, `every frame` D (no record): 15 bytes.
; Counter: `every frame` D: 14 bytes.
DEF wSeen EQUS "wV0"
DEF wIdsum EQUS "wV1"
DEF wVictim EQUS "wV2"
DEF SC_MAIN EQU 1
DEF M_ID EQU 14
DEF M_SIZE EQU 15
SECTION "r13 scene", WRAM0, ALIGN[8]
wSceneRec:: ds 3
SECTION "r13 actors", WRAM0, ALIGN[8]
wActors::
wMs:: ds 3 * M_SIZE
wCounter:: ds 14
wActorsEnd::
ELSE
; r13-walk. Mortal: id at +14, `on doom` D (not in the walk), three `every
; frame` D, main R at +15: 17 bytes.
DEF wAfter EQUS "wV0"
DEF wMains EQUS "wV1"
DEF wVictim EQUS "wV2"
DEF wLateV EQUS "wV3"
DEF SC_MAIN EQU 1
DEF M_ID EQU 14
DEF M_MAIN EQU 15
DEF M_SIZE EQU 17
SECTION "r13 scene", WRAM0, ALIGN[8]
wSceneRec:: ds 3
SECTION "r13 actors", WRAM0, ALIGN[8]
wActors::
wMs:: ds 3 * M_SIZE
wActorsEnd::
ENDC
DEF MS0 EQUS "wMs"

; ---------------------------------------------------------------- runtime
SECTION "r13", ROM0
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
	ld [hl], a
	ld hl, wActors
	ld b, wActorsEnd - wActors
.clra
	ld [hl+], a
	dec b
	jr nz, .clra
	; the scene's main record starts at its entry block (§8 ▸ Idle trail values)
	ld hl, wSceneRec + SC_MAIN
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
; visible = 1. Returns HL = the slot. Records are set by the caller.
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

; Runtime (§10's phase-5 pass, reduced): one slot. A kill-pending slot is
; freed (kind 0, gen + 1); a reserved one becomes live.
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

; The scene's `on press X` D handler, inline at its turn (CW_D, `on press b`).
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

; T6 on a T record at k: timer first (Errata 2), then `ret`.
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
; K4: kill self, then T10 on the issuing trail (in a D handler, `ret`).
MACRO K4_D
	ld a, [de]
	or $40
	ld [de], a
	ret
ENDM
; K8's entry into one waiting handler of the owner at DE: only while its
; record is null (resume hi at k + 2 for a T record).
MACRO K8_T ; k, entry[, raise label, end label] (labels for r13_cost.py)
	A1K \1 + 2
	ld a, [hl]
	and a
	jr nz, .busy\@
	call \2
IF _NARG > 2
\3:
ENDC
IF PROG == 1
	EMIT_RAISE \1
ENDC
IF _NARG > 3
\4:
ENDC
.busy\@
ENDM
; The single or slot's live test before an emit enters it (K8 enters live
; slots; a kill-pending slot is still live, K6).
MACRO K8_LIVE ; slot, skip label
	ld a, [\1]
	add a
	jr z, \2
	jr c, \2
ENDM
; Errata 3's CW_SLOT, for the calibrations: a kill-pending slot runs its turn.
MACRO CW_SLOT_E3 ; slot address, kind walk
	ld de, \1
	ld a, [de]
	add a
	jr z, .f\@
	jr c, .f\@
	call \2
.f\@
ENDM

; ================================================================ r13-wait
IF PROG <= 2
; scene W { on press a { emit ping }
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

; emit ping: Late's two `on ping` handlers, in declaration order (K8). Both
; records lie ahead of the scene in the walk (an actor after the scene:
; static), so PROG 1 raises each after its entry.
ScnPressA:
	K8_LIVE wLate, .out
	push de
	ld de, wLate
	K8_T LK_B, LatePingB, .rB, .eB
	K8_T LK_C, LatePingC, .rC, .eC
	pop de
.out
	ret

; actor Early { on press b { emit pong }  on back { e += 1; wait 2; e += 1 } }
EarlyWalk:
	ON_PRESS BTN_B, EarlyPressB
	CW_T EK_BACK
	ret

; emit pong into Late, which lies ahead of Early (kinds in declaration order).
EarlyPressB:
	K8_LIVE wLate, .out
	push de
	ld de, wLate
	K8_T LK_D, LatePong
	pop de
.out
	ret

EarlyBack:
	ld hl, wE           ; B5
	inc [hl]
	T6_ EK_BACK, EarlyBack1, 2
EarlyBack1:
	ld hl, wE
	inc [hl]
	T10_ EK_BACK + 2

; actor Late { on ping { b += 1; wait 2; b += 1 }
;              on ping { c += 1; yield; c += 1 }
;              on pong { d += 1; wait 3; d += 1 }
;              on press start { emit back } }
LateWalk:
	CW_T LK_B
	CW_T LK_C
	CW_T LK_D
	ON_PRESS BTN_START, LatePressStart
	ret

LatePingB:
	ld hl, wB
	inc [hl]
	T6_ LK_B, LatePingB1, 2
LatePingB1:
	ld hl, wB
	inc [hl]
	T10_ LK_B + 2

LatePingC:
	ld hl, wC
	inc [hl]
	T7_ LK_C + 2, LatePingC1   ; T7 on a T record: the resume at t + 2
LatePingC1:
	ld hl, wC
	inc [hl]
	T10_ LK_C + 2

LatePong:
	ld hl, wD
	inc [hl]
	T6_ LK_D, LatePong1, 3
LatePong1:
	ld hl, wD
	inc [hl]
	T10_ LK_D + 2

; emit back into Early, which the walk has passed: no raise in either PROG
; (the record is behind the emitter: static).
LatePressStart:
	K8_LIVE wEarly, .out
	push de
	ld de, wEarly
	A1K EK_BACK + 2
	ld a, [hl]
	and a
	jr nz, .busy
	call EarlyBack
.busy
	pop de
.out
	ret

Phase5:
	P5_SLOT wEarly
	P5_SLOT wLate
	ret

; ================================================================ r13-for
ELIF PROG <= 4
; scene F { on press a { victim = 2 }
;           main { spawn Mortal(id: 1) in ms (and 2, 4); spawn Counter; loop { yield } } }
Phase3:
	ld de, wSceneRec
	ON_PRESS BTN_A, ScnPressA
	CW_R SC_MAIN
	CW_SLOT MS0, MortalWalk
	CW_SLOT MS0 + M_SIZE, MortalWalk
	CW_SLOT MS0 + 2 * M_SIZE, MortalWalk
	CW_SLOT wCounter, CounterWalk
	ret

ScnPressA:
	ld a, 2             ; S6
	ld [wVictim], a
	ret

ScnMain:
	ld hl, MS0
	ld a, 1
	call SpawnAt
	ld a, l
	add M_ID
	ld l, a
	ld [hl], 1
	ld hl, MS0 + M_SIZE
	ld a, 1
	call SpawnAt
	ld a, l
	add M_ID
	ld l, a
	ld [hl], 2
	ld hl, MS0 + 2 * M_SIZE
	ld a, 1
	call SpawnAt
	ld a, l
	add M_ID
	ld l, a
	ld [hl], 4
	ld hl, wCounter
	ld a, 2
	call SpawnAt
ScnLoop:
	T7_ SC_MAIN, ScnLoop

; actor Mortal { id: u8  every frame { if id == victim { kill } } }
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
	ret nz              ; T2 into T11's D `ret`
	K4_D

; actor Counter { every frame { seen = 0; idsum = 0
;                               for k in ms { seen += 1; idsum += k.id } } }
CounterWalk:
	CW_D CounterEvery
	ret

CounterEvery:
	ld a, 0             ; S6 x 2
	ld [wSeen], a
	ld a, 0
	ld [wIdsum], a
.f0                     ; (r13_cost.py's span: the whole loop)
	FOR_INIT MS0, 3, wForN
.slot
IF PROG == 3
	FOR_TEST .step
ELSE
	ld a, [de]          ; Errata 3 (S7's convention 6): visits a killed slot
	add a
	jr z, .step
	jr c, .step
ENDC
	ld hl, wSeen        ; B5
	inc [hl]
	A1K M_ID            ; k.id with k in DE: L3
	ld a, [hl]
	ld b, a             ; B3: idsum + k.id
	ld a, [wIdsum]
	add b
	ld [wIdsum], a
.step
	FOR_STEP M_SIZE, wForN, .slot
.f1
	ret

Phase5:
	P5_SLOT MS0
	P5_SLOT MS0 + M_SIZE
	P5_SLOT MS0 + 2 * M_SIZE
	P5_SLOT wCounter
	ret

; ================================================================ r13-walk
ELSE
; scene K { every frame { after = 0; mains = 0 }  on press a { victim = 2 }
;           on press b { emit doom }  on press start { late = 1 }
;           main { spawn Mortal(id: 1) in ms (and 2, 4); loop { yield } } }
MACRO SLOT ; slot address, kind walk
IF PROG != 6
	CW_SLOT \1, \2
ELSE
	CW_SLOT_E3 \1, \2
ENDC
ENDM
Phase3:
	ld de, wSceneRec
	CW_D ScnEvery
	ON_PRESS BTN_A, ScnPressA
	ON_PRESS BTN_B, ScnPressB
	ON_PRESS BTN_START, ScnPressStart
	CW_R SC_MAIN
.s0                     ; (labels for r13_cost.py's spans)
	SLOT MS0, MortalWalk
.s1
	SLOT MS0 + M_SIZE, MortalWalk
.s2
	SLOT MS0 + 2 * M_SIZE, MortalWalk
.s3
	ret

ScnEvery:
	ld a, 0             ; S6 x 2
	ld [wAfter], a
	ld a, 0
	ld [wMains], a
	ret

ScnPressA:
	ld a, 2
	ld [wVictim], a
	ret

ScnPressStart:
	ld a, 1
	ld [wLateV], a
	ret

; emit doom: Mortal's `on doom`, a D handler, in every live slot in index
; order, with no idle test (K8).
MACRO DOOM_SLOT ; slot
	K8_LIVE \1, .s\@
	push de
	ld de, \1
	call MortalDoom
	pop de
.s\@
ENDM
ScnPressB:
	DOOM_SLOT MS0
	DOOM_SLOT MS0 + M_SIZE
	DOOM_SLOT MS0 + 2 * M_SIZE
	ret

ScnMain:
FOR I, 3
	ld hl, MS0 + I * M_SIZE
	ld a, 1
	call SpawnAt
	ld a, l
	add M_ID
	ld l, a
	ld [hl], (1 << I)   ; ids 1, 2, 4
	inc l               ; main's record starts at its entry block
	ld [hl], HIGH(MortalMain)
	inc l
	ld [hl], LOW(MortalMain)
ENDR
ScnLoop:
	T7_ SC_MAIN, ScnLoop

; actor Mortal { id: u8
;   on doom { if id == 4 { kill } }          D, entered by emit only
;   every frame { if id == victim { kill } } D, can kill: CW_KILL after it
;   every frame { after += id }              D
;   every frame { if id == late { kill } }   D, can kill: CW_KILL after it
;   main { loop { mains += 1; yield } } }    R at M_MAIN
MortalWalk:
	CW_D MortalVictim
.k1
IF PROG == 5
	CW_KILL
ENDC
.k1e
	CW_D MortalAfter
	CW_D MortalLate
IF PROG == 5
	CW_KILL
ENDC
	CW_R M_MAIN
	ret

MortalDoom:
	A1K M_ID            ; L3
	ld a, [hl]
	cp 4                ; C1
	ret nz
	K4_D

MortalVictim:
	A1K M_ID
	ld a, [hl]
	ld b, a             ; C7
	ld a, [wVictim]
	ld c, a
	ld a, b
	cp c
	ret nz
	K4_D

MortalAfter:
	A1K M_ID
	ld a, [hl]
	ld b, a             ; B3
	ld a, [wAfter]
	add b
	ld [wAfter], a
	ret

MortalLate:
	A1K M_ID
	ld a, [hl]
	ld b, a
	ld a, [wLateV]
	ld c, a
	ld a, b
	cp c
	ret nz
	K4_D

MortalMain:
	ld hl, wMains       ; B5
	inc [hl]
	T7_ M_MAIN, MortalMain

Phase5:
	P5_SLOT MS0
	P5_SLOT MS0 + M_SIZE
	P5_SLOT MS0 + 2 * M_SIZE
	ret
ENDC
