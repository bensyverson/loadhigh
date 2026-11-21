; S7 composite rows: lowerings for LIR ops that project/design/patterns.md
; (SHA-256 ce0e0b69…) has no row for. Each is a TABLE DEFECT, named by its
; X-id in the S7 finding, and composed from the table's own instruction
; forms; its M count is per instruction [Pan Docs timings] and checked by
; measurement only in aggregate. Rows the table does have are rows.inc /
; rows2.inc macros (S1's), used as they stand.
;
; Conventions S7 adds (finding ▸ Lowering conventions):
; - a proc or fn that never waits keeps its parameters and locals in a static
;   frame in WRAM (class `var`, [nn]); the table's `loc` is DE + k, which only
;   fits a script frame inside the owner record.
; - inout, actor and read-only record parameters are 2-byte addresses in that
;   frame (K2); `rarg` is "load the address, then ref.f" (XRARG + A4).
; - a value an op leaves in BC or A is consumed by the immediately following
;   store or Return without a tmp round trip; otherwise it goes through hT.

; X1 rarg: HL = the 2-byte address held in var nn. 8 M.
MACRO XRARG
	ld hl, \1
	ld a, [hl+]
	ld h, [hl]
	ld l, a
ENDM
; X2: var nn (2 bytes) = HL. 10 M (S8's form, from HL).
MACRO XSTHL
	ld a, l
	ld [\1], a
	ld a, h
	ld [\1 + 1], a
ENDM
; X3: argument = the address of the current owner's field k. A1 + X2 = 15 M.
MACRO XARGF ; slot, k
	A1 \2
	XSTHL \1
ENDM
; X4: argument = a constant address (a ROM record, a map handle). S6 x 2 = 12 M.
MACRO XARGC ; slot, addr
	ld a, LOW(\2)
	ld [\1], a
	ld a, HIGH(\2)
	ld [\1 + 1], a
ENDM
; Forward a 2-byte parameter: L6 + S8 = 20 M (rows).
MACRO XFWD ; to, from
	L6 \2
	S8 \1
ENDM
; X5 2-byte tmp <-> BC (L6/S8 at class tmp, ldh): 8 M each.
MACRO XLDT ; t
	ldh a, [\1]
	ld c, a
	ldh a, [\1 + 1]
	ld b, a
ENDM
MACRO XSTT ; t
	ld a, c
	ldh [\1], a
	ld a, b
	ldh [\1 + 1], a
ENDM
; X6 ref.f 2-byte load/store (L7/S7 through HL): A4 + 5 = 9 M (5 at k = 0).
MACRO XLW_REF ; k
IF (\1) != 0
	A4 \1
ENDC
	ld c, [hl]
	A2
	ld b, [hl]
ENDM
MACRO XSW_REF ; k
IF (\1) != 0
	A4 \1
ENDC
	ld [hl], c
	A2
	ld [hl], b
ENDM
; X7 2-byte [HL] +=/-= BC in place (W7 with a register operand). 10 M.
MACRO XADDW_HL
	ld a, [hl]
	add c
	ld [hl+], a
	ld a, [hl]
	adc b
	ld [hl], a
ENDM
MACRO XSUBW_HL
	ld a, [hl]
	sub c
	ld [hl+], a
	ld a, [hl]
	sbc b
	ld [hl], a
ENDM
; X8 signed 16-bit compare of two operands (C11's method at 2 bytes).
; XLTW_HB: C iff [HL] < BC. 20 M.  XLTW_BH: C iff BC < [HL]. 22 M.
MACRO XLTW_HB
	inc l
	ld a, [hl]
	xor $80
	ldh [hT7], a
	dec l
	ld a, b
	xor $80
	ld b, a
	ld a, [hl]
	sub c
	ldh a, [hT7]
	sbc b
ENDM
MACRO XLTW_BH
	ld a, b
	xor $80
	ld b, a
	inc l
	ld a, [hl]
	xor $80
	ldh [hT7], a
	dec l
	ld a, c
	sub [hl]
	ldh a, [hT7]
	ld c, a
	ld a, b
	sbc c
ENDM
; X9 16-bit == 0 test at HL (no 16-bit equality row). Z iff zero. 5 M.
MACRO XZW_HL
	ld a, [hl+]
	or [hl]
ENDM
; X10 BC = BC + zero-extended A (i16 + u8, the mixed-width row). 6 M.
MACRO XADDW_A
	add c
	ld c, a
	ld a, b
	adc 0
	ld b, a
ENDM
; X11 BC = tmp t + zero-extended A. 12 M.
MACRO XADDW_TA ; t
	ld c, a
	ldh a, [\1]
	add c
	ld c, a
	ldh a, [\1 + 1]
	adc 0
	ld b, a
ENDM
; X12 BC = BC -/+ tmp t (i16 - i16). 14 M.
MACRO XSUBW_T ; t
	ldh a, [\1]
	ld l, a
	ldh a, [\1 + 1]
	ld h, a
	ld a, c
	sub l
	ld c, a
	ld a, b
	sbc h
	ld b, a
ENDM
MACRO XADDW_T ; t
	ldh a, [\1]
	ld l, a
	ldh a, [\1 + 1]
	ld h, a
	ld a, c
	add l
	ld c, a
	ld a, b
	adc h
	ld b, a
ENDM
; X13 shifts (the table has no shift row). BC >>= 3 arithmetic 12 M;
; BC <<= n 4n M.
MACRO XSRAW3
	sra b
	rr c
	sra b
	rr c
	sra b
	rr c
ENDM
MACRO XSLW ; n
	REPT \1
	sla c
	rl b
	ENDR
ENDM
; X14 px [HL] += fx BC (fx -> px sign extension; W4 is i8 only). 25 M.
MACRO XADDPX_FX
	ld a, b
	add a
	sbc a
	ldh [hT7], a
	ld a, [hl]
	add c
	ld [hl+], a
	ld a, [hl]
	adc b
	ld [hl+], a
	ldh a, [hT7]
	ld c, a
	ld a, [hl]
	adc c
	ld [hl], a
ENDM
; X15 BC = floor(px at HL) as i16 (W6 is "0, addressing"; the loads). 6 M.
MACRO XFLOORW
	inc l
	ld c, [hl]
	inc l
	ld b, [hl]
ENDM
; X16 BC = ceil(px at HL) as i16 (no ceil row). 13 M frac 0, 13 M else.
MACRO XCEILW
	ld a, [hl+]
	ld c, [hl]
	inc l
	ld b, [hl]
	and a
	jr z, .x16\@
	inc bc
.x16\@
ENDM
; X17 px tmp t = ceil(px at HL) (the px value of ceil). 26 M frac 0, 27 else.
MACRO XCEILPX ; t
	ld a, [hl+]
	ld c, [hl]
	inc l
	ld b, [hl]
	and a
	jr z, .x17\@
	inc bc
.x17\@
	xor a
	ldh [\1], a
	XSTT \1 + 1
ENDM
; X18 px tmp t = BC as px (i16 -> px; W4/W5 cover i8/u8 only). 12 M.
MACRO XI16PX ; t
	xor a
	ldh [\1], a
	XSTT \1 + 1
ENDM
; X19 px tmp t = floor(px at HL). 21 M.
MACRO XFLOORPX ; t
	XFLOORW
	xor a
	ldh [\1], a
	XSTT \1 + 1
ENDM
; X20 copy a px field (HL at its frac byte) to var nn (M1, per byte). 20 M.
MACRO XPX_TO_V ; nn
	ld a, [hl]
	ld [\1], a
	A2
	ld a, [hl]
	ld [\1 + 1], a
	A2
	ld a, [hl]
	ld [\1 + 2], a
ENDM
; X21 copy var px to var px (M1 via A: L2 + S1 per byte). 24 M.
MACRO XPX_VV ; to, from
	ld a, [\2]
	ld [\1], a
	ld a, [\2 + 1]
	ld [\1 + 1], a
	ld a, [\2 + 2]
	ld [\1 + 2], a
ENDM
; X22 the props_at call: cx (var i16) to hT0..1, cy (var i16) to hT2..3,
; HL = the map handle from var m; call. (B8's operands-to-tmp form.) 50 M + routine.
MACRO XPROPS ; m, cx, cy
	ld a, [\2]
	ldh [hT0], a
	ld a, [\2 + 1]
	ldh [hT1], a
	ld a, [\3]
	ldh [hT2], a
	ld a, [\3 + 1]
	ldh [hT3], a
	XRARG \1
	call PropsAt
ENDM
; X23 a 16-bit `+= imm` on a var: A3 + W7 = 15 M (rows).
MACRO XINCV ; nn, imm
	A3 \1
	W7 LOW(\2), HIGH(\2)
ENDM
; W7 as a macro (rows.inc has W1/W2 only).
MACRO W7 ; lo, hi
	ld a, [hl]
	add \1
	ld [hl+], a
	ld a, [hl]
	adc \2
	ld [hl], a
ENDM
; S5 through a reference: [HL + k] = n. A4 + 3 = 7 M (3 at k = 0).
MACRO XS5R ; k, n
IF (\1) != 0
	A4 \1
ENDC
	ld [hl], \2
ENDM
; B4 through a reference: [HL + k] -= 1 (u8). 10 M.
MACRO XDECR ; k
	A4 \1
	ld a, [hl]
	sub 1
	ld [hl], a
ENDM
; K14 on pressed / released (the row names held; the forms are the same). 5 M.
MACRO K14P
	ldh a, [hPressed]
	and \1
ENDM
MACRO K14R
	ldh a, [hReleased]
	and \1
ENDM
; C8 as frozen after Errata 1 (16-bit signed x at HL vs imm). C: x < imm. 14 M.
MACRO C8 ; lo, hi
	inc l
	ld a, [hl]
	xor $80
	ld b, a
	dec l
	ld a, [hl]
	sub \1
	ld a, b
	sbc (\2) ^ $80
ENDM
; L5 (row): Load ref.f u8 -> A. A4 + ld a, [hl] = 6 M (2 at k = 0: the A4 of
; offset 0 is folded, as in X6).
MACRO L5 ; k
IF (\1) != 0
	A4 \1
ENDC
	ld a, [hl]
ENDM
; X24 BC = -BC (no 16-bit negate row). 8 M.
MACRO XNEGW
	ld a, c
	cpl
	ld c, a
	ld a, b
	cpl
	ld b, a
	inc bc
ENDM
; X25 BC += imm (i16 + const in registers). 8 M.
MACRO XADDWI ; lo, hi
	ld a, c
	add \1
	ld c, a
	ld a, b
	adc \2
	ld b, a
ENDM
; X26 BC -= var nn (2 bytes). 13 M.
MACRO XSUBW_V ; nn
	ld hl, \1
	ld a, c
	sub [hl]
	ld c, a
	inc hl
	ld a, b
	sbc [hl]
	ld b, a
ENDM
; X27 signed px compare of two px tmps: C iff x < y (C11 with both operands
; already in tmp: the y-hi and x-hi prep, then the chain). 30 M.
MACRO XLTPX_TT ; x, y
	ldh a, [\2 + 2]
	xor $80
	ld b, a
	ldh a, [\1 + 2]
	xor $80
	ld c, a
	ldh a, [\2]
	ld l, a
	ldh a, [\1]
	sub l
	ldh a, [\2 + 1]
	ld l, a
	ldh a, [\1 + 1]
	sbc l
	ld a, c
	sbc b
ENDM
; T6 as frozen after Errata 2 (rows.inc's T6 is the retired resume-first
; form): timer first, at t. 24 M.
MACRO T6N ; t, label, n
	A1 \1
	ld [hl], LOW(\3)
	A2
	ld [hl], HIGH(\3)
	A2
	ld [hl], HIGH(\2)
	A2
	ld [hl], LOW(\2)
	ret
ENDM
; L7 (row) as a macro: 2-byte fld -> BC. 10 M.
MACRO L7 ; k
	A1 \1
	ld c, [hl]
	A2
	ld b, [hl]
ENDM
; S7 (row): BC -> 2-byte fld. 10 M.
MACRO S7 ; k
	A1 \1
	ld [hl], c
	A2
	ld [hl], b
ENDM
; C4 (row) for u8 `<= n`: cp n + 1, C = true. 2 M.
MACRO C4LE ; n
	cp (\1) + 1
ENDM
; L6 (row): 2-byte var -> BC. 10 M.  S8 (row): BC -> 2-byte var. 10 M.
MACRO L6 ; nn
	ld a, [\1]
	ld c, a
	ld a, [\1 + 1]
	ld b, a
ENDM
MACRO S8 ; nn
	ld a, c
	ld [\1], a
	ld a, b
	ld [\1 + 1], a
ENDM
; X28 the per-kind offset table (06 ▸ Data layout's fallback): HL = a slot
; base -> HL = the slot's field, its offset read from a page-aligned ROM table
; indexed by the kind byte (+0, and $3F). 11 M (A4: 4).
MACRO XA4T ; table
	ld a, [hl]
	and $3F
	ld c, a
	ld b, HIGH(\1)
	ld a, [bc]
	add l
	ld l, a
ENDM
; X29 i8 (A) -> i16 into tmp t (Cast; W4 is i8 -> px). 8 M.
MACRO XI8T ; t
	ldh [\1], a
	add a
	sbc a
	ldh [\1 + 1], a
ENDM
; X30 i8 (A) -> i16 in BC. 4 M.
MACRO XI8W
	ld c, a
	add a
	sbc a
	ld b, a
ENDM
; X31 px at HL (frac byte) += i16 BC: the integer bytes only (px with i16 is
; px, the fraction unchanged). 11 M.
MACRO XADDPX_W
	inc l
	XADDW_HL
ENDM
; X32 u8 (A) -> u16 in BC (Cast). 3 M.
MACRO XU8W
	ld c, a
	ld b, 0
ENDM
; Lever 1 (05 ▸ std.platformer ▸ Cost): props_at specialized for a map that is
; a compile-time constant: its width, height, row table (page-aligned) and
; flag table are immediates, and the call is inlined. KMAP_* are the
; program's. 58 M on the in-map path.
MACRO XPROPS_K ; cx var, cy var -> A = flags
	ld a, [\1 + 1]
	and a
	jr nz, .solid\@
	ld a, [\1]
	cp KMAP_W
	jr nc, .solid\@
	ld a, [\2 + 1]
	and a
	jr nz, .none\@
	ld a, [\2]
	cp KMAP_H
	jr nc, .none\@
	add a
	add LOW(KMAP_ROWS)
	ld l, a
	ld h, HIGH(KMAP_ROWS)
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, [\1]
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld l, [hl]
	ld h, HIGH(KMAP_FLAGS)
	ld a, [hl]
	jr .done\@
.solid\@
	ld a, PF_SOLID
	jr .done\@
.none\@
	xor a
.done\@
ENDM
; The props_at call as the kernel writes it: generic, or Lever 1's.
MACRO PROPS ; m, cx, cy
IF DEF(LEVER_PROPS)
	XPROPS_K \2, \3
ELSE
	XPROPS \1, \2, \3
ENDC
ENDM
; A map parameter: forwarded generically; under Lever 1 the specialized fns
; take no map, so nothing is passed.
MACRO XFWDM ; to, from
IF !DEF(LEVER_PROPS)
	XFWD \1, \2
ENDC
ENDM
MACRO XARGCM ; slot, addr
IF !DEF(LEVER_PROPS)
	XARGC \1, \2
ENDC
ENDM
