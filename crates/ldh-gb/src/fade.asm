; 05 ▸ Fades and flicker on the ROM (patterns.md Errata 81): a fade
; steps the palette shadows over N ticks, and each step lands with its
; tick's frame through the register-shadow block (shadows.asm). ldh-gb
; embeds this, and defines FADE, only in a program whose LIR holds a
; fade (`cut fade N`). Op::Fade starts one: hFadeWay, hFadeN, and the
; sum and level from 0. From the next tick on, FadeStep at each tick's
; start adds 3 to the sum and a level each time the sum reaches N, so
; after the i-th tick the level is ⌊3i ÷ N⌋, the seamless fade's (05
; Revision 55), and the fade ends at level 3 in its N-th tick. The shift
; is the level fading out and 3 − level fading in, and each palette's
; shades are lightened by it toward white, as the interpreter's frame
; does (frame.rs); BGP and OBP0 both show $E4 unshifted (question 540).
;
; A tick starts only once the frame before it has been taken (MainLoop,
; queue.asm ▸ Publish), so hPal, written at the tick's start, is read by
; ShadowsPublish only with this tick's frame.

SECTION "fade.asm:@LINE@:hram", HRAM
hFadeWay:: db           ; 0 no fade, FADE_OUT or FADE_IN
hFadeLevel:: db         ; 0 to 3
hFadeSum:: dw           ; 3 × the ticks run, less N per level
hFadeN:: dw
hPal:: db               ; the next frame's BGP and OBP0

DEF FADE_OUT EQU 1
DEF FADE_IN EQU 2

SECTION "fade.asm:@LINE@:step", ROM0
; A tick's start. A, BC and HL die.
FadeStep:
	ldh a, [hFadeWay]
	and a
	ret z
	ldh a, [hFadeSum]
	add 3
	ld c, a
	ldh a, [hFadeSum + 1]
	adc 0
	ld b, a
.level
	ldh a, [hFadeN]
	ld l, a
	ld a, c
	sub l
	ld l, a
	ldh a, [hFadeN + 1]
	ld h, a
	ld a, b
	sbc h
	jr c, .shift    ; the sum is below N
	ld b, a
	ld c, l
	ld hl, hFadeLevel
	inc [hl]
	ld a, [hl]
	cp 3
	jr c, .level
.shift
	ld a, c
	ldh [hFadeSum], a
	ld a, b
	ldh [hFadeSum + 1], a
	ldh a, [hFadeLevel]
	ld b, a
	ldh a, [hFadeWay]
	cp FADE_OUT
	ld a, b
	jr z, .out
	cpl
	add 4           ; 3 − level
.out
	ld hl, FadePalettes
	add l
	ld l, a
	ld a, h
	adc 0
	ld h, a
	ld a, [hl]
	ldh [hPal], a
	ld a, b
	cp 3
	ret c
	xor a
	ldh [hFadeWay], a       ; ended in its N-th tick
	ret

; $E4's shades lightened by 0 to 3 toward white.
FadePalettes:
	db $E4, $90, $40, $00

; A fade in of N = HL (at least 1) from the next tick: a cut's after its
; body, or the new scene's after a body's `goto` (cut.asm). A dies.
FadeIn:
	ld a, l
	ldh [hFadeN], a
	ld a, h
	ldh [hFadeN + 1], a
	ld a, FADE_IN
	ldh [hFadeWay], a
	xor a
	ldh [hFadeSum], a
	ldh [hFadeSum + 1], a
	ldh [hFadeLevel], a
	ret
