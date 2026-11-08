; Spike S2: the ROM side of the numeric torture test (10 ▸ S2, 04 §6).
; num.py writes ../../include/num_vectors.inc: the case records, the SIN8 and
; ATAN tables, the sin/rand/aim vectors and the literal cases. This ROM runs
; every case through SM83 routines and stores the results in wOut; num.py
; reads them back and compares them with ldh_num.py, the interpreter's core.
;
; Case record (16 bytes): op, type A, type B, common type, A[6], B[6].
; Type code: bits 0-2 width in bytes, bit 3 signed, bit 4 fixed (8 fraction bits).
; Operands are loaded, extended and converted to the common type, the op runs
; on 48-bit two's-complement buffers, and the result is wrapped to its type
; and written sign- or zero-extended as 6 bytes.

INCLUDE "num_vectors.inc"

DEF OP_END EQU 0
DEF OP_ADD EQU 1
DEF OP_SUB EQU 2
DEF OP_MUL EQU 3
DEF OP_FMUL EQU 4
DEF OP_IDIV EQU 5
DEF OP_IMOD EQU 6
DEF OP_FDIV EQU 7
DEF OP_LT EQU 8
DEF OP_EQ EQU 9
DEF OP_SATADD EQU 10
DEF OP_SATSUB EQU 11
DEF OP_MAX EQU 12
DEF OP_ASINT EQU 13
DEF OP_CAST EQU 14
DEF OP_NEG EQU 15
DEF OP_SHR EQU 16
DEF OP_FLOOR EQU 17
DEF OP_CEIL EQU 18
DEF OP_ROUND EQU 19
DEF OP_MUL8 EQU 20
DEF OP_FXMUL16 EQU 21
DEF OP_DIV16S EQU 22
DEF OP_MOD16S EQU 23

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "num wram", WRAM0
wDone:: db
wCase:: dw          ; pointer to the current case record
wTA:: db
wTB:: db
wTC:: db
wTR:: db            ; the result's type
wX:: ds 6
wY:: ds 6
wR:: ds 6
wA:: ds 6
wB:: ds 6
wQ:: ds 6
wRm:: ds 6
wT:: ds 6
wSgn:: db
wOutPtr:: dw
wRng0:: dw          ; the scene's default stream, seeded 1
wRng1:: dw          ; `rng bag seeded 7`
wSinFx:: ds 512     ; trunc(SIN8[i] * 256 / 127), computed here at boot

SECTION "num out", WRAMX
wOut:: ds 4000

SECTION "num", ROM0

Start:
	di
	ld sp, $E000
	xor a
	ld [wDone], a
	ld hl, wOut
	ld a, l
	ld [wOutPtr], a
	ld a, h
	ld [wOutPtr+1], a
	call BuildSinFx
	call RunCases
	call RunSin
	call RunRand
	call RunAim
	call RunLits
	ld a, 1
	ld [wDone], a
.idle
	jr .idle

; ---- 48-bit helpers ----------------------------------------------------------

MACRO COPY6 ; dst, src
	ld hl, \2
	ld de, \1
	ld b, 6
.l\@
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .l\@
ENDM

MACRO CLEAR6 ; dst
	ld hl, \1
	xor a
	ld b, 6
.l\@
	ld [hl+], a
	dec b
	jr nz, .l\@
ENDM

MACRO ADD6 ; dst += src
	ld hl, \2
	ld de, \1
	ld b, 6
	and a
.l\@
	ld a, [de]
	adc [hl]
	ld [de], a
	inc hl
	inc de
	dec b
	jr nz, .l\@
ENDM

MACRO SUB6 ; dst -= src (carry set on borrow)
	ld hl, \2
	ld de, \1
	ld b, 6
	and a
.l\@
	ld a, [de]
	sbc [hl]
	ld [de], a
	inc hl
	inc de
	dec b
	jr nz, .l\@
ENDM

MACRO SHL6 ; buf <<= 1, carry in = 0
	ld hl, \1
	ld b, 6
	and a
.l\@
	rl [hl]
	inc hl
	dec b
	jr nz, .l\@
ENDM

MACRO SHR6 ; buf >>= 1 logical, carry out = old bit 0
	ld hl, \1 + 5
	ld b, 6
	and a
.l\@
	rr [hl]
	dec hl
	dec b
	jr nz, .l\@
ENDM

; hl = buffer: two's-complement negate in place
Neg6:
	ld b, 6
	scf
.l
	ld a, [hl]
	cpl
	adc 0
	ld [hl+], a
	dec b
	jr nz, .l
	ret

; hl = buffer: a = $FF if negative (bit 47), else 0
Sign6:
	ld de, 5
	add hl, de
	ld a, [hl]
	add a
	sbc a
	ret

; hl = buffer: z if zero
Zero6:
	ld b, 6
	xor a
.l
	or [hl]
	inc hl
	dec b
	jr nz, .l
	and a
	ret

; hl = buffer: arithmetic shift right by 8 (one byte)
Asr8:
	ld d, h
	ld e, l
	inc hl
	ld b, 5
.l
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .l
	add a          ; a = old top byte: fill with its sign
	sbc a
	ld [de], a
	ret

; hl = buffer: shift left by 8 (one byte), zero fill
Shl8:
	ld de, 4
	add hl, de     ; hl = buf+4
	ld d, h
	ld e, l
	inc de         ; de = buf+5
	ld b, 5
.l
	ld a, [hl-]
	ld [de], a
	dec de
	dec b
	jr nz, .l
	xor a
	ld [de], a
	ret

; hl = buffer, c = type code: wrap to the type's width and re-extend
Wrap6:
	ld a, c
	and 7
	ld b, a        ; width in bytes (1..6)
	ld e, a
	ld d, 0
	add hl, de     ; hl = first byte beyond the width
	ld a, 6
	sub b
	ret z
	ld b, a        ; bytes to fill
	dec hl
	ld a, c
	and 8
	jr z, .unsigned
	ld a, [hl+]
	add a
	sbc a
	jr .fill
.unsigned
	inc hl
	xor a
.fill
	ld [hl+], a
	dec b
	jr nz, .fill
	ret

; hl = source raw (6 bytes), de = destination buffer, b = source type,
; c = destination (common) type. Copy, extend, convert, wrap.
LoadOp:
	push bc
	push de
	; copy all 6 bytes, then extend from the source width
	ld b, 6
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	pop hl         ; hl = destination
	pop bc
	push bc
	push hl
	ld c, b
	call Wrap6     ; extend per the source type
	pop hl
	pop bc
	; integer into a fixed type: shift up 8
	ld a, c
	and $10
	jr z, .nofix
	ld a, b
	and $10
	jr nz, .nofix
	push bc
	push hl
	call Shl8
	pop hl
	pop bc
.nofix
	jp Wrap6       ; wrap to the common type

; wR = wX * wY, low 48 bits
Mul6:
	COPY6 wA, wX
	COPY6 wB, wY
	CLEAR6 wR
	ld c, 48
.loop
	SHR6 wB
	jr nc, .skip
	ADD6 wR, wA
.skip
	SHL6 wA
	dec c
	jr nz, .loop
	ret

; unsigned wQ = wA / wB, wRm = wA % wB (restoring division)
UDiv6:
	COPY6 wQ, wA
	CLEAR6 wRm
	ld c, 48
.loop
	; (wRm:wQ) <<= 1
	ld hl, wQ
	ld b, 6
	and a
.s1
	rl [hl]
	inc hl
	dec b
	jr nz, .s1
	ld hl, wRm
	ld b, 6
.s2
	rl [hl]
	inc hl
	dec b
	jr nz, .s2
	; wT = wRm - wB
	COPY6 wT, wRm
	SUB6 wT, wB
	jr c, .no
	COPY6 wRm, wT
	ld hl, wQ
	set 0, [hl]
.no
	dec c
	jr nz, .loop
	ret

; signed truncating wQ = wX / wY, wRm = wX % wY (sign of the dividend).
; Division by zero yields all-ones / 0 (04 §6: the ROM's routine).
SDiv6:
	ld hl, wY
	call Zero6
	jr nz, .nz
	ld hl, wQ
	ld a, $FF
	ld b, 6
.ones
	ld [hl+], a
	dec b
	jr nz, .ones
	CLEAR6 wRm
	ret
.nz
	COPY6 wA, wX
	COPY6 wB, wY
	ld hl, wA
	call Sign6
	ld c, a        ; c = dividend sign
	ld hl, wB
	call Sign6
	xor c
	ld [wSgn], a   ; quotient sign
	ld a, c
	and a
	jr z, .apos
	push bc
	ld hl, wA
	call Neg6
	pop bc
.apos
	push bc
	ld hl, wB
	call Sign6
	and a
	jr z, .bpos
	ld hl, wB
	call Neg6
.bpos
	call UDiv6
	ld a, [wSgn]
	and a
	jr z, .qpos
	ld hl, wQ
	call Neg6
.qpos
	pop bc
	ld a, c
	and a
	ret z
	ld hl, wRm
	jp Neg6

; ---- the case runner ---------------------------------------------------------

RunCases:
	ld hl, Cases
.next
	ld a, [hl]
	cp OP_END
	ret z
	ld a, l
	ld [wCase], a
	ld a, h
	ld [wCase+1], a
	call OneCase
	ld a, [wCase]
	ld l, a
	ld a, [wCase+1]
	ld h, a
	ld de, 16
	add hl, de
	jr .next

OneCase:
	ld a, [hl+]
	ld e, a        ; e = op
	ld a, [hl+]
	ld [wTA], a
	ld a, [hl+]
	ld [wTB], a
	ld a, [hl+]
	ld [wTC], a
	ld [wTR], a
	push de
	push hl
	ld de, wX
	ld a, [wTA]
	ld b, a
	ld a, [wTC]
	ld c, a
	call LoadOp
	pop hl
	ld de, 6
	add hl, de
	ld de, wY
	ld a, [wTB]
	ld b, a
	ld a, [wTC]
	ld c, a
	call LoadOp
	pop de
	ld a, e
	add a
	ld e, a
	ld d, 0
	ld hl, OpTable
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	call .jphl
	; result in wR, type wTR: wrap, then append 6 bytes to wOut
	ld a, [wTR]
	ld c, a
	ld hl, wR
	call Wrap6
	ld hl, wR
	jp Emit6
.jphl
	jp hl

; hl = 6 bytes: append them to wOut
Emit6:
	ld b, 6
; hl = bytes, b = count
EmitN:
	ld a, [wOutPtr]
	ld e, a
	ld a, [wOutPtr+1]
	ld d, a
.l
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .l
	ld a, e
	ld [wOutPtr], a
	ld a, d
	ld [wOutPtr+1], a
	ret

OpTable:
	dw DoNone, DoAdd, DoSub, DoMul, DoFMul, DoIDiv, DoIMod, DoFDiv
	dw DoLt, DoEq, DoSatAdd, DoSatSub, DoMax, DoAsInt, DoCast, DoNeg
	dw DoShr, DoFloor, DoCeil, DoRound, DoMul8, DoFxMul16, DoDiv16s, DoMod16s

DoNone:
	ret

DoAdd:
	COPY6 wR, wX
	ADD6 wR, wY
	ret

DoSub:
	COPY6 wR, wX
	SUB6 wR, wY
	ret

DoMul:
	jp Mul6

DoFMul:
	call Mul6
	ld hl, wR
	jp Asr8

DoIDiv:
	call SDiv6
	COPY6 wR, wQ
	ret

DoIMod:
	call SDiv6
	COPY6 wR, wRm
	ret

DoFDiv:
	ld hl, wX
	call Shl8
	jr DoIDiv

; wR = 1 if wX < wY (signed, 48-bit) else 0; the result type is u8
DoLt:
	COPY6 wT, wX
	SUB6 wT, wY
	ld hl, wT
	call Sign6
	and 1
SetBool:
	push af
	CLEAR6 wR
	pop af
	ld [wR], a
	ld a, $01
	ld [wTR], a
	ret

DoEq:
	COPY6 wT, wX
	SUB6 wT, wY
	ld hl, wT
	call Zero6
	ld a, 0
	jr nz, SetBool
	inc a
	jr SetBool

; wM = the type's bound as a 48-bit value into wT: c = type, a = 0 min, 1 max
Bound:
	push af
	CLEAR6 wT
	pop af
	ld b, a
	ld a, c
	and 7
	ld e, a        ; width bytes
	ld a, c
	and 8
	jr nz, .signed
	; unsigned: min 0, max all-ones in width
	ld a, b
	and a
	ret z
	ld hl, wT
.ff
	ld a, $FF
	ld [hl+], a
	dec e
	jr nz, .ff
	ret
.signed
	ld hl, wT
	ld d, 0
	dec e
	add hl, de     ; hl = top byte of the width
	ld a, b
	and a
	jr nz, .smax
	; min: $80 at the top, $FF above it, 0 below
	ld [hl], $80
	inc hl
	ld a, 5
	sub e
.sfill
	jr z, .sdone
	ld [hl], $FF
	inc hl
	dec a
	jr .sfill
.sdone
	ret
.smax
	ld [hl], $7F
.sm
	ld a, e
	and a
	ret z
	dec hl
	ld [hl], $FF
	dec e
	jr .sm

; wR = clamp(wR, bounds of wTC)
Clamp:
	ld a, [wTC]
	ld c, a
	xor a
	call Bound     ; wT = min
	COPY6 wA, wR
	SUB6 wA, wT
	ld hl, wA
	call Sign6
	and a
	jr z, .notlow
	COPY6 wR, wT
	ret
.notlow
	ld a, [wTC]
	ld c, a
	ld a, 1
	call Bound     ; wT = max
	COPY6 wA, wT
	SUB6 wA, wR
	ld hl, wA
	call Sign6
	and a
	ret z
	COPY6 wR, wT
	ret

DoSatAdd:
	call DoAdd
	jp Clamp

DoSatSub:
	call DoSub
	jp Clamp

DoMax:
	COPY6 wT, wX
	SUB6 wT, wY
	ld hl, wT
	call Sign6
	and a
	jr nz, .y
	COPY6 wR, wX
	ret
.y
	COPY6 wR, wY
	ret

; `as` from fixed to an integer: asr 8, then the result type is type B
DoAsInt:
	COPY6 wR, wX
	ld hl, wR
	call Asr8
	ld a, [wTB]
	ld [wTR], a
	ret

DoCast:
	COPY6 wR, wX
	ld a, [wTB]
	ld [wTR], a
	ret

DoNeg:
	COPY6 wR, wX
	ld hl, wR
	jp Neg6

; arithmetic shift right by B's low byte
DoShr:
	COPY6 wR, wX
	ld a, [wY]
	and a
	ret z
	ld c, a
.l
	ld hl, wR + 5
	ld a, [hl]
	add a          ; carry = sign
	ld b, 6
.b
	rr [hl]
	dec hl
	dec b
	jr nz, .b
	dec c
	jr nz, .l
	ret

DoFloor:
	COPY6 wR, wX
	xor a
	ld [wR], a
	ret

DoCeil:
	COPY6 wR, wX
	CLEAR6 wT
	ld a, $FF
	ld [wT], a
	ADD6 wR, wT
	xor a
	ld [wR], a
	ret

; half away from zero: m = (|x| + $80) & ~$FF, negated back if x < 0
DoRound:
	COPY6 wR, wX
	ld hl, wR
	call Sign6
	ld [wSgn], a
	and a
	jr z, .pos
	ld hl, wR
	call Neg6
.pos
	CLEAR6 wT
	ld a, $80
	ld [wT], a
	ADD6 wR, wT
	xor a
	ld [wR], a
	ld a, [wSgn]
	and a
	ret z
	ld hl, wR
	jp Neg6

; ---- specialized routines, the shapes a compiler would emit -----------------

; u8 * u8 -> u16 by shift-and-add: a * e -> hl
Mul8x8:
	ld hl, 0
	ld d, 0
	ld b, 8
.l
	add hl, hl
	add a
	jr nc, .s
	add hl, de
.s
	dec b
	jr nz, .l
	ret

DoMul8:
	CLEAR6 wR
	ld a, [wY]
	ld e, a
	ld a, [wX]
	call Mul8x8
	ld a, l
	ld [wR], a
	ld a, h
	ld [wR+1], a
	ret

; unsigned bc * de -> 32 bits in wT[0..3]
Mul16x16u:
	xor a
	ld hl, wT
	ld [hl+], a
	ld [hl+], a
	ld [hl+], a
	ld [hl], a
	ld a, 16
.l
	push af
	; wT <<= 1 (32 bits)
	ld hl, wT
	sla [hl]
	inc hl
	rl [hl]
	inc hl
	rl [hl]
	inc hl
	rl [hl]
	; top bit of bc
	sla c
	rl b
	jr nc, .s
	ld hl, wT
	ld a, [hl]
	add e
	ld [hl+], a
	ld a, [hl]
	adc d
	ld [hl+], a
	ld a, [hl]
	adc 0
	ld [hl+], a
	ld a, [hl]
	adc 0
	ld [hl], a
.s
	pop af
	dec a
	jr nz, .l
	ret

; fx * fx: signed 16 x 16 via the unsigned product with two corrections,
; then bits 8..23 (arithmetic shift right 8, wrapped to 16)
DoFxMul16:
	ld a, [wX]
	ld c, a
	ld a, [wX+1]
	ld b, a
	ld a, [wY]
	ld e, a
	ld a, [wY+1]
	ld d, a
	push bc
	push de
	call Mul16x16u
	pop de
	pop bc
	; if bc < 0: high 16 -= de; if de < 0: high 16 -= bc
	bit 7, b
	jr z, .b1
	ld hl, wT + 2
	ld a, [hl]
	sub e
	ld [hl+], a
	ld a, [hl]
	sbc d
	ld [hl], a
.b1
	bit 7, d
	jr z, .b2
	ld hl, wT + 2
	ld a, [hl]
	sub c
	ld [hl+], a
	ld a, [hl]
	sbc b
	ld [hl], a
.b2
	CLEAR6 wR
	ld a, [wT+1]
	ld [wR], a
	ld a, [wT+2]
	ld [wR+1], a
	ret

; signed i16 / i16 truncating, remainder with the dividend's sign:
; hl / de -> bc quotient, hl remainder (unsigned 16/16 inside)
Div16s:
	ld a, h
	xor d
	ld [wSgn], a   ; bit 7: quotient sign
	ld a, h
	push af        ; bit 7: dividend sign
	bit 7, h
	jr z, .hp
	xor a
	sub l
	ld l, a
	sbc a
	sub h
	ld h, a
.hp
	bit 7, d
	jr z, .dp
	xor a
	sub e
	ld e, a
	sbc a
	sub d
	ld d, a
.dp
	; unsigned hl / de: quotient in bc, remainder in hl
	ld b, h
	ld c, l
	ld hl, 0
	ld a, 16
.l
	push af
	sla c
	rl b
	rl l
	rl h
	ld a, l
	sub e
	ld l, a
	ld a, h
	sbc d
	ld h, a
	jr nc, .fits
	add hl, de
	jr .n
.fits
	inc c
.n
	pop af
	dec a
	jr nz, .l
	ld a, [wSgn]
	bit 7, a
	jr z, .qp
	xor a
	sub c
	ld c, a
	sbc a
	sub b
	ld b, a
.qp
	pop af
	bit 7, a
	ret z
	xor a
	sub l
	ld l, a
	sbc a
	sub h
	ld h, a
	ret

MACRO DIV16S_CASE ; \1 = 0 quotient, 1 remainder
	CLEAR6 wR
	ld a, [wY]
	ld e, a
	ld a, [wY+1]
	ld d, a
	or e
	jr nz, .nz\@
	; by zero: all-ones / 0, as SDiv6
	ld a, \1
	and a
	ret nz
	ld a, $FF
	ld [wR], a
	ld [wR+1], a
	ret
.nz\@
	ld a, [wX]
	ld l, a
	ld a, [wX+1]
	ld h, a
	call Div16s
	IF \1 == 0
		ld a, c
		ld [wR], a
		ld a, b
		ld [wR+1], a
	ELSE
		ld a, l
		ld [wR], a
		ld a, h
		ld [wR+1], a
	ENDC
	ret
ENDM

DoDiv16s:
	DIV16S_CASE 0
DoMod16s:
	DIV16S_CASE 1

; ---- sin, rand, aim, literals -------------------------------------------------

; wSinFx[i] = trunc(SIN8[i] * 256 / 127) through the signed divider
BuildSinFx:
	ld c, 0
.l
	push bc
	CLEAR6 wX
	pop bc
	push bc
	ld b, 0
	ld hl, Sin8
	add hl, bc
	ld a, [hl]
	ld [wX+1], a   ; SIN8[i] << 8
	add a
	sbc a
	ld [wX+2], a
	ld [wX+3], a
	ld [wX+4], a
	ld [wX+5], a
	CLEAR6 wY
	ld a, 127
	ld [wY], a
	call SDiv6
	pop bc
	push bc
	ld b, 0
	ld hl, wSinFx
	add hl, bc
	add hl, bc
	ld a, [wQ]
	ld [hl+], a
	ld a, [wQ+1]
	ld [hl], a
	pop bc
	inc c
	jr nz, .l
	ret

; a = byte index: de = wSinFx[a]
SinAt:
	ld l, a
	ld h, 0
	add hl, hl
	ld de, wSinFx
	add hl, de
	ld a, [hl+]
	ld e, a
	ld d, [hl]
	ret

; vector: t (u16), period (u8). Out: index, sin (fx), cos (fx) = 5 bytes
RunSin:
	ld hl, SinVecs
.next
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a        ; bc = t
	ld a, [hl+]    ; period
	and a
	ret z          ; period 0 ends the list
	push hl
	push bc
	push af
	CLEAR6 wA
	CLEAR6 wB
	pop af
	pop bc
	ld [wB], a
	ld a, c
	ld [wA+1], a   ; t << 8
	ld a, b
	ld [wA+2], a
	call UDiv6
	ld a, [wQ]
	ld [wT], a
	call SinAt
	ld a, e
	ld [wT+1], a
	ld a, d
	ld [wT+2], a
	ld a, [wT]
	add 64
	call SinAt
	ld a, e
	ld [wT+3], a
	ld a, d
	ld [wT+4], a
	ld hl, wT
	ld b, 5
	call EmitN
	pop hl
	jr .next

; xorshift16 (7, 9, 8) on hl
Xorshift:
	; x ^= x << 7
	ld d, h
	ld e, l
	ld b, 7
.s7
	sla e
	rl d
	dec b
	jr nz, .s7
	ld a, l
	xor e
	ld l, a
	ld a, h
	xor d
	ld h, a
	; x ^= x >> 9
	ld a, h
	srl a
	xor l
	ld l, a
	; x ^= x << 8
	ld a, l
	xor h
	ld h, a
	ret

; vector: stream (0/1, $FF ends), a (i16), b (i16). Out: value (i16), state
RunRand:
	ld hl, 1
	ld a, l
	ld [wRng0], a
	ld a, h
	ld [wRng0+1], a
	ld hl, 7
	ld a, l
	ld [wRng1], a
	ld a, h
	ld [wRng1+1], a
	ld hl, RandVecs
.next
	ld a, [hl+]
	cp $FF
	ret z
	push hl
	ld hl, wRng0
	and a
	jr z, .s0
	ld hl, wRng1
.s0
	push hl
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	call Xorshift
	ld b, h
	ld c, l
	pop hl
	ld a, c
	ld [hl+], a
	ld [hl], b
	pop hl         ; hl = the vector's a
	push hl
	push bc
	CLEAR6 wA
	CLEAR6 wX
	CLEAR6 wB
	pop bc
	pop hl
	push bc        ; the new state
	ld a, c
	ld [wA], a
	ld a, b
	ld [wA+1], a   ; wA = next() as u16
	ld a, [hl+]
	ld [wX], a
	ld e, a
	ld a, [hl+]
	ld [wX+1], a
	ld d, a        ; de = a
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a        ; bc = b
	push hl
	; m = (b - a + 1) as u16
	ld a, c
	sub e
	ld c, a
	ld a, b
	sbc d
	ld b, a
	inc bc
	ld a, c
	ld [wB], a
	ld a, b
	ld [wB+1], a
	call UDiv6     ; wRm = next() mod m
	; value = a + rem, wrapped to i16
	ld a, [wX]
	ld hl, wRm
	add [hl]
	ld [wT], a
	ld a, [wX+1]
	inc hl
	adc [hl]
	ld [wT+1], a
	pop hl
	pop bc
	ld a, c
	ld [wT+2], a
	ld a, b
	ld [wT+3], a
	push hl
	ld hl, wT
	ld b, 4
	call EmitN
	pop hl
	jp .next

; vector: dx (i16), dy (i16), speed (fx), dirs (u8; 0 ends).
; Out: angle (u8), vx (fx), vy (fx) = 5 bytes
RunAim:
	ld hl, AimVecs
	ld a, [hl+]
	ld [wAimN], a
.next
	ld a, [hl+]
	ld [wX], a
	ld a, [hl+]
	ld [wX+1], a
	ld a, [hl+]
	ld [wY], a
	ld a, [hl+]
	ld [wY+1], a
	ld a, [hl+]
	ld [wSpeed], a
	ld a, [hl+]
	ld [wSpeed+1], a
	ld a, [hl+]
	ld [wDirs], a
	push hl
	call Arctan2
	; quantize: step = 256 / dirs; a = (a + step/2) & -step
	ld b, a
	ld a, [wDirs]
	call StepOf    ; a = step (0 means 256 dirs: step 1)
	ld c, a
	srl a
	add b
	ld b, a
	ld a, c
	cpl
	inc a          ; -step
	and b
	ld [wAimOut], a     ; the angle
	add 64
	call SinAt     ; de = cos
	call FxBySpeed
	ld a, [wR]
	ld [wAimOut+1], a
	ld a, [wR+1]
	ld [wAimOut+2], a
	ld a, [wAimOut]
	call SinAt
	call FxBySpeed
	ld a, [wR]
	ld [wAimOut+3], a
	ld a, [wR+1]
	ld [wAimOut+4], a
	ld hl, wAimOut
	ld b, 5
	call EmitN
	pop hl
	ld a, [wAimN]
	dec a
	ld [wAimN], a
	jr nz, .next
	ret

; a = dirs (a power of two; 0 stands for 256): a = 256 / dirs (1 for 256)
StepOf:
	and a
	jr nz, .n
	ld a, 1
	ret
.n
	ld c, a
	ld a, 2        ; step * dirs = 256
.l
	sla c
	jr c, .done
	sla a
	jr .l
.done
	ret

; de = an fx: wR = de * speed through DoFxMul16's routine
FxBySpeed:
	ld a, e
	ld [wX], a
	ld a, d
	ld [wX+1], a
	ld a, [wSpeed]
	ld [wY], a
	ld a, [wSpeed+1]
	ld [wY+1], a
	jp DoFxMul16

; wX = dx, wY = dy (i16): a = byte angle, y down
Arctan2:
	ld a, [wX]
	ld l, a
	ld a, [wX+1]
	ld h, a
	ld a, h
	ld [wSgnX], a
	call Abs16
	push hl        ; |dx|
	ld a, [wY]
	ld l, a
	ld a, [wY+1]
	ld h, a
	ld a, h
	ld [wSgnY], a
	call Abs16
	ld d, h
	ld e, l        ; de = |dy|
	pop hl         ; hl = |dx|
	ld a, h
	or l
	or d
	or e
	ret z          ; (0, 0): angle 0
	; c = 0 if |dy| <= |dx| else 1
	ld a, l
	sub e
	ld a, h
	sbc d          ; carry if |dx| < |dy|
	ld c, 0
	jr nc, .ord
	ld c, 1
	push hl
	ld h, d
	ld l, e
	pop de         ; swap: hl = max, de = min
.ord
	; ratio = min(255, (min << 8) / max)
	push bc
	push hl
	push de
	CLEAR6 wA
	CLEAR6 wB+0
	pop de
	pop hl
	ld a, e
	ld [wA+1], a
	ld a, d
	ld [wA+2], a
	ld a, l
	ld [wB], a
	ld a, h
	ld [wB+1], a
	call UDiv6
	pop bc
	ld a, [wQ+1]
	ld e, a
	ld a, [wQ]
	inc e
	dec e
	jr z, .fits
	ld a, 255
.fits
	ld l, a
	ld h, 0
	ld de, AtanTab
	add hl, de
	ld a, [hl]     ; octant angle 0..32
	bit 0, c
	jr z, .noswap
	ld b, a
	ld a, 64
	sub b
.noswap
	ld b, a
	ld a, [wSgnX]
	bit 7, a
	jr z, .xp
	ld a, 128
	sub b
	ld b, a
.xp
	ld a, [wSgnY]
	bit 7, a
	ld a, b
	ret z
	cpl
	inc a
	ret

Abs16:
	bit 7, h
	ret z
	xor a
	sub l
	ld l, a
	sbc a
	sub h
	ld h, a
	ret

; literal cases: the assembler's rounding of each decimal (RGBDS ROUND),
; emitted as words; compared with ldh_num.literal
RunLits:
	ld hl, Lits
	ld a, [hl+]
	ld b, a        ; count of words
	sla b
	jp EmitN

SECTION "aim signs", WRAM0
wSgnX:: db
wSgnY:: db
wSpeed:: dw
wDirs:: db
wAimN:: db
wAimOut:: ds 5
