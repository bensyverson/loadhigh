; A stored text shown (patterns.md Errata 212; 04 ▸ A stored text in the
; interpreter): a text value is its descriptor's number (0 the empty
; text), then the copies of the holes that named a local or a parameter
; when it was stored. TextShowTop appends what it shows at hTextPtr
; (queue.asm ▸ TextStart), as K9's pieces do, stopping before a piece
; that would pass hTextEnd, so no shown text overruns its buffer. Each
; descriptor (text_store.rs ▸ data) is a list of pieces, a kind byte
; then its operands:
;   0 end
;   1 a literal: dw its glyphs (a length, then glyph numbers)
;   2 a `u8` read now: dw its address
;   3 a `u16` read now: dw its address, db its width
;   4 a text place read now: dw its address (shown in turn)
;   5 a name read now: dw the byte's address, dw its names' table
;   6 a copied `u8`: db its offset into the copies
;   7 a copied `u16`: db its offset, db its width
;   8 a copied name: db its offset, dw its names' table
;   9 a fixed-point value read now: dw its address, db its widest cells,
;     db its bytes, db its format's kind, db its number (textfixed.asm)
;  10 a copied fixed-point value: db its offset, then as 9 after the address
; A names' table is a word per name, each a literal's address.

SECTION "textstore.asm:@LINE@:stored text words", HRAM
hTextEnd:: dw           ; the first cell a shown text may not reach
hTextDepth:: db         ; texts shown within texts, at most TEXT_DEPTH

SECTION "textstore.asm:@LINE@:stored text", ROM0

; Texts a stored text's place holes may nest; past it a text that shows
; itself (the interpreter's `text_shows_itself`) shows nothing more.
DEF TEXT_DEPTH EQU 8

; HL = a text value. A, BC and HL die; DE kept.
TextShowTop::
	xor a
	ldh [hTextDepth], a
TextShow::
	ldh a, [hTextDepth]
	cp TEXT_DEPTH
	ret nc
	inc a
	ldh [hTextDepth], a
	push de
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the descriptor's number
	or e
	jr z, .out
	push hl                 ; [SP] = the copies, for the whole walk
	ld h, d
	ld l, e
	add hl, hl
	ld de, TextDescs - 2
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the descriptor
.next
	ld a, [hl+]
	and a
	jr z, .done
	dec a
	jr z, .lit
	dec a
	jr z, .u8
	dec a
	jr z, .u16
	dec a
	jr z, .text
	dec a
	jp z, .name
	dec a
	jp z, .cu8
	dec a
	jp z, .cu16
	dec a
	jp z, .cname
	dec a
	jp z, .fixed
	jp .cfixed
.done
	pop hl
.out
	pop de
	ldh a, [hTextDepth]
	dec a
	ldh [hTextDepth], a
	ret
.stop
	pop hl
	jr .done

.lit
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the literal
	push hl
	ld a, [de]
	call TsFits
	jr c, .stop
	ld h, d
	ld l, e
	call TextLit
	pop hl
	jr .next

.u8
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
	push hl
.u8at                       ; DE = the byte, the walk's place pushed
IF DEF(TEXT_U8)
	ld a, 3
	call TsFits
	jr c, .stop
	ld a, [de]
	call TextU8
ENDC
	pop hl
	jp .next

.u16
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
	ld a, [hl+]
	push hl
.u16at                      ; DE = the value, A = its width
IF DEF(TEXT_U16)
	push af
	cp 5
	jr nc, .wide
	ld a, 5
.wide
	call TsFits
	jr c, .stop16
	ld a, [de]
	ld c, a
	inc de
	ld a, [de]
	ld b, a
	pop af
	call TextU16
ENDC
	pop hl
	jr .next
IF DEF(TEXT_U16)
.stop16
	pop af
	jr .stop
ENDC

.text
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
	push hl
	ld h, d
	ld l, e
	call TextShow
	pop hl
	jp .next

.name
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a                 ; BC = the names
	push hl
.nameat                     ; DE = the byte
	ld a, [de]
	call TsName
	jp c, .stop
	pop hl
	jp .next

; A copied hole: DE = the copies + its offset, then as its kind read now.
.cu8
	ld a, [hl+]
	pop de
	push de
	push hl
	add e
	ld e, a
	adc d
	sub e
	ld d, a
	jp .u8at
.cu16
	ld a, [hl+]
	pop de
	push de
	add e
	ld e, a
	adc d
	sub e
	ld d, a
	ld a, [hl+]
	push hl
	jp .u16at
.cname
	ld a, [hl+]
	pop de
	push de
	add e
	ld e, a
	adc d
	sub e
	ld d, a
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a
	push hl
	jp .nameat

; A fixed-point value (patterns.md Errata 241): its bytes into hFixRaw,
; its sign through the third, then shown where its widest fits.
.fixed
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
.fixedat                    ; DE = the value, HL = its widest cells
IF DEF(TEXT_FIXED)
	ld a, [hl+]
	ldh [hFixW], a          ; the widest, until TextFixed takes its width
	ld a, [hl+]
	push hl
	ld h, d
	ld l, e
	ld b, a                 ; B = the value's bytes
	ld c, LOW(hFixRaw)
.raw
	ld a, [hl+]
	ldh [c], a
	inc c
	dec b
	jr nz, .raw
	ld b, a
	ld a, c
	cp LOW(hFixRaw + 3)
	jr z, .rawn
	ld a, b
	add a
	sbc a
	ldh [c], a
.rawn
	pop hl
	ld a, [hl+]
	ld b, a                 ; B = the format's kind
	ld a, [hl+]
	ld c, a                 ; C = its number
	push hl
	push bc
	ldh a, [hFixW]
	call TsFits
	pop bc
	jp c, .stop
	call TextFixed
	pop hl
ENDC
	jp .next
.cfixed
	ld a, [hl+]
	pop de
	push de
	add e
	ld e, a
	adc d
	sub e
	ld d, a
	jr .fixedat

; A = glyphs: carry when fewer cells than that are left before hTextEnd.
; A and B die; C, D, E, H and L kept.
TsFits:
	push hl
	ld b, a
	ldh a, [hTextPtr]
	ld l, a
	ldh a, [hTextPtr + 1]
	ld h, a
	ldh a, [hTextEnd]
	sub l
	ld l, a
	ldh a, [hTextEnd + 1]
	sbc h                   ; A:L = the room, carry when past the end
	jr c, .out
	and a
	jr nz, .out             ; 256 cells or more, carry clear
	ld a, l
	cp b
.out
	pop hl
	ret

; BC = a names' table, A = an index: carry when the name does not fit,
; else it is shown. A, HL die.
TsName:
	ld l, a
	ld h, 0
	add hl, hl
	add hl, bc
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, [hl]
	push bc
	call TsFits
	pop bc
	ret c
	push bc
	call TextLit
	pop bc
	and a
	ret

; BC = a names' table, A = an index: the name shown, unchecked (K9's
; `Name` piece, whose widest name the lowering counted). A, B, HL die.
TextName::
	ld l, a
	ld h, 0
	add hl, hl
	add hl, bc
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	jp TextLit
