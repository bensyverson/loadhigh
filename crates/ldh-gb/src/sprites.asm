; Phase 6's shadow OAM build (04 §7 ▸ Sprites; patterns.md Errata 14) and
; the OAM DMA (06 ▸ Interrupts step 2, and the LCD-off stand-in). ldh-gb
; appends it in a program that draws sprites, after the write queue's
; layer, having defined SPRITES, OBJ_POSX, OBJ_POSY, OBJ_FRAME, OBJ_FLIP and
; OBJ_VISIBLE (the root fields' offsets, the same in every kind that draws),
; SCREEN_W, SCREEN_H, OAM_BYTES, SPRITE_VRAM, and OBJ_REACH_X and
; OBJ_REACH_Y (the largest dx + 8 and dy + 16 any sheet's objects hold).
; The program's P6_<scene> calls ObjActor once a slot, kinds in declaration
; order and slots in index order, and ends at OamRest; its SpriteTiles hold
; every sheet's tiles.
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
IF DEF(SPRITE_TILES_BANKED)
	ldh a, [hCurBank]
	push af
	ld a, BANK(SpriteTiles)
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
	ld hl, SpriteTiles
	ld de, SPRITE_VRAM
	ld bc, SpriteTilesEnd - SpriteTiles
.tiles
	ld a, b
	or c
	jr z, .tiles_done
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	jr .tiles
.tiles_done
IF DEF(SPRITE_TILES_BANKED)
	pop af
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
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
; The frame an actor shows (In: HL = its slot's base, DE = its kind's
; sheet; Out: HL = the frame's objects, B = 4 × their count, hT0 to hT3
; its screen position, hT4 its flip), or returning from the enclosing
; routine with carry clear for a slot that adds nothing. A macro, so
; neither ObjActor nor the cycle pays a call for it.
MACRO OBJ_SHOWN
	ld a, [hl]
	dec a
	cp $3F                  ; F1's slot test: live and not killed
	ret nc
	ld c, l                 ; no slot crosses a page: fields by their low byte
	ld a, c
	add OBJ_VISIBLE
	ld l, a
	ld a, [hl]
	and a
	ret z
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
	ret nc
	ldh a, [hT0 + 2]
	ld e, a
	ldh a, [hT0 + 3]
	ld d, a
	ld c, SCREEN_H
	ld a, [hl+]             ; its height
	call ObjAxis
	ret nc
	ld a, [hl+]             ; the sheet's frames
	ld c, a
	ldh a, [hT0 + 5]
	cp c
	ret nc                  ; a frame past the sheet's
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
	add hl, de              ; two bytes a frame
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the frame's objects
	ld a, [hl+]             ; 4 × their count
	ld b, a
ENDM

; In: HL = a slot's base, DE = its kind's sheet. Out: carry when the
; frame's objects do not all fit, which ends the table (the interpreter's
; stops at the first actor whose objects do not all fit, ldh-interp
; oam.rs ▸ table). A slot that is free, reserved or killed, an actor not
; `visible`, one off the screen and a frame past the sheet's add nothing.
ObjActor:
	OBJ_SHOWN
	ldh a, [hOamPtr]
	ld e, a
	add b
	ret c                   ; past a byte: they do not fit
	cp OAM_BYTES + 1
	ccf
	ret c                   ; past the table
	ldh [hOamPtr], a
	ld a, b
	and a
	jr nz, ObjPut           ; which returns for it
	ret                     ; carry clear

; In: HL = a frame's objects, B = 4 × their count (not 0), E = the first
; entry's offset in wOAM, hT0 to hT3 its screen position. Writes them, a Y
; or X that leaves a byte as 0. Out: carry clear. Clobbers A, BC, DE, HL
; and hT4.
;
; A frame starting on or past the screen's first pixel on both axes, whose
; objects' coordinates then all fit a byte, adds the position's low bytes
; and nothing more (29 M an object); any other takes the high bytes along
; (54 M).
ObjPut:
	ld d, HIGH(wOAM)        ; DE = the entry (wOAM is on a page)
	ldh a, [hT0 + 1]
	ld c, a
	ldh a, [hT0 + 3]
	or c
	jr nz, .clipped         ; above or left of the screen
; On the screen from there: x < SCREEN_W and y < SCREEN_H (ObjAxis). Only a
; sheet reaching far enough needs a further test.
IF OBJ_REACH_X > 256 - SCREEN_W
	ldh a, [hT0]
	cp 256 - OBJ_REACH_X
	jr nc, .clipped
ENDC
IF OBJ_REACH_Y > 256 - SCREEN_H
	ldh a, [hT0 + 2]
	cp 256 - OBJ_REACH_Y
	jr nc, .clipped
ENDC
	ld a, e
	add b
	ldh [hT0 + 4], a        ; the offset past its last entry
	ldh a, [hT0 + 2]
	ld b, a
	ldh a, [hT0]
	ld c, a                 ; B = y, C = x
.whole
	ld a, [hl+]             ; dy + 16
	add b
	ld [de], a
	inc e
	ld a, [hl+]             ; dx + 8
	add c
	ld [de], a
	inc e
	ld a, [hl+]
	ld [de], a
	inc e
	ld a, [hl+]
	ld [de], a
	inc e
	ldh a, [hT0 + 4]
	cp e
	jr nz, .whole
	ret                     ; carry clear, as the equal compare left it
.clipped
	srl b
	srl b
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

IF DEF(CYCLE)
; `sprites cycle`'s order (04 §7 ▸ Sprites; 05-kernel-shmup ▸ Sprite
; cycling, "sweep and reverse"), the interpreter's ldh-interp cycle.rs ▸
; Cycle::order step for step. wCycle holds the state, reset at each scene
; start (SceneStart_<s>), then the walk's scratch. The distance saturates
; at 255 where the interpreter's counts on: only `dist >= Q` is read, and
; Q is at most 255 (ldh-lower sprite_cycle.rs).
DEF CYC_A EQU wCycle            ; the anchor
DEF CYC_C EQU wCycle + 1        ; the cut
DEF CYC_BACK EQU wCycle + 2     ; nonzero: this tick writes in reverse
DEF CYC_DIST EQU wCycle + 3     ; how far the sweep has come
DEF CYC_Q EQU wCycle + 4
DEF CYC_D EQU wCycle + 5
DEF CYC_TAB EQU wCycle + 6      ; the scene's entries (two bytes)
DEF CYC_I EQU wCycle + 8        ; ordinals passed
DEF CYC_ORD EQU wCycle + 9      ; the ordinal at hand
DEF CYC_TOP EQU wCycle + 10     ; a reversed tick's next entry from the top
DEF CYC_ROOM EQU wCycle + 11    ; the room the kept actors left, in bytes
DEF CYC_V EQU wCycle + 12       ; ordinals passed before the stop

; In: HL = the scene's cycle table: db Q, D; then per ordinal dw its
; slot's base (0 for a slot whose kind has no sheet) and its sheet; and
; hOamPtr past the kept actors' objects. Walks from the cut placing each
; visible actor whole while it fits, stopping at the first that does not;
; an actor larger than the kept actors leave is passed over (the
; checker's D-CYCLE-ACTOR-TOO-BIG). A forward tick writes upward from
; hOamPtr; a reversed one downward from the table's top, the entries
; between hidden, so the table's order is the interpreter's (kept, then
; the placed in reverse) with hidden entries between, which no line
; counts. Then the state moves on.
CycleOrder:
	ld a, [hl+]
	ld [CYC_Q], a
	ld [CYC_V], a
	ld a, [hl+]
	ld [CYC_D], a
	ld a, l
	ld [CYC_TAB], a
	ld a, h
	ld [CYC_TAB + 1], a
	ldh a, [hOamPtr]
	ld b, a
	ld a, OAM_BYTES
	ld [CYC_TOP], a
	sub b
	ld [CYC_ROOM], a
	xor a
	ld [CYC_I], a
	ld a, [CYC_C]
	ld [CYC_ORD], a
.loop
	ld a, [CYC_Q]
	ld b, a
	ld a, [CYC_I]
	cp b
	jp z, .walked
	ld a, [CYC_ORD]
	ld l, a
	ld h, 0
	add hl, hl
	add hl, hl
	ld a, [CYC_TAB]
	add l
	ld l, a
	ld a, [CYC_TAB + 1]
	adc h
	ld h, a                 ; HL = the ordinal's entry
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = its slot
	or e
	jp z, .next
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = its sheet
	push hl
	ld h, d
	ld l, e
	pop de
	call ObjCycShown
	jp nc, .next
	ld a, [CYC_ROOM]
	cp b
	jp c, .next             ; more objects than any tick has room for
	ld a, [CYC_TOP]
	ld c, a
	ldh a, [hOamPtr]
	ld e, a
	ld a, c
	sub e                   ; the room left
	cp b
	jp c, .stop
	ld a, b
	and a
	jp z, .next
	ld a, [CYC_BACK]
	and a
	jr nz, .down
	ld a, e
	add b
	ldh [hOamPtr], a
	jr .write
.down
	ld a, c
	sub b
	ld [CYC_TOP], a
	ld e, a
.write
	call ObjPut
.next
	ld a, [CYC_Q]
	ld b, a
	ld a, [CYC_ORD]
	inc a
	cp b
	jr c, .wrapped
	xor a
.wrapped
	ld [CYC_ORD], a
	ld hl, CYC_I
	inc [hl]
	jp .loop
.stop
	ld a, [CYC_I]
	ld [CYC_V], a
.walked
	ld a, [CYC_D]
	ld b, a
	ld a, [CYC_Q]
	ld c, a                 ; B = D, C = Q
	ld a, [CYC_BACK]
	and a
	jr nz, .backward
	ld a, [CYC_C]           ; a forward tick: the cut moves D on
	call CycAddMod
	ld [CYC_C], a
	ld a, [CYC_DIST]
	add b
	jr nc, .counted
	ld a, $FF
.counted
	ld [CYC_DIST], a
	ld a, 1
	ld [CYC_BACK], a
	ret
.backward
	xor a
	ld [CYC_BACK], a
	ld a, [CYC_V]
	ld d, a
	ld a, [CYC_DIST]
	add d
	jr c, .swept
	cp c
	jr nc, .swept
	ld [CYC_DIST], a        ; the sweep goes on past what was walked
	ld a, [CYC_C]
	ld b, d
	call CycAddMod
	ld [CYC_C], a
	jr .reversed
.swept
	xor a                   ; the sweep is over: the anchor moves D on
	ld [CYC_DIST], a
	ld a, [CYC_A]
	call CycAddMod
	ld [CYC_A], a
	ld [CYC_C], a
.reversed
	ldh a, [hOamPtr]        ; the entries between the two ends, hidden
	ld l, a
	ld h, HIGH(wOAM)
	ld a, [CYC_TOP]
	ld b, a
	ld a, l
.gap
	cp b
	jr nc, .gapped
	ld [hl], 0
	add 4
	ld l, a
	jr .gap
.gapped
	ld a, OAM_BYTES
	ldh [hOamPtr], a
	ret

; In: A < C, C >= 1. Out: A = (A + B) mod C, a sum past a byte included
; (then C > 248 > B, so one subtraction brings it under C).
CycAddMod:
	add b
	jr nc, .reduce
	sub c
.reduce
	cp c
	ret c
	sub c
	jr .reduce

; ObjActor's frame, for the cycle: carry when the slot shows one.
ObjCycShown:
	OBJ_SHOWN
	scf
	ret
ENDC

; In: DE = a frame's coordinate on one axis, A = its extent there (1 or
; more), C = the screen's. Out: carry set when some of it shows (DE + A >
; 0 and DE < C). Clobbers A and D.
ObjAxis:
	inc d
	jr z, .before           ; DE in -256..-1
	dec d
	jr nz, .off             ; 256 or past, or too far before for any extent
	ld a, e
	cp c
	ret
.before
	dec a                   ; DE + A = A + E - 256, above 0 when (A - 1) + E carries
	add e
	ret
.off
	and a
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
