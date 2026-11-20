; `ring<T, N>`'s push and pop (patterns.md Errata 37; ldh-interp ring.rs):
; a ring is a header of two bytes (its oldest item's index, its count),
; which a scene's start clears with its record, and N items of S bytes,
; N × S at most 256. An item moves through a buffer. Each routine takes HL = the
; ring's descriptor in ROM (rings.rs ▸ data):
; { dw header, dw items, db N, db S, dw buffer }. N is at most 128, so an
; index plus a count stays within a byte.

SECTION "rings.asm:@LINE@:rings", ROM0

; push: the buffer's item on top; a full ring first drops its oldest
; (question 600). DE kept.
RingPush::
	push de
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the header, HL = the items' entry
	ld a, [de]
	ld b, a                 ; B = the oldest's index
	inc de
	ld a, [de]
	ld c, a                 ; C = the count, DE = its byte
	inc hl
	inc hl                  ; HL = N
	cp [hl]
	jr nc, .full
	inc a
	ld [de], a              ; one more
	ld a, b
	add c                   ; the slot past the newest, mod N
	cp [hl]
	jr c, .slot
	sub [hl]
	jr .slot
.full
	ld a, b                 ; the oldest's slot takes the new item
	inc a
	cp [hl]
	jr c, .nowrap
	xor a
.nowrap
	dec de
	ld [de], a              ; the next oldest is now the oldest
	ld a, b
.slot
	dec hl
	dec hl
	call RingSlot
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	pop de
	ret

; pop: A = 1 and the top item taken off into the buffer, or A = 0 when
; the ring is empty. DE kept.
RingPop::
	push de
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the header, HL = the items' entry
	ld a, [de]
	ld b, a                 ; B = the oldest's index
	inc de
	ld a, [de]              ; the count
	and a
	jr z, .empty
	dec a
	ld [de], a              ; one fewer
	add b                   ; the newest's slot, mod N
	inc hl
	inc hl
	cp [hl]
	jr c, .ok
	sub [hl]
.ok
	dec hl
	dec hl
	call RingSlot
.copy
	ld a, [de]
	ld [hl+], a
	inc de
	dec b
	jr nz, .copy
	pop de
	ld a, 1
	ret
.empty
	pop de
	xor a
	ret

; HL = a descriptor's items entry, A = a slot: DE = the slot's first
; byte, HL = the buffer, B = S.
RingSlot:
	ld b, a
	push hl
	inc hl
	inc hl
	inc hl
	ld c, [hl]              ; C = S
	xor a
	inc b
	jr .test
.mul
	add c
.test
	dec b
	jr nz, .mul
	ld e, a                 ; E = slot × S
	pop hl
	ld a, [hl+]
	add e
	ld e, a
	ld a, [hl+]
	adc 0                   ; the items may cross a page (Errata 211)
	ld d, a
	inc hl
	ld b, [hl]              ; B = S
	inc hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the buffer
	ret
