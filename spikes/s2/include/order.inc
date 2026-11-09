; Spike S2: the order cases hand-lowered to SM83 (programs.py ▸ DAS, EVENT).
; The including main.asm sets PROG: 1 = das, 2 = event, 3 = event with the
; ping handler's resumption moved to the emitter's slot (a seeded lowering
; divergence that the comparison must catch).
;
; One tick per frame: wait for LY 144, phase 1 reads the joypad from rP1
; (held, and pressed = held & ~previous), phase 3 walks the trails in
; declaration order, then wTicks (u32) is incremented as the tick's last write,
; which is the tick boundary the oracle stops on (trace.md).
; Each trail is a state byte and a due tick (the low byte of wTicks; every
; wait here is under 256 ticks).
;
; PROG 4 and 5 (2026-11-09, rulings ▸ Fourteenth round 9) are event again,
; lowered instead as spikes/patterns.md lowers it: the compiled walk of
; spikes/s1/include/cw.inc over the scene's trails (§9), a D handler for
; `on press a` and `every frame`, and a T record for `on ping`, written by T6
; and ended by T10. `on press a` enters `on ping` through the emit (K8's idle
; test), and the walk then reaches the T record later in the same tick.
; PROG 4 is the table as frozen; PROG 5 adds the lowering fix the S2 finding
; proposes: after an emit's synchronous entry into a record the walk has not
; reached yet this tick, the record's timer is raised by 1 when its resume is
; set (a yield's timer 0 counting as 1).

DEF rP1 EQU $FF00
DEF rLY EQU $FF44
DEF rLCDC EQU $FF40
DEF BTN_A EQU 0
DEF BTN_START EQU 3
DEF PAD_RIGHT EQU 4

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "order wram", WRAM0
wReady:: db
wTicks:: ds 4
wHeld:: db
wPressed:: db
wX:: db          ; das: x, seen
wSeen:: db
wA:: db          ; event: a, b, snap, n
wB:: db
wSnap:: db
wN:: db
wH1:: db         ; trail states
wH1Due:: db
wH3:: db
wH3Due:: db

IF PROG >= 4
DEF RST_JPHL EQU $08
INCLUDE "cw.inc"
SECTION "rst08 jp hl", ROM0[$08]
	jp hl
; A resume block below $0100 has resume hi 0, which reads as a null trail
; (project/gotchas.md): keep code out of $0009-$00FF.
SECTION "low guard", ROM0[$09]
	ds $100 - $09, 0
; The scene's owner record (§8): one T record at offset 0, for `on ping`.
SECTION "scene record", WRAM0, ALIGN[8]
wSceneRec:: ds 4
DEF REC_PING EQU 0
ENDC

SECTION "order", ROM0
Start:
	di
	ld sp, $E000
	xor a
	ld hl, wReady
	ld b, wH3Due - wReady + 1
.clr
	ld [hl+], a
	dec b
	jr nz, .clr
IF PROG >= 4
	ld hl, wSceneRec
	ld b, 4
.clrrec
	ld [hl+], a
	dec b
	jr nz, .clrrec
ENDC
	ld a, 1
	ld [wReady], a
.tick
	; wait for the start of VBlank (one tick per frame)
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
	; the tick's last write: wTicks += 1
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
	ld a, $20          ; select the d-pad
	ldh [rP1], a
	ldh a, [rP1]
	ldh a, [rP1]
	cpl
	and $0F
	swap a
	ld b, a
	ld a, $10          ; select the buttons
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

; z if the trail's due tick is now: a = due
IsDue:
	ld b, a
	ld a, [wTicks]
	cp b
	ret

IF PROG == 1
; on press right { x += 1; wait 16; while held.right max 255 { x += 1; wait 6 } }
; every frame { seen = x }
Phase3:
	ld a, [wH1]
	and a
	jr nz, .h1wait
	ld a, [wPressed]
	bit PAD_RIGHT, a
	jr z, .h2
	ld hl, wX
	inc [hl]
	ld a, [wTicks]
	add 16
	ld [wH1Due], a
	ld a, 1
	ld [wH1], a
	jr .h2
.h1wait
	ld a, [wH1Due]
	call IsDue
	jr nz, .h2
	; the while head: held.right?
	ld a, [wHeld]
	bit PAD_RIGHT, a
	jr z, .h1end
	ld hl, wX
	inc [hl]
	ld a, [wTicks]
	add 6
	ld [wH1Due], a
	jr .h2
.h1end
	xor a
	ld [wH1], a
.h2
	ld a, [wX]
	ld [wSeen], a
	ret
ELIF PROG >= 4
; on press a { a += 1; emit ping; a += 10 }   D: the T9-style edge test inline
; every frame { snap = b }                    D
; on ping { b = a; wait 3; b += 100; n += 1 } T record at REC_PING
Phase3:
	ld de, wSceneRec
	ld a, [wPressed]
	bit BTN_A, a
	call nz, PressA
	call EveryFrame
	CW_T REC_PING
	ret

PressA:
	ld hl, wA
	inc [hl]
	; emit ping (K8): enter only while the record is null (resume hi 0)
	ld h, d
	ld a, e
	add REC_PING + 2
	ld l, a
	ld a, [hl]
	and a
	jr nz, .ignored
	call PingEntry
IF PROG == 5
	; the fix: REC_PING lies ahead of this emitter in the walk (the same
	; owner, a later handler; static here), so the entry's wait gets one
	; more count, which the walk takes back at its turn this tick
	ld h, d
	ld a, e
	add REC_PING + 2
	ld l, a
	ld a, [hl]          ; resume hi: did the entry wait?
	and a
	jr z, .ignored
	dec l
	dec l
	ld a, [hl+]
	or [hl]
	jr nz, .nz          ; (before `dec l`, which sets Z)
	dec l
	ld [hl], 1          ; a yield's timer 0 counts as 1
	jr .inc
.nz
	dec l
.inc
	inc [hl]
	jr nz, .ignored
	inc l
	inc [hl]
ENDC
.ignored
	ld a, [wA]
	add 10
	ld [wA], a
	ret

EveryFrame:
	ld a, [wB]
	ld [wSnap], a
	ret

PingEntry:
	ld a, [wA]
	ld [wB], a
	; T6: WaitTicks(3, resume = PingR1), timer first
	ld h, d
	ld a, e
	add REC_PING
	ld l, a
	ld [hl], LOW(3)
	inc l
	ld [hl], HIGH(3)
	inc l
	ld [hl], HIGH(PingR1)
	inc l
	ld [hl], LOW(PingR1)
	ret

PingR1:
	ld a, [wB]
	add 100
	ld [wB], a
	ld hl, wN
	inc [hl]
	; T10: end of the waiting event handler, resume hi = 0
	ld h, d
	ld a, e
	add REC_PING + 2
	ld l, a
	ld [hl], 0
	ret
ELSE
; on press a { a += 1; emit ping; a += 10 }
; every frame { snap = b }
; on ping { b = a; wait 3; b += 100; n += 1 }
Phase3:
	ld a, [wPressed]
	bit BTN_A, a
	jr z, .h2
	ld hl, wA
	inc [hl]
	call EmitPing
	ld a, [wA]
	add 10
	ld [wA], a
.h2
IF PROG == 3
	call H3Resume      ; seeded divergence: resumes at the emitter's slot
ENDC
	ld a, [wB]
	ld [wSnap], a
IF PROG == 2
	call H3Resume
ENDC
	ret

; emit ping: enter the ping handler if it is idle (a waiting handler ignores it)
EmitPing:
	ld a, [wH3]
	and a
	ret nz
	ld a, [wA]
	ld [wB], a
	ld a, [wTicks]
	add 3
	ld [wH3Due], a
	ld a, 1
	ld [wH3], a
	ret

H3Resume:
	ld a, [wH3]
	and a
	ret z
	ld a, [wH3Due]
	call IsDue
	ret nz
	ld a, [wB]
	add 100
	ld [wB], a
	ld hl, wN
	inc [hl]
	xor a
	ld [wH3], a
	ret
ENDC
