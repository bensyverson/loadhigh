; A stored text shown (patterns.md Errata 212; 04 ▸ A stored text in the
; interpreter): a text value is its descriptor's number (0 the empty
; text), then the copies of the holes that named a local or a parameter
; when it was stored. TextShowTop appends what it shows at hTextPtr
; (queue.asm ▸ TextStart), as K9's pieces do, stopping before a piece
; that would pass wTextEnd, so no shown text overruns its buffer. Each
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
;  11 an integer read now, 12 a copied one: as 9 and 10, but its bytes' byte
;     is its bytes, plus $40, plus $80 when it is signed (textfixed.asm ▸
;     TextInt)
;  14 a text copied as its glyphs when stored (04 Revision 1133): db its
;     offset into the copies, which hold a count then the glyphs
;  13 an element of a base at an index (04 Revision 1130): db the
;     kind it shows (2, 3, 4, 5, 9 or 11), dw its base (offset included),
;     dw its stride, db how its index is read (0 none, 1 a `u8` at an
;     address, 2 a `u16` at one, 3 a copied `u8`, 4 a copied `u16`), dw
;     that address or offset, then that kind's operands after its address
; A names' table is a word per name, each a literal's address.

; The words are WRAM's, which ldh-lower places (ldh-ir
; lir::Kernel::TextStore; patterns.md Errata 402): a stored text is shown
; only when drawn, and HRAM's 127 bytes did not hold every kernel's words.
; In order: wTextEnd (2) the first cell a shown text may not reach;
; wTextDepth texts shown within texts, at most TEXT_DEPTH; wTextTail the
; cells a text's parked tail takes (TextPark).

SECTION "textstore.asm:@LINE@:stored text", ROM0

; Texts a stored text's place holes may nest, the language's limit
; (ldh-tables MAX_TEXT_DEPTH; rulings ▸ Hundred-seventeenth round 3); past
; it a text shows nothing more, where the interpreter stops with the debug
; check `text_too_deep`, or `text_shows_itself` for a text that shows
; itself.
DEF TEXT_DEPTH EQU 8

; HL = a text value. A, BC and HL die; DE kept.
TextShowTop::
	xor a
	ld [wTextDepth], a
TextShow::
	ld a, [wTextDepth]
	cp TEXT_DEPTH
	ret nc
	inc a
	ld [wTextDepth], a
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
	jp z, .lit
	dec a
	jp z, .u8
	dec a
	jp z, .u16
	dec a
	jp z, .text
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
	dec a
	jp z, .cfixed
	dec a
	jp z, .fixed            ; 11: an integer, its address as a fixed-point value's
	dec a
	jp z, .cfixed           ; 12: its offset as a fixed-point value's
IF DEF(TEXT_ELEM)
	dec a
	jp z, .elem
ENDC
IF DEF(TEXT_GLYPHS)
	jp .cglyphs             ; 14
ENDC
.done
	pop hl
.out
	pop de
	ld a, [wTextDepth]
	dec a
	ld [wTextDepth], a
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
	ld a, [de]              ; the cells it takes: its digits, not its widest
	cp 10
	ld a, 1
	jr c, .u8n
	ld a, [de]
	cp 100
	ld a, 2
	jr c, .u8n
	ld a, 3
.u8n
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
	ld a, [de]
	ld l, a
	inc de
	ld a, [de]
	dec de
	ld h, a                 ; HL = the value; B = its digits
	ld b, 1
	ld a, l
	sub 10
	ld a, h
	sbc 0
	jr c, .u16d
	inc b
	ld a, l
	sub 100
	ld a, h
	sbc 0
	jr c, .u16d
	inc b
	ld a, l
	sub LOW(1000)
	ld a, h
	sbc HIGH(1000)
	jr c, .u16d
	inc b
	ld a, l
	sub LOW(10000)
	ld a, h
	sbc HIGH(10000)
	jr c, .u16d
	inc b
.u16d
	pop af
	push af                 ; A = the width: the cells are the more
	cp b
	jr nc, .wide
	ld a, b
.wide
	call TsFits
	jp c, .stop16
	ld a, [de]
	ld c, a
	inc de
	ld a, [de]
	ld b, a
	pop af
	call TextU16
ENDC
	pop hl
	jp .next
IF DEF(TEXT_U16)
.stop16
	pop af
	jp .stop
ENDC

.text
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
.textat                     ; DE = the text place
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

; A fixed-point value (patterns.md Errata 241): its bytes into wFixRaw,
; its sign through the third, then shown where its widest fits.
.fixed
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
.fixedat                    ; DE = the value, HL = its widest cells
IF DEF(TEXT_FIXED)
	ld a, [hl+]
	ld [wFixW], a          ; the widest, until TextFixed takes its width
	ld a, [hl+]
	push hl
	ld h, d
	ld l, e
	ld [wFixInt], a        ; its spec: bytes, and for an integer $40 and $80 if signed
	and 7
	ld b, a                 ; B = the value's bytes
	ld de, wFixRaw          ; on one page: E steps through it
.raw
	ld a, [hl+]
	ld [de], a
	inc e
	dec b
	jr nz, .raw
	ld b, a
	ld a, [wFixInt]
	bit 6, a
	jr nz, .intext
	ld a, e
	cp LOW(wFixRaw + 3)
	jr z, .rawn
	ld a, b
	add a
	sbc a
	ld [de], a
	jr .rawn
.intext                     ; an integer: its sign (or 0) through the fourth byte
	rla
	ld a, 0
	jr nc, .ifill
	ld a, b
	add a
	sbc a
.ifill
	ld b, a
.ifl
	ld a, e
	cp LOW(wFixRaw + 4)
	jr z, .rawn
	ld a, b
	ld [de], a
	inc e
	jr .ifl
.rawn
	pop hl
	ld a, [hl+]
	ld b, a                 ; B = the format's kind
	ld a, [hl+]
	ld c, a                 ; C = its number
	push hl
	push bc
	ld a, [wFixW]
	call TsFits
	pop bc
	jr nc, .fixshow
	; Less room than its widest: shown into the stack to count its cells.
	ld a, [wFixW]
	call TsDry
	jp c, .stop
	jr .fixed_done
.fixshow
	call TextNum
.fixed_done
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

IF DEF(TEXT_GLYPHS)
; Copied glyphs: DE = the copies + its offset, shown as a literal is.
.cglyphs
	ld a, [hl+]
	pop de
	push de
	add e
	ld e, a
	adc d
	sub e
	ld d, a
	push hl
	ld a, [de]
	call TsFits
	jp c, .stop
	ld h, d
	ld l, e
	call TextLit
	pop hl
	jp .next
ENDC

IF DEF(TEXT_ELEM)
; An element: its place, base + index * stride, into DE, then shown as
; its kind's piece read now. [SP] = the copies on entry, as for any piece.
.elem
	ld a, [hl+]
	ld b, a                 ; B = the kind it shows
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a
	push de                 ; the base
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the stride
	ld a, [hl+]
	ld c, a
	push bc                 ; B = the kind, C = the index's mode
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a                 ; BC = the index's address or offset
	push hl                 ; [SP] the walk, +2 kind and mode, +4 base, +6 copies
	ld hl, sp + 2
	ld a, [hl]
	cp 3
	jr c, .eread
	ld hl, sp + 6
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	add hl, bc
	ld b, h
	ld c, l                 ; BC = the copy
	ld hl, sp + 2
	ld a, [hl]
	sub 2                   ; a copied `u8` as one at BC, a `u16` too
.eread                      ; A = 0 none, 1 a `u8` at BC, 2 a `u16` at BC
	ld hl, 0
	and a
	jr z, .eindex
	dec a
	ld a, [bc]
	ld l, a
	jr z, .eindex
	inc bc
	ld a, [bc]
	ld h, a
.eindex                     ; HL = the index: HL * DE into HL
	ld b, h
	ld c, l
	ld hl, 0
	ld a, 16
.emul
	add hl, hl
	sla c
	rl b
	jr nc, .eskip
	add hl, de
.eskip
	dec a
	jr nz, .emul
	pop bc                  ; BC = the walk
	pop de
	ld a, d                 ; A = the kind it shows
	pop de
	add hl, de
	ld d, h
	ld e, l                 ; DE = the element
	ld h, b
	ld l, c                 ; HL = the walk, [SP] = the copies
	cp 2
	jr z, .eu8
	cp 3
	jr z, .eu16
	cp 4
	jp z, .textat
	cp 5
	jr z, .ename
	jp .fixedat             ; 9 or 11, its widest next
.eu8
	push hl
	jp .u8at
.eu16
	ld a, [hl+]
	push hl
	jp .u16at
.ename
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a
	push hl
	jp .nameat
ENDC

IF DEF(TEXT_FIXED)
DEF DRY_CELLS EQU 32

; B = a fixed-point format's kind, C = its number, wFixRaw = the value,
; A = its widest cells: its glyphs shown at hTextPtr if all fit before
; wTextEnd, else carry and nothing shown. They are written into the stack
; first, so that a hole showing less than its widest is drawn whole near
; the end of the buffer. One whose widest passes DRY_CELLS cells is
; refused (carry) unread, which is no divergence: only a `{x:W}` or
; `{x:0W}` with W of 33 or more is that wide (a `{x:.N}`'s widest is at
; most 15, N being at most MAX_DECIMALS 8, and a bare one's 10), and it
; always shows exactly W cells, so it does not fit at all. A, BC, DE, HL
; die.
TsDry:
	cp DRY_CELLS + 1
	jr c, .count
	scf
	ret
.count
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a                 ; DE = the real end, which TextFixed keeps
	add sp, -DRY_CELLS
	ld hl, sp + 0
	ld a, l
	ldh [hTextPtr], a
	ld a, h
	ldh [hTextPtr + 1], a
	call TextNum
	ld hl, sp + 0
	ldh a, [hTextPtr]
	sub l
	ld c, a                 ; C = the cells it took
	ld a, e
	ldh [hTextPtr], a
	ld a, d
	ldh [hTextPtr + 1], a
	ld a, c
	call TsFits
	ld b, 1
	jr c, .done
	dec b
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec c
	jr nz, .copy
	ld a, e
	ldh [hTextPtr], a
	ld a, d
	ldh [hTextPtr + 1], a
.done
	add sp, DRY_CELLS
	ld a, b
	rra                     ; carry = not shown
	ret
ENDC

; A = glyphs: carry when fewer cells than that are left before wTextEnd.
; A and B die; C, D, E, H and L kept.
TsFits:
	push hl
	ld b, a
	ldh a, [hTextPtr]
	ld l, a
	ldh a, [hTextPtr + 1]
	ld h, a
	ld a, [wTextEnd]
	sub l
	ld l, a
	ld a, [wTextEnd + 1]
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

IF DEF(TEXT_MAX)
; A text's pieces after its first stored text, rendered first (text.rs ▸
; format), are parked at the top of the buffer's TEXT_MAX cells, so the
; stored text and what comes before it end where the tail begins: the
; stored text is cut only when the whole passes TEXT_MAX, never for the
; widest a later hole could take. hTextPtr = the tail's end on entry.

; HL = the buffer's start: the tail from there to hTextPtr moves up to end
; at HL + TEXT_MAX, wTextTail its cells, hTextPtr = HL again. DE kept.
TextPark::
	push de
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a                 ; DE = the tail's end
	ld a, e
	sub l
	ld [wTextTail], a
	push hl
	ld bc, TEXT_MAX
	add hl, bc              ; HL = where the parked tail ends
	ld a, [wTextTail]
	ld b, a
	and a
	jr z, .done
.copy
	dec de
	ld a, [de]
	dec hl
	ld [hl], a
	dec b
	jr nz, .copy
.done
	pop hl
	ld a, l
	ldh [hTextPtr], a
	ld a, h
	ldh [hTextPtr + 1], a
	pop de
	ret

; HL = the buffer's start: wTextEnd = the parked tail's first cell.
TextSetEnd::
	ld bc, TEXT_MAX
	add hl, bc
	ld a, [wTextTail]
	ld c, a
	ld a, l
	sub c
	ld [wTextEnd], a
	ld a, h
	sbc 0
	ld [wTextEnd + 1], a
	ret

; HL = the buffer's start: the parked tail moves down to hTextPtr, which
; moves past it. A head that ran into the tail (a text the interpreter
; stops past 128 glyphs) leaves the tail where it is. DE kept.
TextUnpark::
	push de
	ld a, [wTextTail]
	and a
	jr z, .out
	ld c, a
	ld de, TEXT_MAX
	add hl, de
	ld a, l
	sub c
	ld l, a
	ld a, h
	sbc 0
	ld h, a                 ; HL = the parked tail
	ldh a, [hTextPtr]
	ld e, a
	ldh a, [hTextPtr + 1]
	ld d, a                 ; DE = the head's end
	ld a, l
	sub e
	ld a, h
	sbc d
	jr nc, .copy            ; the head ends at or before the tail
	ld d, h
	ld e, l
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec c
	jr nz, .copy
	ld a, e
	ldh [hTextPtr], a
	ld a, d
	ldh [hTextPtr + 1], a
.out
	pop de
	ret
ENDC
