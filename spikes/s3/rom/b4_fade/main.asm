; S3(b) run 4: `cut fade 16 { goto X }` every 64 ticks (04 §7's table, N = 16).
; c = t & 63, cycle = t >> 6; the statement is reached at c = 8 (tick T).
;   c = 9..24    fade-out: k = 1 + (c - 9) / 4; armed at c = 24, which also
;                queues a text run (row 4, columns 2..17, tile 10)
;   body         goto X: the new scene's first tick (c = 25, k = 4) runs with
;                the LCD off, probes (4, 2), redraws rows 0..17, columns 0..19
;                with 6 + (cycle & 1)
;   c = 26..41   fade-in: k = 3 - (c - 26) / 4
; Scene X has no HUD here (the STAT split is out of scope: PrGFJK).
INCLUDE "b_common.inc"

SECTION "test", ROM0
TestInit:
	ret

TestTick:
	ld a, [wTicks]
	and 63
	ld b, a
	; fade level
	xor a
	ld [wFadeK], a
	ld a, b
	sub 9
	jr c, .noFade
	cp 16
	jr nc, .notOut
	srl a
	srl a
	inc a
	ld [wFadeK], a
	jr .noFade
.notOut
	cp 16                   ; c = 25
	jr nz, .notFirst
	ld a, 4
	ld [wFadeK], a
	jr .noFade
.notFirst
	sub 17                  ; c - 26
	jr c, .noFade
	cp 16
	jr nc, .noFade
	srl a
	srl a
	cpl
	add 4                   ; 3 - (c - 26) / 4
	ld [wFadeK], a
.noFade
	ld a, b
	cp 24
	jr z, .armed
	cp 25
	ret nz
	; the new scene's first tick, LCD off: probe, then draw its map
	ld b, 4
	ld c, 2
	call Probe
	ld a, [wTicks]
	swap a
	srl a
	srl a
	and 1
	add 6
	ld c, 0
	jp DirectRedraw
.armed
	xor a
	call QAppendGroup
	ld a, 10
	call SetBuf
	ld b, 4
	ld c, 2
	call CellAddr
	ld hl, wBuf
	ld c, 16
	call QAppendCopy
	ld a, 1
	ld [wCutArm], a
	ret

TestCutBody:
	ld a, 1
	ld [wGotoFirstTick], a
	ret
