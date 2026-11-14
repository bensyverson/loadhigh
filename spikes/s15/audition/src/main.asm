; Spike S15: the creature audition (project/2026-11-14-spike-s15-audition.md).
;
; Plays every creature of the cast alone, then two bands, with no buttons;
; the screen names who is playing. The sound is in audition.asm, the cast
; in cast.asm and the music in score.asm.

include "hardware.inc"
include "images.inc"                  ; made by `gbcli build` from assets/: the font

	MAIN_FONT_CHARMAP text, 0

DEF LABEL_TILES EQU 12                ; tiles kept for each label's text
DEF LABEL_ROW EQU 8
DEF LABEL_COL EQU 4

SECTION "Restart vectors", ROM0[$0000]
	ds $40, $FF                 ; rst $38

SECTION "VBlank vector", ROM0[INT_HANDLER_VBLANK]
	jp VBlank

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "Start", ROM0

Start:
	di
	ld sp, $E000
.waitVBlank
	ldh a, [rLY]
	cp LY_VBLANK
	jr c, .waitVBlank
	xor a
	ldh [rLCDC], a

	ld hl, $C000                ; WRAM holds garbage at power-on
	ld bc, $1F00                ; not the stack's page
	call ClearMem
	ld hl, TILEBLOCK0           ; every tile and the map blank
	ld bc, $1C00
	call ClearMem

	; Each label's text drawn once, into its own LABEL_TILES tiles from
	; tile 1; a segment change only rewrites the map row.
	ld hl, Labels
	ld de, TILEBLOCK0 + 16
.label
	ld a, [hl]
	cp $FF
	jr z, .labelsDone
	push de
	ld b, 3                     ; ink
	ld c, 0                     ; paper
	call TextDraw               ; hl moves past the string
	pop de
	ld a, e
	add LOW(LABEL_TILES * 16)
	ld e, a
	ld a, d
	adc HIGH(LABEL_TILES * 16)
	ld d, a
	jr .label
.labelsDone

	ld a, %11_10_01_00
	ldh [rBGP], a
	xor a
	ldh [rSCX], a
	ldh [rSCY], a
	call AudInit

	ld a, LCDC_ON | LCDC_BG_ON | LCDC_BLOCK01 | LCDC_BG_9800
	ldh [rLCDC], a
	ld a, IE_VBLANK
	ldh [rIE], a
	xor a
	ldh [rIF], a
	ei

MainLoop:
	ld a, [wFrame]
	ld b, a
.wait
	halt
	nop
	ld a, [wFrame]
	cp b
	jr z, .wait
	call AudTick
	jr MainLoop

; Counts the frame and, when the segment changed, maps its label.
VBlank:
	push af
	push bc
	push hl
	ld a, [wLabelNew]
	and a
	jr z, .count
	xor a
	ld [wLabelNew], a
	ld a, [wLabel]
	ld b, a                     ; first tile: 1 + label * LABEL_TILES
	add a                       ; x2
	add b                       ; x3
	add a                       ; x6
	add a                       ; x12
	inc a
	ld hl, TILEMAP0 + LABEL_ROW * 32 + LABEL_COL
	ld b, LABEL_TILES
.map
	ld [hli], a
	inc a
	dec b
	jr nz, .map
.count
	ld hl, wFrame
	inc [hl]
	jr nz, .done
	inc hl
	inc [hl]
.done
	pop hl
	pop bc
	pop af
	reti

; Writes BC zero bytes from HL.
ClearMem:
	xor a
	ld [hli], a
	dec bc
	ld a, b
	or c
	jr nz, ClearMem
	ret

; The labels, in segment order (score.asm's LBL_ numbers), each ended by
; MAIN_FONT_END; $FF ends the list.
Labels:
	PUSHC text
	db "Froggy", MAIN_FONT_END
	db "Big Miss Amelia", MAIN_FONT_END
	db "Sophia", MAIN_FONT_END
	db "Breadcat", MAIN_FONT_END
	db "Huggy", MAIN_FONT_END
	db "Zoey", MAIN_FONT_END
	db "Floppy", MAIN_FONT_END
	db "Cinnamon", MAIN_FONT_END
	db "Snowy", MAIN_FONT_END
	db "Sunny", MAIN_FONT_END
	db "Beijo", MAIN_FONT_END
	db "Stripey", MAIN_FONT_END
	db "Chocolate", MAIN_FONT_END
	db "Jizo", MAIN_FONT_END
	db "Ketchup", MAIN_FONT_END
	db "Band A", MAIN_FONT_END
	db "Band B", MAIN_FONT_END
	db "The end", MAIN_FONT_END
	POPC
	db $FF

SECTION "Variables", WRAM0

wFrame:: dw                           ; VBlanks since the LCD came on
wLabel:: db                           ; the label the next VBlank maps
wLabelNew:: db                        ; nonzero: map wLabel
