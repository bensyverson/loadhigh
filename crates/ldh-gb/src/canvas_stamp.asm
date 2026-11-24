; `stamp(c, s, frame, x, y)` (04 §7 ▸ Canvases; 05-kernel-draw), on
; canvas.asm's descriptor and helpers, which ldh-gb embeds first; linked in a
; program that stamps (ldh-ir's `Kernel::Stamp`), so one that does not has
; none of it.
;
; The art is canvases.rs's table, baked by ldh-ir's `bake_frame` (the
; reading the interpreter stamps from too): StampSheets holds each sprite's
; sheet by the sprite's number (a word, 0 for a sprite no stamp names), a
; sheet is `db` its frames and a word for each frame, a frame is `db` its
; objects and then each object, `db dx, dy, rows` and its rows, two bytes a
; pixel row (the low plane, then the high), flips applied, every pixel past
; the sprite's declared frame already clear. A pixel's color index is its
; ink and index 0 leaves the canvas as it was, so an object's opaque pixels
; are the bits of its two planes' OR.
;
; Each row is shifted into the canvas's bit columns: its pixels fall in the
; byte of x's column of tiles, from bit x % 8, and the rest in the next
; column's byte (when the canvas has one), each byte merged under the mask
; of the pixels the row sets, its tile marked dirty when a byte changes.
; The ROM stops (CvStop) for a frame past the sprite's frames, as the
; interpreter does.

SECTION "canvas_stamp.asm:@LINE@:canvas stamp", ROM0

; HL = a pixel row's low-plane byte, D = the low plane's pixels to set, E =
; the high plane's (both zero where the pixel is clear): those pixels set,
; the others kept, the tile marked dirty when a byte changed.
CvStampByte:
	ld a, d
	or e
	ret z                   ; nothing of this row falls in this byte
	cpl
	ld c, a                 ; C = the pixels kept
	ld a, [hl]
	and c
	or d
	ld d, a                 ; D = the low plane now
	xor [hl]
	ld [hl], d
	inc hl
	ld b, a                 ; B = the low plane's changed bits
	ld a, [hl]
	and c
	or e
	ld e, a
	xor [hl]
	ld [hl], e
	or b
	ret z                   ; nothing changed: nothing to land
	jp CvMarkAt

; D = a row's low plane, E = its high, wStX and wStY the pixel its first bit
; is: the row merged into the loaded canvas, clipped at its right edge.
CvStampRow:
	ld a, [wStX]
	and 7
	ld b, a                 ; B = the shift right into x's byte
	ld hl, 0                ; H, L = the planes' bits carried into the next
	jr z, .shifted
.shift
	srl d
	rr h
	srl e
	rr l
	dec b
	jr nz, .shift
.shifted
	push hl                 ; the next column's planes
	push de                 ; this column's
	ld a, [wStX]
	ld b, a
	ld a, [wStY]
	ld c, a
	call CvRowAddr
	pop de
	call CvStampByte
	ld a, [wStX]
	and 7
	jr z, .last             ; the row ends with its byte
	ld a, [wStX]
	rrca
	rrca
	rrca
	and $1F
	inc a                   ; the next column of tiles
	ld b, a
	ld a, [wCvDesc + CV_COLS]
	cp b
	jr z, .last
	jr c, .last             ; the canvas ends here
	ld a, b
	add a
	add a
	add a
	ld b, a                 ; B = x of its first pixel
	ld a, [wStY]
	ld c, a
	call CvRowAddr
	pop de
	jp CvStampByte
.last
	pop de
	ret

; `stamp(c, s, frame, x, y)`: A = the handle, wCvArgs = the sprite's number,
; the frame, x, y.
CanvasStamp::
	push de
	call CvLoad
	ld a, [wCvArgs]
	ld l, a
	ld h, 0
	add hl, hl
	ld bc, StampSheets
	add hl, bc
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the sprite's sheet
	or h
	jp z, CvStop            ; no art: the lowering refuses this
	ld a, [hl+]             ; its frames
	ld b, a
	ld a, [wCvArgs + 1]
	cp b
	jp nc, CvStop           ; a frame past the sprite's
	ld e, a
	ld d, 0
	add hl, de
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the frame's objects
	ld a, [hl+]
	and a
	jr z, .done
	ld [wStObjs], a
	ld a, l
	ld [wStCur], a
	ld a, h
	ld [wStCur + 1], a
.object
	ld a, [wStCur]
	ld l, a
	ld a, [wStCur + 1]
	ld h, a
	ld a, [hl+]
	ld b, a                 ; B = dx
	ld a, [hl+]
	ld c, a                 ; C = dy
	ld a, [hl+]
	ld [wStRows], a
	push hl                 ; the object's rows
	ld a, [wCvArgs + 2]
	add b
	jr c, .skip             ; x + dx is past a byte: right of the canvas
	ld b, a
	ld a, [wCvDesc + CV_WIDTH]
	dec a
	cp b
	jr c, .skip             ; right of the canvas
	ld a, b
	ld [wStX], a
	ld a, [wCvArgs + 3]
	add c
	jr c, .skip             ; below the canvas
	ld [wStY], a
	pop hl
.row
	ld a, [wStY]
	ld c, a
	ld a, [wCvDesc + CV_HEIGHT]
	dec a
	cp c
	jr c, .rest             ; below the canvas: so are the rows after
	ld a, [hl+]
	ld d, a
	ld a, [hl+]
	ld e, a
	or d
	jr z, .clear            ; a row of color 0 sets nothing
	push hl
	call CvStampRow
	pop hl
.clear
	ld a, [wStY]
	inc a
	ld [wStY], a
	ld a, [wStRows]
	dec a
	ld [wStRows], a
	jr nz, .row
	jr .next
.skip
	pop hl                  ; the object's rows, none of them drawn
.rest
	ld a, [wStRows]         ; the rows left, two bytes each
	add a
	add l
	ld l, a
	jr nc, .next
	inc h
.next
	ld a, l
	ld [wStCur], a
	ld a, h
	ld [wStCur + 1], a
	ld hl, wStObjs
	dec [hl]
	jp nz, .object
.done
	pop de
	ret
