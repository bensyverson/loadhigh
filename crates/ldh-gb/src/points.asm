; Spawn points (05 ▸ Spawn points in maps, Revisions 565 and 568; leaf
; wahleh): ldh-gb embeds this in a program where a scene can show a map
; larger than the screen with legend spawns, having defined POINTS and
; PT_ENTRY. It runs the interpreter's (crates/ldh-interp/src/stream.rs)
; step for step, from each scene option's table (points.rs ▸ data), whose
; figures the lowering takes from ldh-target's stream.rs:
;
; - Each legend spawn is a point, armed, live or spent, 3 bytes of
;   wPoints: its actor's slot (high byte 0 while armed, $FF once spent)
;   and the slot's generation it saw. A scene's start arms every point
;   and makes those in the band at camera (0, 0), live at once.
; - PointsDespawn, first in phase 5: a live point whose slot's generation
;   moved was freed by a `kill`, and is spent (the interpreter spends it
;   as the slot is freed; nothing reads it between); one whose actor is
;   killed this tick is left for that; one whose actor lies wholly past
;   the despawn line on an axis the map scrolls on is killed (bit 6, as
;   `kill` marks it) and armed again.
; - PointsAdvance, after the kills apply: each armed point whose cell is
;   in the band at the camera and was not at the camera the band was last
;   taken at spawns, in legend order, live from the next tick; a full pool
;   makes none and leaves it armed. Then the band is taken at the camera.
;
; wPoints' bytes, by offset (ldh-ir lir::Points):
DEF PT_TABLE EQU 0      ; the shown option's table, 0 for none
DEF PT_PREV EQU 2       ; the camera the band was last taken at: x, y
DEF PT_LEFT EQU 6       ; the walk's points left
DEF PT_SCROLLS EQU 7    ; the map's axes: bit 0 x, bit 1 y
DEF PT_ST EQU 8         ; unused since Errata 91 (the walk's state is HL)
DEF PT_EN EQU 10        ; and its table entry
DEF PT_CAM EQU 12       ; unused since Errata 92 (PtAxis keeps it in HRAM)
DEF PT_STATE EQU 16     ; 3 bytes a point
; A table: its points, its axes, then PT_ENTRY bytes a point:
DEF PE_SPAWN EQU 0      ; the routine that makes it: HL its slot, or 0
DEF PE_BAND EQU 2       ; x's band, then y's: from the first camera to before the second
DEF PE_POSX EQU 10      ; the offset in the slot of pos.x's whole pixels
DEF PE_POSY EQU 11      ; and pos.y's
DEF PE_LINEX EQU 12     ; x's despawn line: behind, then ahead of the camera
DEF PE_LINEY EQU 16     ; y's
	ASSERT PE_LINEY + 4 == PT_ENTRY

SECTION "points.asm:@LINE@:hram", HRAM
hPtCam: ds 2            ; PtAxis's camera coordinate

SECTION "points.asm:@LINE@:points", ROMX, BANK[1]

; The walk on to the next point's entry (Errata 91: the state's pointer is
; the walk's register, HL, not a word the walk reloads); Z when none is
; left. HL, BC and DE kept.
MACRO PT_NEXT
	ld a, [wPoints + PT_EN]
	add PT_ENTRY
	ld [wPoints + PT_EN], a
	jr nc, .en\@
	ld a, [wPoints + PT_EN + 1]
	inc a
	ld [wPoints + PT_EN + 1], a
.en\@
	ld a, [wPoints + PT_LEFT]
	dec a
	ld [wPoints + PT_LEFT], a
ENDM

; Phase 5, before the kills apply. Every register dies.
PointsDespawn:
	call PtFirst
	ret z
	ld hl, wPoints + PT_STATE
.point
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a                 ; BC = its actor's slot, HL its generation
	and a
	jr z, .next             ; armed
	inc a
	jr z, .next             ; spent
	inc bc
	ld a, [bc]
	dec bc
	cp [hl]
	jr z, .same
	dec hl                  ; the slot was freed: a `kill` spent it
	ld [hl], $FF
	inc hl
	jr .next
.same
	ld a, [bc]
	bit 6, a
	jr nz, .next            ; killed this tick: spent once freed
	push hl
	call PtPast
	pop hl
	jr nc, .next
	ld a, [bc]
	or $40
	ld [bc], a              ; a kill without `kill`
	dec hl
	ld [hl], 0              ; armed again
	inc hl
.next
	inc hl                  ; the next point's state
	PT_NEXT
	jr nz, .point
	ret

; Phase 5, after the kills apply. Every register dies.
PointsAdvance:
	call PtFirst
	ret z
	ld hl, wPoints + PT_PREV
	ld a, [wCamera + 1]
	cp [hl]
	jr nz, .walk
	inc hl
	ld a, [wCamera + 2]
	cp [hl]
	jr nz, .walk
	inc hl
	ld a, [wCamera + 4]
	cp [hl]
	jr nz, .walk
	inc hl
	ld a, [wCamera + 5]
	cp [hl]
	ret z                   ; the band has not moved: nothing enters it
.walk
	ld hl, wPoints + PT_STATE + 1
.point
	ld a, [hl]
	and a
	jr nz, .next            ; live or spent
	push hl
	ld a, [wCamera + 1]
	ld c, a
	ld a, [wCamera + 2]
	ld b, a
	ld a, [wCamera + 4]
	ld e, a
	ld a, [wCamera + 5]
	ld d, a
	call PtInBand
	jr nc, .skip
	ld hl, wPoints + PT_PREV
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a
	ld a, [hl+]
	ld e, a
	ld d, [hl]
	call PtInBand
	jr c, .skip             ; in the band already
	ld a, PE_SPAWN
	call PtField
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	call PtCall             ; HL = the slot made, 0 for a full pool
	ld a, h
	or l
	jr z, .skip             ; none made: it stays armed
	res 7, [hl]             ; live, as phase 5 has made the tick's spawns
	ld b, h
	ld c, l
	inc hl
	ld e, [hl]              ; E = the slot's generation
	pop hl                  ; the state's high byte
	dec hl
	ld [hl], c
	inc hl
	ld [hl], b
	inc hl
	ld [hl], e
	inc hl
	inc hl                  ; the next point's high byte
	jr .step
.skip
	pop hl
.next
	inc hl
	inc hl
	inc hl
.step
	PT_NEXT
	jr nz, .point
	ld hl, wPoints + PT_PREV
	ld a, [wCamera + 1]
	ld [hl+], a
	ld a, [wCamera + 2]
	ld [hl+], a
	ld a, [wCamera + 4]
	ld [hl+], a
	ld a, [wCamera + 5]
	ld [hl], a
	ret

PtCall:
	jp hl

; Z when the shown option has no points; else the walk at its first:
; PT_LEFT its points, PT_SCROLLS its axes, PT_EN its first entry.
PtFirst:
	ld hl, wPoints + PT_TABLE
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	or h
	ret z
	ld a, [hl+]
	and a
	ret z
	ld [wPoints + PT_LEFT], a
	ld a, [hl+]
	ld [wPoints + PT_SCROLLS], a
	ld a, l
	ld [wPoints + PT_EN], a
	ld a, h
	ld [wPoints + PT_EN + 1], a
	or a                    ; NZ: the table's high byte, never 0
	ret

; HL = the walk's point's entry + A. A dies.
PtField:
	ld hl, wPoints + PT_EN
	add [hl]
	inc hl
	ld h, [hl]
	ld l, a
	ret nc
	inc h
	ret

; Carry when camera (BC, DE), whole pixels, has the walk's point's cell
; in the band on both axes.
PtInBand:
	ld a, PE_BAND
	call PtField
	call PtIn
	ret nc
	ld b, d
	ld c, e
	; fall through
; Carry when BC lies from [HL] to before [HL + 2] (u16s); HL moved past
; both.
PtIn:
	ld a, c
	sub [hl]
	inc hl
	ld a, b
	sbc a, [hl]
	inc hl
	jr c, .below
	ld a, c
	sub [hl]
	inc hl
	ld a, b
	sbc a, [hl]
	inc hl
	ret
.below
	inc hl
	inc hl
	and a
	ret

; Carry when the actor at slot BC lies wholly past the despawn line on an
; axis the map scrolls on. BC kept.
PtPast:
	ld a, [wPoints + PT_SCROLLS]
	rra
	jr nc, .y
	ld hl, wCamera + 1      ; x's whole pixels
	ld de, (PE_POSX << 8) | PE_LINEX
	call PtAxis
	ret c
.y
	ld a, [wPoints + PT_SCROLLS]
	and 2
	ret z                   ; and no carry
	ld hl, wCamera + 4      ; y's
	ld de, (PE_POSY << 8) | PE_LINEY
	; fall through
; Carry when the actor at slot BC lies past the line on one axis: HL = the
; camera's whole pixels on it, D the entry's offset of the slot's offset
; of pos's whole pixels there, E the offset of the line. Positions are
; signed, so compared with their sign bits flipped. BC kept.
PtAxis:
	push bc
	ld a, [hl+]
	ldh [hPtCam], a
	ld a, [hl]
	ldh [hPtCam + 1], a     ; the camera, in HRAM (Errata 92)
	ld hl, wPoints + PT_EN
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the entry, read once
	push hl
	ld a, d
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl]
	add c
	ld l, a
	ld h, b                 ; a record never crosses a page
	ld a, [hl+]
	ld c, a
	ld a, [hl]
	xor $80
	ld b, a                 ; BC = the coordinate, biased
	pop hl
	ld a, e
	add l
	ld l, a
	adc h
	sub l
	ld h, a                 ; HL = the line
	ldh a, [hPtCam]
	sub [hl]
	ld e, a
	inc hl
	ldh a, [hPtCam + 1]
	sbc a, [hl]
	inc hl
	xor $80
	ld d, a                 ; DE = camera − behind, biased
	ld a, e
	sub c
	ld a, d
	sbc a, b
	jr nc, .past            ; at or below it
	ldh a, [hPtCam]
	add [hl]
	ld e, a
	inc hl
	ldh a, [hPtCam + 1]
	adc a, [hl]
	xor $80
	ld d, a                 ; DE = camera + ahead, biased
	ld a, c
	sub e
	ld a, b
	sbc a, d                ; carry when before it
	ccf
	pop bc
	ret
.past
	pop bc
	scf
	ret
