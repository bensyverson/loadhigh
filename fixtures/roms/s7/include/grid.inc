; std.grid (design 05 ▸ std.grid ▸ The bodies), hand-lowered from
; project/design/patterns.md (SHA-256 ce0e0b69…) rows and S7's composites.
; The program defines before including: HERO0 (the one non-Pushable Gridded
; kind's slot), CRATE0, CRATE_N, CRATE_SIZE (the one Pushable kind's pool),
; G_CELL (Gridded/Pushable `cell`'s shared offset) and CellOffTbl.
;
; The two layouts S7 measures (05 ▸ The two lowerings):
;   default: `cell` at a shared offset; a dynamic-kind `.cell` is A4 G_CELL.
;   PERKIND: a dynamic-kind `.cell` reads the kind byte and indexes the
;     page-aligned CellOffTbl (X28). The walks are unrolled kind by kind, so
;     the walk variable's kind is fixed per segment and its offset constant.
;   PERKIND + KINDLOOP: the walks are one loop over a list of kinds, so the
;     walk variable's `.cell` goes through the table too, on every slot.

; HL = an actor reference of dynamic kind -> HL = its cell.
MACRO CELL_DYN
IF DEF(PERKIND)
	XA4T CellOffTbl
ELSE
	A4 G_CELL
ENDC
ENDM
; HL = the walk variable's cell (the walk variable's slot base is in DE).
MACRO CELL_WALK
IF DEF(KINDLOOP)
	ld h, d
	ld l, e
	XA4T CellOffTbl
ELSE
	A1 G_CELL
ENDC
ENDM
; A protocol walk over the one Pushable pool (no row: CW_POOL's slot test and
; step, with the walk variable in DE; DE is saved around the walk). The loop
; counter is a static byte, since the body's calls clobber BC.
MACRO WALK_BEGIN ; counter var
	push de
	ld de, CRATE0
	S6 \1, CRATE_N
.slot\@
	ld a, [de]
	add a
	jr z, .next\@
	jr c, .next\@
ENDM
DEF DIR_UP EQU 0
DEF DIR_DOWN EQU 1
DEF DIR_LEFT EQU 2
DEF DIR_RIGHT EQU 3

SECTION "grid frames", WRAM0
pu_mover: dw
pu_dir: db
pu_level: dw
pu_props: dw
pu_to: dw
pu_beyond: dw
pu_i: db
pl_mover: dw
pl_to: dw
pl_from: dw
ah_c: dw
ah_d: db
bk_m: dw
bk_c: dw
sm_a: dw
sm_b: dw
pa_c: dw
pa_i: db
at_c: dw
at_i: db
cp_n: dw
sp_i: db
sp_n: db

SECTION "grid", ROM0

; proc push(mover: Gridded, dir: Dir, level: map, props: tileprops) -> bool
GridPush::
PushBegin::
	XRARG pu_mover                  ; let to = ahead(mover.cell, dir)
	CELL_DYN
	ld c, [hl]
	A2
	ld b, [hl]
	S8 ah_c
	L2 pu_dir
	S1 ah_d
	call Ahead
	S8 pu_to
	XFWD bk_m, pu_level             ; if blocked(level, to) { return false }
	XFWD bk_c, pu_to
	call Blocked
	and a
	jr z, .walk
	xor a
	ret
.walk
	push de                         ; for p in Pushable  (the walk: no row)
	ld de, CRATE0
	S6 pu_i, CRATE_N
.slot
	ld a, [de]
	add a
	jp z, .next
	jp c, .next
	CELL_WALK                       ;   if same(p.cell, to)
	ld c, [hl]
	A2
	ld b, [hl]
	S8 sm_a
	XFWD sm_b, pu_to
	call Same
	and a
	jp z, .next
	XFWD ah_c, pu_to                ;     let beyond = ahead(to, dir)
	L2 pu_dir
	S1 ah_d
	call Ahead
	S8 pu_beyond
	XFWD bk_m, pu_level             ;     if blocked(level, beyond) || pushable_at(beyond)
	XFWD bk_c, pu_beyond
	call Blocked
	and a
	jr nz, .false
	XFWD pa_c, pu_beyond
	call PushableAt
	and a
	jr nz, .false
	ld h, d                         ;     place(p, beyond)  (K2: p's address)
	ld l, e
	XSTHL pl_mover
	XFWD pl_to, pu_beyond
	call Place
	pop de
	XRARG pu_mover                        ;     mover.cell = to
	CELL_DYN
	ld a, [pu_to]                  ;   (the value after the address: X28 uses BC)
	ld [hl], a
	A2
	ld a, [pu_to + 1]
	ld [hl], a
	ld a, 1                         ;     return true
	ret
.false
	pop de                          ;       { return false }
	xor a
	ret
.next
	ld a, e
	add CRATE_SIZE
	ld e, a
	jr nc, .nc
	inc d
.nc
	ld hl, pu_i
	dec [hl]
	jp nz, .slot
	pop de
	XRARG pu_mover                        ; mover.cell = to
	CELL_DYN
	ld a, [pu_to]                  ;   (the value after the address: X28 uses BC)
	ld [hl], a
	A2
	ld a, [pu_to + 1]
	ld [hl], a
	ld a, 1                         ; return true
	ret

; proc place(mover: Gridded, to: Cell)
Place::
	XRARG pl_mover                  ; let from = mover.cell
	CELL_DYN
	ld c, [hl]
	A2
	ld b, [hl]
	S8 pl_from
	L2 pl_to                        ; mover.pos.x += cell_px((to.x as i16) - (from.x as i16))
	XI8T hT0
	L2 pl_from
	XI8W
	XSTT hT2
	XLDT hT0
	XSUBW_T hT2
	S8 cp_n
	call CellPx
	XRARG pl_mover
	A4 2
	XADDPX_W
	L2 pl_to + 1                    ; mover.pos.y += cell_px((to.y as i16) - (from.y as i16))
	XI8T hT0
	L2 pl_from + 1
	XI8W
	XSTT hT2
	XLDT hT0
	XSUBW_T hT2
	S8 cp_n
	call CellPx
	XRARG pl_mover
	A4 5
	XADDPX_W
	XRARG pl_mover                        ; mover.cell = to
	CELL_DYN
	ld a, [pl_to]                  ;   (the value after the address: X28 uses BC)
	ld [hl], a
	A2
	ld a, [pl_to + 1]
	ld [hl], a
	ret

; fn ahead(c: Cell, d: Dir) -> Cell   (a 2-byte record returned in BC)
Ahead::
	L2 ah_d                         ; if d == Dir.up { return Cell(x: c.x, y: c.y - 1) }
	C1 DIR_UP
	jr nz, .1
	L2 ah_c
	S3 hT0
	L2 ah_c + 1
	sub 1
	S3 hT1
	XLDT hT0
	ret
.1
	L2 ah_d                         ; if d == Dir.down { … c.y + 1 }
	C1 DIR_DOWN
	jr nz, .2
	L2 ah_c
	S3 hT0
	L2 ah_c + 1
	add 1
	S3 hT1
	XLDT hT0
	ret
.2
	L2 ah_d                         ; if d == Dir.left { … c.x - 1 }
	C1 DIR_LEFT
	jr nz, .3
	L2 ah_c
	sub 1
	S3 hT0
	L2 ah_c + 1
	S3 hT1
	XLDT hT0
	ret
.3
	L2 ah_c                         ; return Cell(x: c.x + 1, y: c.y)
	add 1
	S3 hT0
	L2 ah_c + 1
	S3 hT1
	XLDT hT0
	ret

; fn blocked(m: map, c: Cell) -> bool { return props_at(m, c.x as i16, c.y as i16).solid }
Blocked::
	L2 bk_c
	XI8T hT0
	L2 bk_c + 1
	XI8T hT2
	XRARG bk_m
	call PropsAt
	and PF_SOLID
	ret z
	ld a, 1
	ret

; fn same(a: Cell, b: Cell) -> bool { return a.x == b.x && a.y == b.y }
Same::
	L2 sm_a
	ld b, a                         ; C7 against a var
	L2 sm_b
	ld c, a
	ld a, b
	cp c
	jr nz, .f
	L2 sm_a + 1
	ld b, a
	L2 sm_b + 1
	ld c, a
	ld a, b
	cp c
	jr nz, .f
	ld a, 1
	ret
.f
	xor a
	ret

; fn pushable_at(c: Cell) -> bool { return any(Pushable, same(it.cell, c)) }
PushableAt::
	push de                         ; any(Pushable, …): the walk (no row)
	ld de, CRATE0
	S6 pa_i, CRATE_N
.slot
	ld a, [de]
	add a
	jr z, .next
	jr c, .next
	CELL_WALK
	ld c, [hl]
	A2
	ld b, [hl]
	S8 sm_a
	XFWD sm_b, pa_c
	call Same
	and a
	jr z, .next
	pop de
	ld a, 1
	ret
.next
	ld a, e
	add CRATE_SIZE
	ld e, a
	jr nc, .nc
	inc d
.nc
	ld hl, pa_i
	dec [hl]
	jr nz, .slot
	pop de
	xor a
	ret

; fn at(c: Cell) -> Gridded?   (BC = the slot address, 0 for none: a
; protocol-typed optional reference has no row)
At::
	ld hl, HERO0                    ; for g in Gridded: Hero, then Crate's pool
	ld a, [hl]
	add a
	jr z, .crates
	jr c, .crates
	A4 G_CELL                       ;   (Hero's kind is fixed in this segment)
	ld c, [hl]
	A2
	ld b, [hl]
	S8 sm_a
	XFWD sm_b, at_c
	call Same
	and a
	jr z, .crates
	ld bc, HERO0
	ret
.crates
	push de
	ld de, CRATE0
	S6 at_i, CRATE_N
.slot
	ld a, [de]
	add a
	jr z, .next
	jr c, .next
	CELL_WALK
	ld c, [hl]
	A2
	ld b, [hl]
	S8 sm_a
	XFWD sm_b, at_c
	call Same
	and a
	jr z, .next
	ld b, d
	ld c, e
	pop de
	ret
.next
	ld a, e
	add CRATE_SIZE
	ld e, a
	jr nc, .nc
	inc d
.nc
	ld hl, at_i
	dec [hl]
	jr nz, .slot
	pop de
	ld bc, 0
	ret

; fn cell_px(n: i16) -> i16 { return n << CELL_SHIFT }
CellPx::
	L6 cp_n
	XSLW 4
	ret

; fn slide_px(i: u8, n: u8) -> i16 { return (((i as u16) << CELL_SHIFT) / (n as u16)) as i16 }
SlidePx::
	L2 sp_i
	XU8W
	XSLW 4
	XSTT hT0
	L2 sp_n
	S3 hT2
	call DivU16U8                   ; u16 / u16 has no row (B8 is 8-bit); n <= 255
	ret

; __divu16_8: BC = hT0..1 / hT2 (restoring, 16 steps). A runtime routine
; S7 adds for slide_px.
DivU16U8::
	ldh a, [hT0]
	ld c, a
	ldh a, [hT1]
	ld b, a
	ldh a, [hT2]
	ld l, a
	xor a
	ld h, 16
.bit
	sla c
	rl b
	rla
	jr c, .sub
	cp l
	jr c, .keep
.sub
	sub l
	inc c
.keep
	dec h
	jr nz, .bit
	ret
