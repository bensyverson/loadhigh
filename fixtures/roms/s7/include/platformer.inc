; std.platformer (design 05 ▸ std.platformer ▸ The bodies), hand-lowered from
; project/design/patterns.md (SHA-256 ce0e0b69…) rows and S7's composites (rows7.inc,
; X-ids). One source line per comment; the rows below it are its lowering.
; Every proc and fn here never waits, so its frame is static (rows7.inc ▸
; conventions). Body (the `k` parameter) and v2 (`pos`) arrive by address.

; Body field offsets (a 20-byte ROM record).
DEF BD_ACCEL    EQU 0
DEF BD_DECEL    EQU 2
DEF BD_MAXX     EQU 4
DEF BD_GRAVITY  EQU 6
DEF BD_MAXFALL  EQU 8
DEF BD_JUMP     EQU 10
DEF BD_RELEASE  EQU 12
DEF BD_COYOTE   EQU 14
DEF BD_BUFFER   EQU 15
DEF BD_BOXX     EQU 16
DEF BD_BOXY     EQU 17
DEF BD_BOXW     EQU 18
DEF BD_BOXH     EQU 19
; State: grounded, was_grounded, coyote_left, buffer_left, hurt.
DEF SB_GROUNDED EQU 0
DEF SB_WAS      EQU 1
DEF SB_COYOTE   EQU 2
DEF SB_BUFFER   EQU 3
DEF SB_HURT     EQU 4
; Hit: ground, exit, picked, pickup.x, pickup.y.

SECTION "platformer frames", WRAM0
ctl_vel: dw
ctl_body: dw
ctl_k: dw
acc_vel: dw
acc_k: dw
ag_vel: dw
ag_k: dw
tj_vel: dw
tj_body: dw
tj_k: dw
tj_want: db
tj_can: db
st_pos: dw
st_vel: dw
st_body: dw
st_k: dw
st_level: dw
st_landed: db
st_hit: ds 5
mx_pos: dw
mx_vel: dw
mx_k: dw
mx_level: dw
mx_r0: dw
mx_r1: dw
mx_edge: dw
mx_c: dw
my_pos: dw
my_vel: dw
my_k: dw
my_level: dw
my_wb: dw
my_c0: dw
my_c1: dw
my_edge: dw
my_r: dw
my_fa: db
tc_body: dw
tc_pos: dw
tc_k: dw
tc_level: dw
tc_hit: ds 5
tc_c0: dw
tc_c1: dw
tc_r1: dw
tc_r: dw
tr_body: dw
tr_hit: dw
tr_level: dw
tr_r: dw
tr_c0: dw
tr_c1: dw
tr_c: dw
tr_p: db
cb_m: dw
cb_c: dw
cb_r0: dw
cb_r1: dw
cb_r: dw
rb_m: dw
rb_r: dw
rb_c0: dw
rb_c1: dw
rb_ledges: db
rb_c: dw
rb_p: db
bl_pos: dw
bl_k: dw
br_pos: dw
br_k: dw
bt_pos: dw
bt_k: dw
bb_pos: dw
bb_k: dw
co_p: dw
cs_c: dw
sa_m: dw
sa_x: ds 3
sa_y: ds 3
sa_cx: dw
sa_cy: dw
e_l: dw                  ; Lever 2: the box edges, kept per axis
e_r: dw
e_t: dw
e_b: dw
ed_pos: dw
ed_k: dw

SECTION "platformer", ROM0

; ---- control: velocities ---------------------------------------------------
; proc control(inout vel: vel2, inout body: State, k: Body)
Control::
	XFWD acc_vel, ctl_vel           ; accelerate(&vel, k)
	XFWD acc_k, ctl_k
	call Accelerate
	XFWD ag_vel, ctl_vel            ; apply_gravity(&vel, k)
	XFWD ag_k, ctl_k
	call ApplyGravity
	XFWD tj_vel, ctl_vel            ; try_jump(&vel, &body, k)
	XFWD tj_body, ctl_body
	XFWD tj_k, ctl_k
	call TryJump
	ret

; proc accelerate(inout vel: vel2, k: Body)
Accelerate:
	K14 J_RIGHT                     ; if held.right && !held.left
	jr z, .elif1
	K14 J_LEFT
	jr nz, .elif1
	XRARG acc_k                     ;   vel.x += k.accel
	XLW_REF BD_ACCEL
	XRARG acc_vel
	XADDW_HL
	XRARG acc_k                     ;   if vel.x > k.max_x
	XLW_REF BD_MAXX
	XRARG acc_vel
	XLTW_BH
	ret nc
	XRARG acc_k                     ;     vel.x = k.max_x
	XLW_REF BD_MAXX
	XRARG acc_vel
	XSW_REF 0
	ret
.elif1
	K14 J_LEFT                      ; else if held.left && !held.right
	jr z, .elif2
	K14 J_RIGHT
	jr nz, .elif2
	XRARG acc_k                     ;   vel.x -= k.accel
	XLW_REF BD_ACCEL
	XRARG acc_vel
	XSUBW_HL
	XRARG acc_k                     ;   if vel.x < -k.max_x
	XLW_REF BD_MAXX
	XNEGW
	XSTT hT0
	XLDT hT0
	XRARG acc_vel
	XLTW_HB
	ret nc
	XRARG acc_k                     ;     vel.x = -k.max_x
	XLW_REF BD_MAXX
	XNEGW
	XSTT hT0
	XLDT hT0
	XRARG acc_vel
	XSW_REF 0
	ret
.elif2
	XRARG acc_vel                   ; else if vel.x > 0
	C8 1, 0
	jr c, .elif3
	XRARG acc_k                     ;   vel.x -= k.decel
	XLW_REF BD_DECEL
	XRARG acc_vel
	XSUBW_HL
	XRARG acc_vel                   ;   if vel.x < 0 { vel.x = 0 }
	C8 0, 0
	ret nc
	XRARG acc_vel
	ld [hl], 0
	A2
	ld [hl], 0
	ret
.elif3
	XRARG acc_vel                   ; else if vel.x < 0
	C8 0, 0
	ret nc
	XRARG acc_k                     ;   vel.x += k.decel
	XLW_REF BD_DECEL
	XRARG acc_vel
	XADDW_HL
	XRARG acc_vel                   ;   if vel.x > 0 { vel.x = 0 }
	C8 1, 0
	ret c
	XRARG acc_vel
	ld [hl], 0
	A2
	ld [hl], 0
	ret

; proc apply_gravity(inout vel: vel2, k: Body)
ApplyGravity:
	XRARG ag_k                      ; vel.y += k.gravity
	XLW_REF BD_GRAVITY
	XRARG ag_vel
	A4 2
	XADDW_HL
	XRARG ag_k                      ; if vel.y > k.max_fall
	XLW_REF BD_MAXFALL
	XRARG ag_vel
	A4 2
	XLTW_BH
	ret nc
	XRARG ag_k                      ;   vel.y = k.max_fall
	XLW_REF BD_MAXFALL
	XRARG ag_vel
	XSW_REF 2
	ret

; proc try_jump(inout vel: vel2, inout body: State, k: Body)
TryJump:
	K14P J_A                        ; let want = pressed.a || body.buffer_left > 0
	jr nz, .w1
	XRARG tj_body
	L5 SB_BUFFER
	C4LE 0
	jr c, .w0
.w1
	S6 tj_want, 1
	jr .wd
.w0
	S6 tj_want, 0
.wd
	XRARG tj_body                   ; let can = body.grounded || body.coyote_left > 0
	L5 SB_GROUNDED
	and a
	jr nz, .c1
	XRARG tj_body
	L5 SB_COYOTE
	C4LE 0
	jr c, .c0
.c1
	S6 tj_can, 1
	jr .cd
.c0
	S6 tj_can, 0
.cd
	K14P J_A                        ; if pressed.a { body.buffer_left = k.buffer }
	jr z, .else1
	XRARG tj_k
	L5 BD_BUFFER
	S3 hT0
	XRARG tj_body
	L4 hT0
	S4 SB_BUFFER
	jr .fi1
.else1
	XRARG tj_body                   ; else if body.buffer_left > 0 { -= 1 }
	L5 SB_BUFFER
	C4LE 0
	jr c, .fi1
	XRARG tj_body
	XDECR SB_BUFFER
.fi1
	XRARG tj_body                   ; if !body.grounded && body.coyote_left > 0
	L5 SB_GROUNDED
	and a
	jr nz, .fi2
	XRARG tj_body
	L5 SB_COYOTE
	C4LE 0
	jr c, .fi2
	XRARG tj_body                   ;   body.coyote_left -= 1
	XDECR SB_COYOTE
.fi2
	L2 tj_want                      ; if want && can
	and a
	jr z, .fi3
	L2 tj_can
	and a
	jr z, .fi3
	XRARG tj_k                      ;   vel.y = k.jump
	XLW_REF BD_JUMP
	XRARG tj_vel
	XSW_REF 2
	XRARG tj_body                   ;   body.buffer_left = 0
	XS5R SB_BUFFER, 0
	XRARG tj_body                   ;   body.coyote_left = 0
	XS5R SB_COYOTE, 0
.fi3
	K14R J_A                        ; if released.a && vel.y < k.release
	ret z
	XRARG tj_k
	XLW_REF BD_RELEASE
	XRARG tj_vel
	A4 2
	XLTW_HB
	ret nc
	XRARG tj_k                      ;   vel.y = k.release
	XLW_REF BD_RELEASE
	XRARG tj_vel
	XSW_REF 2
	ret

; ---- step: positions, axis by axis -------------------------------------------
; proc step(inout pos: v2, inout vel: vel2, inout body: State, k: Body, level: map) -> Hit
Step::
StepBegin::
IF DEF(LEVER_BOX)
	XFWD ed_pos, st_pos             ; (Lever 2: both axes' edges once at entry)
	XFWD ed_k, st_k
	call EdgesX
	call EdgesY
ENDC
	XFWD mx_pos, st_pos             ; move_x(&pos, &vel, k, level)
	XFWD mx_vel, st_vel
	XFWD mx_k, st_k
	XFWDM mx_level, st_level
	call MoveX
	XFWD my_pos, st_pos             ; let landed = move_y(&pos, &vel, k, level)
	XFWD my_vel, st_vel
	XFWD my_k, st_k
	XFWDM my_level, st_level
	call MoveY
	S1 st_landed
	XRARG st_body                   ; body.was_grounded = body.grounded
	L5 SB_GROUNDED
	S3 hT0
	XRARG st_body
	L4 hT0
	S4 SB_WAS
	L2 st_landed                    ; body.grounded = landed
	S3 hT0
	XRARG st_body
	L4 hT0
	ld c, a                         ; S4 at k = 0
	ld [hl], c
	L2 st_landed                    ; if landed { body.coyote_left = k.coyote }
	and a
	jr z, .fi
	XRARG st_k
	L5 BD_COYOTE
	S3 hT0
	XRARG st_body
	L4 hT0
	S4 SB_COYOTE
.fi
TouchBegin::
	XFWD tc_body, st_body           ; var hit = touch(&body, pos, k, level)
	XFWD tc_pos, st_pos
	XFWD tc_k, st_k
	XFWDM tc_level, st_level
	call Touch
TouchEnd::
	L2 tc_hit                       ;   (the record result, copied: M1 per byte)
	S1 st_hit
	L2 tc_hit + 1
	S1 st_hit + 1
	L2 tc_hit + 2
	S1 st_hit + 2
	L2 tc_hit + 3
	S1 st_hit + 3
	L2 tc_hit + 4
	S1 st_hit + 4
	L2 st_landed                    ; hit.ground = landed
	S1 st_hit
	ret                             ; return hit (st_hit is the return slot)

; Two box-edge and cell calls the moves share, as macros of their rows.
MACRO CELL_OF_BOX ; dest var, box fn, its pos slot, its k slot, from pos, from k
IF DEF(LEVER_BOX)
	L6 BOXE_\2                      ; (Lever 2: the kept edge)
ELSE
	XFWD \3, \5
	XFWD \4, \6
	call \2
ENDC
	S8 co_p
	call CellOf
	S8 \1
ENDM
DEF BOXE_BoxLeft EQUS "e_l"
DEF BOXE_BoxRight EQUS "e_r"
DEF BOXE_BoxTop EQUS "e_t"
DEF BOXE_BoxBottom EQUS "e_b"
; An edge as a value: the box fn's call, or Lever 2's kept edge.
MACRO BOX_EDGE ; box fn, its pos slot, its k slot, from pos, from k
IF DEF(LEVER_BOX)
	L6 BOXE_\1
ELSE
	XFWD \2, \4
	XFWD \3, \5
	call \1
ENDC
ENDM
MACRO EDGES_AGAIN ; axis fn: after a move or snap on that axis (Lever 2 only)
IF DEF(LEVER_BOX)
	call \1
ENDC
ENDM

; proc move_x(inout pos: v2, inout vel: vel2, k: Body, level: map)
MoveX:
	XRARG mx_vel                    ; if vel.x == 0 { return }
	XZW_HL
	ret z
	XRARG mx_vel                    ; pos.x += vel.x
	XLW_REF 0
	XRARG mx_pos
	XADDPX_FX
	EDGES_AGAIN EdgesX
	CELL_OF_BOX mx_r0, BoxTop, bt_pos, bt_k, mx_pos, mx_k        ; let r0 = cell_of(box_top(pos, k))
	CELL_OF_BOX mx_r1, BoxBottom, bb_pos, bb_k, mx_pos, mx_k     ; let r1 = cell_of(box_bottom(pos, k))
	XRARG mx_vel                    ; if vel.x > 0
	C8 1, 0
	jp c, .left
	BOX_EDGE BoxRight, br_pos, br_k, mx_pos, mx_k   ;   let edge = box_right(pos, k)
	S8 mx_edge
	L6 mx_edge                      ;   let c = cell_of(edge)
	S8 co_p
	call CellOf
	S8 mx_c
	XFWDM cb_m, mx_level             ;   if col_blocks(level, c, r0, r1)
	XFWD cb_c, mx_c
	XFWD cb_r0, mx_r0
	XFWD cb_r1, mx_r1
	call ColBlocks
	and a
	ret z
	XFWD cs_c, mx_c                 ;     pos.x = ceil(pos.x) - (edge - cell_start(c) + 1)
	call CellStart
	XSTT hT0
	L6 mx_edge
	XSUBW_T hT0
	XSTT hT0
	ld hl, hT0
	W7 1, 0
	XRARG mx_pos
	XCEILPX hT2
	XLDT hT0
	XI16PX hT5
	ld hl, hT2
	W3 sub, sbc, hT5, hT2
	XRARG mx_pos
	M1_FROM_TMP hT2
	XRARG mx_vel                    ;     vel.x = 0
	ld [hl], 0
	A2
	ld [hl], 0
	EDGES_AGAIN EdgesX
	ret
.left
	BOX_EDGE BoxLeft, bl_pos, bl_k, mx_pos, mx_k    ;   let edge = box_left(pos, k)
	S8 mx_edge
	L6 mx_edge                      ;   let c = cell_of(edge)
	S8 co_p
	call CellOf
	S8 mx_c
	XFWDM cb_m, mx_level             ;   if col_blocks(level, c, r0, r1)
	XFWD cb_c, mx_c
	XFWD cb_r0, mx_r0
	XFWD cb_r1, mx_r1
	call ColBlocks
	and a
	ret z
	L6 mx_c                         ;     pos.x = floor(pos.x) + (cell_start(c + 1) - edge)
	XADDWI 1, 0
	S8 cs_c
	call CellStart
	XSUBW_V mx_edge
	XSTT hT0
	XRARG mx_pos
	XFLOORPX hT2
	XLDT hT0
	XI16PX hT5
	ld hl, hT2
	W3 add, adc, hT5, hT2
	XRARG mx_pos
	M1_FROM_TMP hT2
	XRARG mx_vel                    ;     vel.x = 0
	ld [hl], 0
	A2
	ld [hl], 0
	EDGES_AGAIN EdgesX
	ret

; proc move_y(inout pos: v2, inout vel: vel2, k: Body, level: map) -> bool
MoveY:
	BOX_EDGE BoxBottom, bb_pos, bb_k, my_pos, my_k  ; let was_bottom = box_bottom(pos, k)
	S8 my_wb
	XRARG my_vel                    ; pos.y += vel.y
	XLW_REF 2
	XRARG my_pos
	A4 3
	XADDPX_FX
	CELL_OF_BOX my_c0, BoxLeft, bl_pos, bl_k, my_pos, my_k       ; let c0 = cell_of(box_left(pos, k))
	CELL_OF_BOX my_c1, BoxRight, br_pos, br_k, my_pos, my_k      ; let c1 = cell_of(box_right(pos, k))
	XRARG my_vel                    ; if vel.y > 0
	A4 2
	C8 1, 0
	jp c, .up
	EDGES_AGAIN EdgesY
	BOX_EDGE BoxBottom, bb_pos, bb_k, my_pos, my_k  ;   let edge = box_bottom(pos, k)
	S8 my_edge
	L6 my_edge                      ;   let r = cell_of(edge)
	S8 co_p
	call CellOf
	S8 my_r
	XFWD cs_c, my_r                 ;   let from_above = was_bottom < cell_start(r)
	call CellStart
	ld hl, my_wb
	XLTW_HB
	C12 nc
	S1 my_fa
	XFWDM rb_m, my_level             ;   if row_blocks(level, r, c0, c1, from_above)
	XFWD rb_r, my_r
	XFWD rb_c0, my_c0
	XFWD rb_c1, my_c1
	L2 my_fa
	S1 rb_ledges
	call RowBlocks
	and a
	jp z, .false
	XFWD cs_c, my_r                 ;     pos.y = ceil(pos.y) - (edge - cell_start(r) + 1)
	call CellStart
	XSTT hT0
	L6 my_edge
	XSUBW_T hT0
	XSTT hT0
	ld hl, hT0
	W7 1, 0
	XRARG my_pos
	A4 3
	XCEILPX hT2
	XLDT hT0
	XI16PX hT5
	ld hl, hT2
	W3 sub, sbc, hT5, hT2
	XRARG my_pos
	A4 3
	M1_FROM_TMP hT2
	XRARG my_vel                    ;     vel.y = 0
	A4 2
	ld [hl], 0
	A2
	ld [hl], 0
	EDGES_AGAIN EdgesY
	ld a, 1                         ;     return true
	ret
.up
	XRARG my_vel                    ; else if vel.y < 0
	A4 2
	C8 0, 0
	jp nc, .false
	EDGES_AGAIN EdgesY
	BOX_EDGE BoxTop, bt_pos, bt_k, my_pos, my_k     ;   let edge = box_top(pos, k)
	S8 my_edge
	L6 my_edge                      ;   let r = cell_of(edge)
	S8 co_p
	call CellOf
	S8 my_r
	XFWDM rb_m, my_level             ;   if row_blocks(level, r, c0, c1, false)
	XFWD rb_r, my_r
	XFWD rb_c0, my_c0
	XFWD rb_c1, my_c1
	S6 rb_ledges, 0
	call RowBlocks
	and a
	jp z, .false
	L6 my_r                         ;     pos.y = floor(pos.y) + (cell_start(r + 1) - edge)
	XADDWI 1, 0
	S8 cs_c
	call CellStart
	XSUBW_V my_edge
	XSTT hT0
	XRARG my_pos
	A4 3
	XFLOORPX hT2
	XLDT hT0
	XI16PX hT5
	ld hl, hT2
	W3 add, adc, hT5, hT2
	XRARG my_pos
	A4 3
	M1_FROM_TMP hT2
	XRARG my_vel                    ;     vel.y = 0
	A4 2
	ld [hl], 0
	A2
	ld [hl], 0
	EDGES_AGAIN EdgesY
.false
	xor a                           ; return false
	ret

; proc touch(inout body: State, pos: v2, k: Body, level: map) -> Hit
Touch:
	S6 tc_hit, 0                    ; var hit = Hit()
	S6 tc_hit + 1, 0
	S6 tc_hit + 2, 0
	S6 tc_hit + 3, 0
	S6 tc_hit + 4, 0
	CELL_OF_BOX tc_c0, BoxLeft, bl_pos, bl_k, tc_pos, tc_k       ; let c0 = cell_of(box_left(pos, k))
	CELL_OF_BOX tc_c1, BoxRight, br_pos, br_k, tc_pos, tc_k      ; let c1 = cell_of(box_right(pos, k))
	CELL_OF_BOX tc_r1, BoxBottom, bb_pos, bb_k, tc_pos, tc_k     ; let r1 = cell_of(box_bottom(pos, k))
	CELL_OF_BOX tc_r, BoxTop, bt_pos, bt_k, tc_pos, tc_k         ; var r = cell_of(box_top(pos, k))
.loop
	L6 tc_r1                        ; while r <= r1 max 3
	ld hl, tc_r
	XLTW_BH
	ret c                           ; return hit (tc_hit is the return slot)
	XFWD tr_body, tc_body           ;   touch_row(&body, &hit, level, r, c0, c1)
	XARGC tr_hit, tc_hit
	XFWDM tr_level, tc_level
	XFWD tr_r, tc_r
	XFWD tr_c0, tc_c0
	XFWD tr_c1, tc_c1
	call TouchRow
	XINCV tc_r, 1                   ;   r += 1
	jp .loop                        ;   (T1's jp form)

; proc touch_row(inout body: State, inout hit: Hit, level: map, r: i16, c0: i16, c1: i16)
TouchRow:
	XFWD tr_c, tr_c0                ; var c = c0
.loop
	L6 tr_c1                        ; while c <= c1 max 3
	ld hl, tr_c
	XLTW_BH
	ret c
	PROPS tr_level, tr_c, tr_r     ;   let p = props_at(level, c, r)
	S1 tr_p
	L2 tr_p                         ;   if p.hazard { body.hurt = true }
	and PF_HAZARD
	jr z, .1
	XRARG tr_body
	XS5R SB_HURT, 1
.1
	L2 tr_p                         ;   if p.exit { hit.exit = true }
	and PF_EXIT
	jr z, .2
	XRARG tr_hit
	XS5R 1, 1
.2
	L2 tr_p                         ;   if p.pickup && !hit.picked
	and PF_PICKUP
	jr z, .3
	XRARG tr_hit
	L5 2
	and a
	jr nz, .3
	XRARG tr_hit                    ;     hit.picked = true
	XS5R 2, 1
	L2 tr_c                         ;     hit.pickup = TileCell(x: c as u8, y: r as u8)
	S3 hT0
	L2 tr_r
	S3 hT1
	XRARG tr_hit
	L4 hT0
	S4 3
	L4 hT1
	S4 1
.3
	XINCV tr_c, 1                   ;   c += 1
	jp .loop

; ---- queries -----------------------------------------------------------------
; fn solid_at(m: map, x: px, y: px) -> bool
SolidAt::
	L6 sa_x + 1                     ; cell_of(x as i16)  (W6: the lo, hi bytes)
	S8 co_p
	call CellOf
	S8 sa_cx
	L6 sa_y + 1                     ; cell_of(y as i16)
	S8 co_p
	call CellOf
	S8 sa_cy
	PROPS sa_m, sa_cx, sa_cy       ; return props_at(m, …).solid
	and PF_SOLID
	ret z
	ld a, 1
	ret

; fn col_blocks(m: map, c: i16, r0: i16, r1: i16) -> bool
ColBlocks:
	XFWD cb_r, cb_r0                ; var r = r0
.loop
	L6 cb_r1                        ; while r <= r1 max 3
	ld hl, cb_r
	XLTW_BH
	jr c, .no
	PROPS cb_m, cb_c, cb_r         ;   if props_at(m, c, r).solid { return true }
	and PF_SOLID
	jr z, .next
	ld a, 1
	ret
.next
	XINCV cb_r, 1                   ;   r += 1
	jr .loop
.no
	xor a                           ; return false
	ret

; fn row_blocks(m: map, r: i16, c0: i16, c1: i16, ledges: bool) -> bool
RowBlocks:
	XFWD rb_c, rb_c0                ; var c = c0
.loop
	L6 rb_c1                        ; while c <= c1 max 3
	ld hl, rb_c
	XLTW_BH
	jr c, .no
	PROPS rb_m, rb_c, rb_r         ;   let p = props_at(m, c, r)
	S1 rb_p
	L2 rb_p                         ;   if p.solid || (ledges && p.oneway) { return true }
	and PF_SOLID
	jr nz, .yes
	L2 rb_ledges
	and a
	jr z, .next
	L2 rb_p
	and PF_ONEWAY
	jr nz, .yes
.next
	XINCV rb_c, 1                   ;   c += 1
	jr .loop
.yes
	ld a, 1
	ret
.no
	xor a
	ret

; fn box_left(pos: v2, k: Body) -> i16 { return (pos.x as i16) + k.box_x }
BoxLeft:
	XRARG bl_pos
	XFLOORW
	XSTT hT0
	XRARG bl_k
	L5 BD_BOXX
	XADDW_TA hT0
	ret
; fn box_right(pos, k) -> i16 { return (ceil(pos.x) as i16) + k.box_x + k.box_w - 1 }
BoxRight:
	XRARG br_pos
	XCEILW
	XSTT hT0
	XRARG br_k
	L5 BD_BOXX
	XADDW_TA hT0
	XSTT hT0
	XRARG br_k
	L5 BD_BOXW
	XADDW_TA hT0
	XSTT hT0
	ld hl, hT0
	W7 $FF, $FF
	XLDT hT0
	ret
; fn box_top(pos, k) -> i16 { return (pos.y as i16) + k.box_y }
BoxTop:
	XRARG bt_pos
	A4 3
	XFLOORW
	XSTT hT0
	XRARG bt_k
	L5 BD_BOXY
	XADDW_TA hT0
	ret
; fn box_bottom(pos, k) -> i16 { return (ceil(pos.y) as i16) + k.box_y + k.box_h - 1 }
BoxBottom:
	XRARG bb_pos
	A4 3
	XCEILW
	XSTT hT0
	XRARG bb_k
	L5 BD_BOXY
	XADDW_TA hT0
	XSTT hT0
	XRARG bb_k
	L5 BD_BOXH
	XADDW_TA hT0
	XSTT hT0
	ld hl, hT0
	W7 $FF, $FF
	XLDT hT0
	ret
IF DEF(LEVER_BOX)
; Lever 2: the x edges (box_left, box_right) and the y edges (box_top,
; box_bottom) of pos, computed once per change of that axis into e_*.
EdgesX:
	XRARG ed_pos
	XFLOORW
	XSTT hT0
	XRARG ed_k
	L5 BD_BOXX
	XADDW_TA hT0
	S8 e_l
	XRARG ed_pos
	XCEILW
	XSTT hT0
	XRARG ed_k
	L5 BD_BOXX
	XADDW_TA hT0
	XSTT hT0
	XRARG ed_k
	L5 BD_BOXW
	XADDW_TA hT0
	XSTT hT0
	ld hl, hT0
	W7 $FF, $FF
	XLDT hT0
	S8 e_r
	ret
EdgesY:
	XRARG ed_pos
	A4 3
	XFLOORW
	XSTT hT0
	XRARG ed_k
	L5 BD_BOXY
	XADDW_TA hT0
	S8 e_t
	XRARG ed_pos
	A4 3
	XCEILW
	XSTT hT0
	XRARG ed_k
	L5 BD_BOXY
	XADDW_TA hT0
	XSTT hT0
	XRARG ed_k
	L5 BD_BOXH
	XADDW_TA hT0
	XSTT hT0
	ld hl, hT0
	W7 $FF, $FF
	XLDT hT0
	S8 e_b
	ret
ENDC
; fn cell_of(p: i16) -> i16 { return p >> TILE_SHIFT }
CellOf:
	L6 co_p
	XSRAW3
	ret
; fn cell_start(c: i16) -> i16 { return c << TILE_SHIFT }
CellStart:
	L6 cs_c
	XSLW 3
	ret
