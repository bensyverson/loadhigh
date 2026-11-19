; Phase 6's shadow OAM build (04 §7 ▸ Sprites; patterns.md Errata 14) and
; the OAM DMA (06 ▸ Interrupts step 2, and the LCD-off stand-in). ldh-gb
; appends it in a program that draws sprites, after the write queue's
; layer, having defined SPRITES, OBJ_POSX, OBJ_POSY, OBJ_FRAME, OBJ_FLIP and
; OBJ_VISIBLE (the root fields' offsets, the same in every kind that draws),
; SCREEN_W, SCREEN_H, OAM_BYTES and SPRITE_VRAM. The program's P6_<scene>
; calls ObjActor once a slot, kinds in declaration order and slots in index
; order, and ends at OamRest; its SpriteTiles hold every sheet's tiles.
;
; A sheet: db width, height, frames; dw each frame's objects, then each
; frame's objects flipped. A frame's objects: db 4 × count, then per object
; db dy + 16, dx + 8, tile, attributes (OAM's own order and offsets).

DEF rDMA EQU $FF46
DEF rOBP0 EQU $FF48
DEF DMA_LEN EQU 10

SECTION "sprites.asm:@LINE@:hram", HRAM
hDMA:: ds DMA_LEN       ; the DMA routine, run from HRAM (the CPU reads only HRAM meanwhile)
hOamPtr:: db            ; the table's next entry, its offset in wOAM

SECTION "sprites.asm:@LINE@:init", ROM0
; Start-up, the LCD off: the DMA routine into HRAM, the sheets' tiles into
; video memory, and OBP0 showing each color index as its shade (question
; 540, ruled (b): OBP $E4 for every sheet, as the interpreter draws).
SpritesInit:
	ld hl, DMARoutine
	ld c, LOW(hDMA)
	ld b, DMA_LEN
.dma
	ld a, [hl+]
	ldh [c], a
	inc c
	dec b
	jr nz, .dma
	ld hl, SpriteTiles
	ld de, SPRITE_VRAM
	ld bc, SpriteTilesEnd - SpriteTiles
.tiles
	ld a, b
	or c
	jr z, .palette
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	jr .tiles
.palette
	ld a, $E4
	ldh [rOBP0], a
	ret

; Copied to hDMA: 160 bytes from wOAM to OAM, 160 M-cycles waited out.
DMARoutine:
	ld a, HIGH(wOAM)
	ldh [rDMA], a
	ld a, 40
.wait
	dec a
	jr nz, .wait
	ret
DMARoutineEnd:
	ASSERT DMARoutineEnd - DMARoutine == DMA_LEN

SECTION "sprites.asm:@LINE@:phase 6", ROM0
; In: HL = a slot's base, DE = its kind's sheet. Out: carry when the
; frame's objects do not all fit, which ends the table (the interpreter's
; stops at the first actor whose objects do not all fit, ldh-interp
; oam.rs ▸ table). A slot that is free, reserved or killed, an actor not
; `visible`, one off the screen and a frame past the sheet's add nothing.
ObjActor:
	ld a, [hl]
	dec a
	cp $3F                  ; F1's slot test: live and not killed
	jp nc, .none
	ld c, l                 ; no slot crosses a page: fields by their low byte
	ld a, c
	add OBJ_VISIBLE
	ld l, a
	ld a, [hl]
	and a
	jp z, .none
	ld a, c
	add OBJ_POSX + 1        ; floor(pos.x): the integer part's two bytes
	ld l, a
	ld a, [hl+]
	ldh [hT0], a
	ld a, [hl]
	ldh [hT0 + 1], a
	ld a, c
	add OBJ_POSY + 1
	ld l, a
	ld a, [hl+]
	ldh [hT0 + 2], a
	ld a, [hl]
	ldh [hT0 + 3], a
	ld a, c
	add OBJ_FLIP
	ld l, a
	ld a, [hl]
	ldh [hT0 + 4], a
	ld a, c
	add OBJ_FRAME
	ld l, a
	ld a, [hl]
	ldh [hT0 + 5], a
IF DEF(CAMERA)
	; floor(pos) - floor(camera) (04 §7 ▸ Sprites; camera.asm), the
	; whole pixels' two bytes on each axis
	ld hl, hT0
	ld a, [wCamera + 1]
	ld b, a
	ld a, [hl]
	sub b
	ld [hl+], a
	ld a, [wCamera + 2]
	ld b, a
	ld a, [hl]
	sbc b
	ld [hl+], a
	ld a, [wCamera + 4]
	ld b, a
	ld a, [hl]
	sub b
	ld [hl+], a
	ld a, [wCamera + 5]
	ld b, a
	ld a, [hl]
	sbc b
	ld [hl], a
ENDC
	ld h, d
	ld l, e                 ; HL = the sheet
	ldh a, [hT0]
	ld e, a
	ldh a, [hT0 + 1]
	ld d, a
	ld c, SCREEN_W
	ld a, [hl+]             ; the frame's width
	call ObjAxis
	jp c, .none
	ldh a, [hT0 + 2]
	ld e, a
	ldh a, [hT0 + 3]
	ld d, a
	ld c, SCREEN_H
	ld a, [hl+]             ; its height
	call ObjAxis
	jp c, .none
	ld a, [hl+]             ; the sheet's frames
	ld c, a
	ldh a, [hT0 + 5]
	cp c
	jp nc, .none
	ld e, a
	ld d, 0
	ldh a, [hT0 + 4]
	and a
	jr z, .unflipped
	ld a, e                 ; a flipped actor's frames follow the others
	add c
	ld e, a
	jr nc, .unflipped
	inc d
.unflipped
	sla e
	rl d
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the frame's objects
	ld a, [hl+]             ; 4 × their count
	ld b, a
	ldh a, [hOamPtr]
	ld e, a
	add b
	jp c, .full
	cp OAM_BYTES + 1
	jp nc, .full
	ldh [hOamPtr], a
	ld a, b
	and a
	ret z
	srl b
	srl b
	ld d, HIGH(wOAM)        ; DE = the entry (wOAM is on a page)
.object
	ld a, [hl+]             ; dy + 16
	ld c, a
	ldh a, [hT0 + 2]
	add c
	ld c, a
	ldh a, [hT0 + 3]
	adc 0
	jr z, .y
	ld c, 0                 ; above or below every line: hidden
.y
	ld a, c
	ld [de], a
	inc e
	ld a, [hl+]             ; dx + 8
	ld c, a
	ldh a, [hT0]
	add c
	ld c, a
	ldh a, [hT0 + 1]
	adc 0
	jr z, .x
	ld c, 0                 ; left or right of every column: hidden, on its lines still
.x
	ld a, c
	ld [de], a
	inc e
	ld a, [hl+]
	ld [de], a
	inc e
	ld a, [hl+]
	ld [de], a
	inc e
	dec b
	jr nz, .object
	and a
	ret
.full
	scf
	ret
.none
	and a
	ret

; In: DE = a frame's coordinate on one axis, A = its extent there, C = the
; screen's. Out: carry clear when some of it shows (DE + A > 0 and DE < C),
; set when none does.
ObjAxis:
	add e
	ld b, a
	ld a, d
	adc 0
	bit 7, a
	jr nz, .off
	or b
	jr z, .off
	ld a, d
	bit 7, a
	jr nz, .on
	and a
	jr nz, .off
	ld a, e
	cp c
	jr nc, .off
.on
	and a
	ret
.off
	scf
	ret

; The table's end: every entry past it hidden. An object at Y = 0 sits
; above the screen, so its Y alone hides it and the other three bytes are
; never seen; `hOamPtr` moves by four an entry, so the loop steps by four
; (06 ▸ Optimization passes lever (c); project/2026-11-15-gb-optimizations-
; research.md item 8).
OamRest:
	ldh a, [hOamPtr]
	cp OAM_BYTES
	ret nc
	ld l, a
	ld h, HIGH(wOAM)
.clear
	ld [hl], 0
	add 4
	ld l, a
	cp OAM_BYTES
	jr c, .clear
	ret
