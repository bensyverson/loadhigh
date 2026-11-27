; Phase 6's canvas trickle and a cut body's landing (04 §7 ▸ Canvases), on
; canvas.asm's descriptor and helpers, which ldh-gb embeds first.

SECTION "canvas_trickle.asm:@LINE@:canvas trickle", ROM0

; Phase 6's trickle, after the camera streamer's lines. Every register
; dies.
CanvasTrickle::
	ld a, [wCvFresh]
	and a
	ret nz                  ; a scene started in this tick's phase 5
; A cut body's end: the trickle in its display-off flush, every dirty tile.
CanvasCutEnd::
	ld a, [wScene]
	ld l, a
	ld h, 0
	add hl, hl
	ld de, CanvasScenes
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the scene's list
	ld a, [hl+]
	and a
	ret z
	ld b, a
.canvas
	push bc
	push hl
	ld a, [hl]
	call CvLoad
	call CvTrickleOne
	pop hl
	pop bc
	ret c                   ; the room ran out
	inc hl
	dec b
	jr nz, .canvas
	ret

; Out: nz when the tick's writes are unbudgeted, so the display-off flush
; lands every tile: hTickOff, hCutPending once a cut or a scene change has
; armed one, or hLcdOff once a full ring has made the armed cut's VBlank
; turn the LCD off and clear hCutPending mid-tick (review rv264 F2). Read
; once a canvas, as the interpreter reads its `flushed` once: an
; unbudgeted tick stays one (hLcdOff is set when hCutPending clears), and
; a budgeted one cannot arm a cut in its trickle. A dies.
CvUnbudgeted:
	ldh a, [hTickOff]
	and a
	ret nz
	ldh a, [hCutPending]
	and a
	ret nz
	ldh a, [hLcdOff]
	and a
	ret

; carry when the room the tick leaves holds no tile's entry, 16 + E: B
; less the group header H, the tick's charges so far and the backlog
; earlier ticks left (04 §7 ▸ Canvases, as the seamless stream set takes
; it), in a budgeted tick. BC and DE kept; A and HL die.
CvRoom:
	ldh a, [hBacklog]
	ld l, a
	ldh a, [hBacklog + 1]
	ld h, a
	ldh a, [hPendingCharge]
	add l
	ld l, a
	ldh a, [hPendingCharge + 1]
	adc h
	ld h, a
	ldh a, [hHdrDone]
	and a
	jr nz, .charged
	ld a, l
	add GROUP_CHARGE
	ld l, a
	jr nc, .charged
	inc h
.charged
	ld a, h
	and a
	jr nz, .none
	ld a, DRAIN_B
	sub l
	jr c, .none
	cp 16 + DRAIN_E
	ret
.none
	scf
	ret

; HL = the loaded canvas's cursor's address.
CvCursor:
	ld a, [wCvDesc + CV_DBYTES]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY]
	add l
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	adc 0
	ld h, a
	ret

; The loaded canvas's dirty tiles from its cursor, wrapping, each landed
; while the room holds an entry, its mark cleared: with the LCD off copied
; straight to its slot (the flush would land it unbudgeted at once, and no
; other write touches the canvas's slots), else queued on the visible
; lane; then the cursor moved past the last landed. B = the tile looked
; at, C its dirty bit, HL its dirty byte, D the tiles left to look at (0:
; 256), E the canvas's tiles (0: 256); wCvInk nonzero when the tick is
; unbudgeted, wCvTile the last tile landed and whether one was. A clean
; byte from its first bit is passed whole. Out: carry when the room ran
; out. Every register dies.
CvTrickleOne:
	call CvAnyDirty
	ret z                   ; no carry: nothing to land
	call CvUnbudgeted
	ld [wCvInk], a
	xor a
	ld [wCvTile + 1], a     ; none landed yet
	call CvCursor
	ld b, [hl]
	ld a, b
	call CvDirtyOf
	ld c, a
	ld a, [wCvDesc + CV_TILES]
	ld e, a
	ld d, a
.look
	ld a, [hl]
	and c
	jr nz, .dirty
	ld a, c
	dec a
	jr nz, .step            ; not the byte's first bit
	or [hl]
	jr nz, .step            ; some later bit of the byte is dirty
	ld a, d
	cp 9
	jr c, .step             ; 8 or fewer left to look at (or 256)
	ld a, b
	add 8
	jr c, .step
	cp e
	jr z, .wrap8            ; the byte's tiles are the last
	jr nc, .step            ; not all 8 are tiles
	ld b, a
	inc hl
	ld a, d
	sub 8
	ld d, a
	jr .look
.wrap8
	ld a, d
	sub 8
	ld d, a
	jr .wrap
.step
	dec d
	jr z, .done
	inc b
	ld a, b
	cp e
	jr z, .wrap
	sla c
	jr nc, .look            ; the same byte's next bit
	inc hl
	ld c, 1
	jr .look
.wrap
	ld b, 0
	ld a, [wCvDesc + CV_DIRTY]
	ld l, a
	ld a, [wCvDesc + CV_DIRTY + 1]
	ld h, a
	ld c, 1
	jr .look
.done
	call CvMoveCursor
	and a
	ret
.dirty
	ld a, [wCvInk]
	and a
	jr nz, .land
	push hl
	call CvRoom
	pop hl
	jr nc, .land
	call CvMoveCursor
	scf
	ret
.land
	ld a, c
	cpl
	and [hl]
	ld [hl], a              ; the mark cleared
	ld a, b
	ld [wCvTile], a
	ld a, 1
	ld [wCvTile + 1], a     ; the last landed
	push de
	push hl
	ld l, b
	ld h, 0
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, hl              ; the tile's 16 bytes in
	ld a, [wCvDesc + CV_FIRST]
	add b                   ; the tile's background id
	swap a                  ; LCDC bit 4 is clear: ids 128 to 255 lie at
	ld e, a                 ; $8800, ids 0 to 127 at $9000
	and $0F
	or $80
	bit 3, a
	jr nz, .high
	or $10
.high
	ld d, a
	ld a, e
	and $F0
	ld e, a                 ; DE = its slot in video memory
	ld a, [wCvDesc + CV_BUF]
	add l
	ld l, a
	ld a, [wCvDesc + CV_BUF + 1]
	adc h
	ld h, a                 ; HL = its bytes in the buffer
	ldh a, [hLcdOff]
	and a
	jr z, .queue
	REPT 16                 ; a slot is 16-aligned: E never carries
	ld a, [hl+]
	ld [de], a
	inc e
	ENDR
	pop hl
	pop de
	jp .step
.queue
	push bc
	ld b, 16
	call QAppendEntry
	pop bc
	pop hl
	pop de
	jp .step

; The loaded canvas's cursor moved past the tile wCvTile names, when one
; landed, wrapping. BC, DE kept; A and HL die.
CvMoveCursor:
	ld a, [wCvTile + 1]
	and a
	ret z
	call CvCursor
	ld a, [wCvTile]
	inc a
	push hl
	ld hl, wCvDesc + CV_TILES
	cp [hl]
	pop hl
	jr nz, .at
	xor a
.at
	ld [hl+], a
	ld [hl], 0
	ret
