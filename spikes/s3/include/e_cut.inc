; S3(e): cut timing, LCD-off frames and audio through a cut (10 ▸ S3(e)).
; The scene's one script, hand-lowered as a trail with a timer:
;
;   wait 40
;   loop {
;     cut fade CUT_FADE { redraw rows 0..17, columns 0..19 }   ; bare when 0
;     wait WAIT_W
;   }
;
; 04 §7's table, statement reached in tick T:
;   fade N: T+1..T+N fade-out, level 1 + (e - 1) / 4 at T+e; armed at T+N;
;           body between T+N and T+N+1; T+N+1..T+2N-1 fade-in, level
;           3 - (e - 1) / 4 at T+N+e; resumes at T+2N.
;   bare:   armed at T; body; resumes at T+1.
; The body draws tile 6 + (cut number & 1); with TILE_LOAD it also copies
; 5,760 bytes (360 tiles) to $8100-$977F, which no shown tile uses.
; e_interp.py is the interpreter-side stand-in of the same table and
; s3e.py's model mirrors the body; change them together.
;
; A main.asm defines CUT_FADE (N, or 0 for a bare cut) and WAIT_W, and
; optionally TILE_LOAD, MUT_NO_TIMER, MUT_NO_HANDOFF.

DEF CART_MBC5 EQU 1
DEF MUSIC EQU 1
DEF CUT_TIMER EQU 1
DEF FIRST_WAIT EQU 40

DEF ST_WAIT EQU 0
DEF ST_FADEOUT EQU 1
DEF ST_FADEIN EQU 2
DEF ST_POST EQU 3

DEF EV_STMT EQU 1
DEF EV_ARMED EQU 2
DEF EV_RESUMED EQU 4

INCLUDE "b_common.inc"

SECTION "test wram", WRAM0
wTrState:: db
wTrTimer:: db
wEv:: db               ; this tick's events (EV_*)
wStmtTick:: dw
wArmTick:: dw
wResumeTick:: dw
wCutCount:: db         ; cuts resumed

SECTION "test", ROM0

TestInit:
	ld a, 1
	ld [wCurBank], a
	ld [$2000], a
	call MusicInit
	; `wait 40` in tick 0: tick 0's own count-down takes the first step
	ld a, FIRST_WAIT + 1
	ld [wTrTimer], a
	ret

TestTick:
	xor a
	ld [wEv], a
	ld hl, wTrTimer
	dec [hl]                ; phase 2: the trail's timer
	ld a, [wTrState]
	cp ST_FADEOUT
	jr z, .fadeOut
	cp ST_FADEIN
	jr z, .fadeIn
	cp ST_POST
	jr z, .post
	ld a, [hl]
	and a
	ret nz
	; the statement is reached: tick T
	ld a, EV_STMT
	ld [wEv], a
	ld a, [wTicks]
	ld [wStmtTick], a
	ld a, [wTicks + 1]
	ld [wStmtTick + 1], a
IF CUT_FADE > 0
	ld a, ST_FADEOUT
	ld [wTrState], a
	ld a, CUT_FADE
	ld [wTrTimer], a
	ret
ELSE
	call Arm
	ld a, ST_POST
	ld [wTrState], a
	ld a, 1
	ld [wTrTimer], a
	ret
ENDC

.fadeOut
	ld a, [hl]
	and a
	jr z, .armNow
	cpl
	add CUT_FADE + 1        ; e = N - timer
	dec a
	srl a
	srl a
	inc a                   ; 1 + (e - 1) / 4
	ld [wFadeK], a
	ret
.armNow
	ld a, 4
	ld [wFadeK], a
	call Arm
	ld a, ST_FADEIN
	ld [wTrState], a
	ld a, CUT_FADE
	ld [wTrTimer], a
	ret

.fadeIn
	ld a, [hl]
	and a
	jr z, .resume
	cpl
	add CUT_FADE + 1        ; e = N - timer
	dec a
	srl a
	srl a
	cpl
	add 4                   ; 3 - (e - 1) / 4
	ld [wFadeK], a
	ret

.post
	ld a, [hl]
	and a
	ret nz
.resume
	xor a
	ld [wFadeK], a
	ld a, [wEv]
	or EV_RESUMED
	ld [wEv], a
	ld a, [wTicks]
	ld [wResumeTick], a
	ld a, [wTicks + 1]
	ld [wResumeTick + 1], a
	ld hl, wCutCount
	inc [hl]
	ld a, ST_WAIT
	ld [wTrState], a
	ld a, WAIT_W
	ld [wTrTimer], a
	ret

Arm:
	ld a, [wEv]
	or EV_ARMED
	ld [wEv], a
	ld a, [wTicks]
	ld [wArmTick], a
	ld a, [wTicks + 1]
	ld [wArmTick + 1], a
	ld a, 1
	ld [wCutArm], a
	ret

TestCutBody:
	ld a, [wCutCount]
	and 1
	add 6
	ld c, 0
	call DirectRedraw
IF DEF(TILE_LOAD)
	; 360 tiles from ROM0 $0000 (any bytes: no shown tile uses $8100-$977F),
	; ~5 M-cycles a byte, as 04 §7 assumes
	ld hl, $0000
	ld de, $8100
	ld bc, 360
.tile
REPT 15
	ld a, [hl+]
	ld [de], a
	inc e
ENDR
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	ld a, b
	or c
	jr nz, .tile
ENDC
	ret
