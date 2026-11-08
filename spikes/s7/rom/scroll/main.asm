; The paper scroller's scene (spikes/s4/scroller.ldh, level 1): hero, 6
; walkers, a lift, a checkpoint, the camera and the per-tick HUD, on the same
; kernels (platformer.inc). A design input, not a gate (part 10 ▸ S7). NOT
; built, and reported as such: `platformer.ride` (no body in 05), streaming
; (column writes, the `edits` log, despawn by distance), the death sequence's
; `race` and `cut` (lowered here as a plain T wait), lifts beyond one.
; The map is a RAM shadow of level 1 (2,176 bytes); the real map is ROM in
; bank 2 with an `edits 64` log, which props_at would also have to consult.
INCLUDE "rt7.inc"
DEF KMAP_W EQU 128
DEF KMAP_H EQU 17
DEF KMAP_ROWS EQUS "MapRows"
DEF KMAP_FLAGS EQUS "FlagTbl"
INCLUDE "platformer.inc"

DEF SC_PLAY EQU 0
DEF START_SCENE EQU SC_PLAY
DEF UNION_BASE EQU $D000
DEF UNION_PAGES EQU 12
DEF K_HERO EQU 1
DEF K_WALKER EQU 2
DEF K_LIFT EQU 3
DEF K_CHECK EQU 4
DEF SFX_STOMP EQU 2
DEF SFX_COIN EQU 3
DEF T_EMPTY EQU 0

DEF SCN EQU $D000        ; +0 id, +1 next, +2 main (R)
DEF SCN_T EQU 2
DEF HERO0 EQU $D010      ; 14, vel +14, body +18, respawn +23 (6), dead +29, killed +30, main T +31: 35
DEF H_VEL EQU 14
DEF H_BODY EQU 18
DEF H_RESPAWN EQU 23
DEF H_DEAD EQU 29
DEF H_KILLED EQU 30
DEF H_T EQU 31
DEF HERO_SIZE EQU 35
DEF WALK0 EQU $D040      ; walkers: Walker[6], 20 each
DEF WALK_SIZE EQU 20
DEF W_DIR EQU 14
DEF W_SQ EQU 15
DEF W_T EQU 16
DEF LIFT0 EQU $D100      ; lifts: Lift[4], 33 bytes, stride 64 (§9's page rule)
DEF LIFT_STRIDE EQU 64
DEF L_DX EQU 14
DEF L_DY EQU 16
DEF L_HOME EQU 18
DEF L_VEL EQU 24
DEF L_T EQU 28
DEF L_R2 EQU 30
DEF L_STEPS EQU 31
DEF CHECK0 EQU $D200     ; checkpoints: Checkpoint[2], 14 each
DEF CHECK_SIZE EQU 14
DEF MAPSHADOW EQU $D300  ; 128 x 17

SECTION "union", WRAMX[UNION_BASE]
wUnion:: ds UNION_PAGES * 256

SECTION "vars", WRAM0
wLives:: db
wCoins:: dw
wLevelNo:: db
sc_cx: ds 3
sc_t: dw
hf_hit: ds 5
wf_ax: ds 3
wf_wall: db
wf_ground: db
sct_h: dw                ; control(h)
lu_h: dw                 ; lift_under(h)
lu_i: db
wPH: ds 4
wPIdx: db

SECTION "scroll tables", ROM0, ALIGN[8]
FlagTbl:                 ; tileprops level_tiles
	db 0, PF_SOLID, PF_ONEWAY, PF_HAZARD, PF_PICKUP, PF_EXIT, PF_HAZARD
	ds 256 - 7, 0
SECTION "scroll rows", ROM0, ALIGN[8]
MapRows:
	FOR R, 17
	dw MAPSHADOW + 128 * R
	ENDR
SECTION "scroll addr", ROM0, ALIGN[8]
WalkAddrTbl:
	FOR I, 6
	dw WALK0 + I * WALK_SIZE
	ENDR
SECTION "hero body", ROM0, ALIGN[5]
HeroBody:
	dw $0020, $0040, $0180, $0040, $0400, $FC00, $FF00
	db 6, 4, 2, 1, 12, 15
SECTION "levels", ROM0, ALIGN[2]
LevelsTbl: dw LevelMap, LevelMap

SECTION "scroll", ROM0
SceneInitTbl: dw PlayInit
SceneWalkTbl: dw PlayWalk
SceneCollideTbl: dw PlayCollide
SceneDrawTbl: dw PlayDraw

ProgInit:
	S6 wLives, 3
	ret
LevelMap:
	db 128, 17, HIGH(FlagTbl)
	dw MapRows, $9800
MapData:
	INCLUDE "rom/scroll/level1.inc"

; fn level() -> map { return LEVELS[level_no] }
LevelFn:
	L2 wLevelNo
	add a
	ld hl, LevelsTbl
	add l
	ld l, a
	ld a, [hl+]
	ld b, [hl]
	ld c, a
	ret

MACRO ACTOR_AT ; kind, x, y (pixels)
	db \1, 0, 0, LOW(\2), HIGH(\2), 0, LOW(\3), HIGH(\3), 0, 0, 0, 1, 0, 0
ENDM
HeroImg:
	ACTOR_AT K_HERO, 16, 72
	ds 9, 0                 ; vel, body
	db 0, 16, 0, 0, 72, 0   ; respawn = START
	db 0, 0
	TR4_RESUME HeroMain
MACRO WALK_IMG ; x
	ACTOR_AT K_WALKER, \1, 88
	db 1, 0
	TR4_RESUME WalkMain
ENDM
WalkImgs:                ; the legend's three (cols 12, 84, 115), and three more near START
	WALK_IMG 96
	WALK_IMG 160
	WALK_IMG 224
	WALK_IMG 288
	WALK_IMG 672
	WALK_IMG 920
LiftImg:                 ; 'H' at col 55, row 6: Lift(dx: 48, dy: 0)
	ACTOR_AT K_LIFT, 440, 48
	dw 48, 0
	ds 6, 0
	ds 4, 0
	TR2_RESUME LiftMain
	db 0, 0, 0
CheckImg:                ; 'C' at col 43, row 11
	ACTOR_AT K_CHECK, 344, 88

Copy:
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	ld a, b
	or c
	jr nz, Copy
	ret

PlayInit:
	ld hl, SCN
	ld [hl], SC_PLAY
	ld hl, SCN + SCN_T
	ld [hl], HIGH(PlayMain)
	inc l
	ld [hl], LOW(PlayMain)
	ld hl, HeroImg
	ld de, HERO0
	ld bc, HERO_SIZE
	call Copy
	ld hl, WalkImgs
	ld de, WALK0
	ld bc, 6 * WALK_SIZE
	call Copy
	ld hl, LiftImg
	ld de, LIFT0
	ld bc, 33
	call Copy
	ld hl, CheckImg
	ld de, CHECK0
	ld bc, CHECK_SIZE
	call Copy
	ld hl, MapData
	ld de, MAPSHADOW
	ld bc, 128 * 17
	jp Copy

; ---- phase 3 -----------------------------------------------------------------
PlayWalk:
	ld de, SCN
	CW_D PlayEF             ; every frame when Hero.alive (D)
	CW_R SCN_T              ; main
	CW_SLOT HERO0, HeroWalk
	FOR I, 6
	CW_SLOT WALK0 + I * WALK_SIZE, WalkWalk
	ENDR
	FOR I, 4
	CW_SLOT LIFT0 + I * LIFT_STRIDE, LiftWalk
	ENDR
	ret
HeroWalk:
	CW_D HeroEF
	CW_T H_T
	ret
WalkWalk:
	CW_D WalkEF
	CW_T W_T
	ret
LiftWalk:
	CW_R L_T
	ret

PlayMain:                   ; spawn Hero (at init); wait until next; …
	T8 SCN_T, PlayC1
PlayC1:
	L3 1
	and a
	ret z
	ret                     ; (exit: not reached in 600 ticks; cut not built)

; scene Play: every frame when Hero.alive { camera; text }
PlayEF:
ScrollEF::
	K6J HERO0, .end
	ld hl, HERO0 + 2        ; let cx = Hero.pos.x + 8  (K7, then W1 on the local)
	XPX_TO_V sc_cx
	A3 sc_cx
	W1 0, 8, 0
	L6 wCamX                ; if cx > camera.x + 96 { camera.x = cx - 96 }
	XADDWI 96, 0
	XI16PX hT3
	ld a, [sc_cx]
	ldh [hT0], a
	ld a, [sc_cx + 1]
	ldh [hT1], a
	ld a, [sc_cx + 2]
	ldh [hT2], a
	XLTPX_TT hT3, hT0
	jr nc, .1
	L6 sc_cx + 1            ;   (px - i16 to an i16 camera: W6 floor)
	XADDWI LOW(-96), HIGH(-96)
	S8 wCamX
.1
	L6 wCamX                ; if cx < camera.x + 64 { camera.x = cx - 64 }
	XADDWI 64, 0
	XI16PX hT3
	ld a, [sc_cx]
	ldh [hT0], a
	ld a, [sc_cx + 1]
	ldh [hT1], a
	ld a, [sc_cx + 2]
	ldh [hT2], a
	XLTPX_TT hT0, hT3
	jr nc, .2
	L6 sc_cx + 1
	XADDWI LOW(-64), HIGH(-64)
	S8 wCamX
.2
	ld hl, wCamX            ; camera.x = clamp(camera.x, 0, 128 * 8 - 160)  (std fn inlined, D2)
	C8 0, 0
	jr nc, .3
	ld bc, 0
	S8 wCamX
.3
	ld hl, wCamX
	C8 LOW(864 + 1), HIGH(864 + 1)
	jr c, .4
	ld bc, 864
	S8 wCamX
.4
	call TextStart          ; text "♥{lives}  ●{coins}" at (0, 0) on win  (every tick)
	ld hl, .s1
	call TextStr
	L2 wLives
	call TextU8
	ld hl, .s2
	call TextStr
	L2 wCoins               ; (u16 coins: its low byte, K9's u8 piece)
	call TextU8
	ld bc, $9800
	call TextQueue
.end
	ret
.s1 db "H", 0
.s2 db "  C", 0

; ---- actor Hero -------------------------------------------------------------------
HeroEF:
	L3 H_DEAD               ; every frame when !dead { control(self) }
	and a
	ret nz
	ld h, d
	ld l, e
	XSTHL sct_h
	call ScrollCtl
	ret

; proc control(h: Hero)  (scroller.ldh's)
ScrollCtl:
	XFWD lu_h, sct_h        ; let l = lift_under(h)
	call LiftUnder          ; if let l2 = l { platformer.ride(&h.pos, l2) }: NO BODY (05)
KernelBegin::
	XRARG sct_h             ; platformer.control(&h.vel, &h.body, HERO_BODY)
	A4 H_VEL
	XSTHL ctl_vel
	XRARG sct_h
	A4 H_BODY
	XSTHL ctl_body
	XARGC ctl_k, HeroBody
	call Control
ControlEnd::
	XRARG sct_h             ; let hit = platformer.step(&h.pos, &h.vel, &h.body, HERO_BODY, level())
	A4 2
	XSTHL st_pos
	XRARG sct_h
	A4 H_VEL
	XSTHL st_vel
	XRARG sct_h
	A4 H_BODY
	XSTHL st_body
	XARGC st_k, HeroBody
IF !DEF(LEVER_PROPS)
	call LevelFn
	S8 st_level
ENDC
	call Step
KernelEnd::
	L2 st_hit
	S1 hf_hit
	L2 st_hit + 1
	S1 hf_hit + 1
	L2 st_hit + 2
	S1 hf_hit + 2
	L2 st_hit + 3
	S1 hf_hit + 3
	L2 st_hit + 4
	S1 hf_hit + 4
	L2 hf_hit + 2           ; if hit.picked
	and a
	jr z, .1
	L2 hf_hit + 3           ;   settile(level(), hit.pickup.x, hit.pickup.y, level_tiles.empty)
	S3 hT0
	L2 hf_hit + 4
	S3 hT2
	L1 T_EMPTY
	S3 hT4
	call LevelFn
	ld h, b
	ld l, c
	call SetTile            ;   (the `edits` log write: not built)
	XINCV wCoins, 1         ;   coins += 1
	K11 SFX_COIN            ;   play coin_sfx
.1
	ret                     ; if hit.exit { exit_level() }: not reached

; fn lift_under(h: Hero) -> Lift?
LiftUnder:
	push de                 ; for l in lifts
	ld de, LIFT0
	S6 lu_i, 4
.slot
	ld a, [de]
	add a
	jp z, .next
	jp c, .next
	XRARG lu_h              ;   h.pos.y + 16 == l.pos.y  (px ==: no row; three byte compares)
	A4 5
	M1_TO_TMP hT0
	A3 hT0
	W1 0, 16, 0
	A1 5
	ldh a, [hT0]
	cp [hl]
	jp nz, .next
	A2
	ldh a, [hT1]
	cp [hl]
	jp nz, .next
	A2
	ldh a, [hT2]
	cp [hl]
	jp nz, .next
	XRARG lu_h              ;   && h.pos.x + 12 > l.pos.x
	A4 2
	M1_TO_TMP hT0
	A3 hT0
	W1 0, 12, 0
	A1 2
	M1_TO_TMP hT3
	XLTPX_TT hT3, hT0
	jp nc, .next
	A1 2                    ;   && h.pos.x < l.pos.x + 24
	M1_TO_TMP hT3
	A3 hT3
	W1 0, 24, 0
	XRARG lu_h
	A4 2
	M1_TO_TMP hT0
	XLTPX_TT hT0, hT3
	jp nc, .next
	ld b, d                 ;   { return l }
	ld c, e
	pop de
	ret
.next
	ld a, e
	add LIFT_STRIDE
	ld e, a
	jr nc, .nc
	inc d
.nc
	ld hl, lu_i
	dec [hl]
	jp nz, .slot
	pop de
	ld bc, 0                ; return none
	ret

; main, simplified: wait until body.hurt || killed; dead; wait 90; respawn.
HeroMain:
	T8 H_T + 2, HeroC1
HeroC1:
	L3 H_BODY + SB_HURT
	and a
	jr nz, .die
	L3 H_KILLED
	and a
	ret z
.die
	S5 H_DEAD, 1
	ld hl, wLives
	dec [hl]
	T6N H_T, HeroW90, 90
HeroW90:
	A1 H_RESPAWN            ; pos = respawn
	ld a, [hl+]
	ldh [hT0], a
	ld a, [hl+]
	ldh [hT1], a
	ld a, [hl+]
	ldh [hT2], a
	ld a, [hl+]
	ldh [hT3], a
	ld a, [hl+]
	ldh [hT4], a
	ld a, [hl]
	ldh [hT5], a
	A1 2
	M1_FROM_TMP hT0
	A1 5
	M1_FROM_TMP hT3
	A1 H_VEL
	ld [hl], 0
	A2
	ld [hl], 0
	A2
	ld [hl], 0
	A2
	ld [hl], 0
	S5 H_BODY + SB_HURT, 0
	S5 H_KILLED, 0
	S5 H_DEAD, 0
	jp HeroMain

; on hit Walker as w when !dead && !w.squashed (as the platformer's)
MACRO RESOLVE_W
	ldh a, [hT6]
	add a
	ld hl, WalkAddrTbl
	add l
	ld l, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
ENDM
HeroHitWalker:
	L3 H_DEAD
	and a
	ret nz
	RESOLVE_W
	L5 W_SQ
	and a
	ret nz
	A1 H_VEL + 2
	C8 1, 0
	jp c, .kill
	A1 5
	M1_TO_TMP hT0
	A3 hT0
	W1 0, 16, 0
	RESOLVE_W
	A4 5
	M1_TO_TMP hT3
	A3 hT3
	W1 0, 4, 0
	XLTPX_TT hT3, hT0
	jr c, .kill
	RESOLVE_W
	XS5R W_SQ, 1
	A1 H_VEL + 2
	ld [hl], 0
	A2
	ld [hl], $FD
	K11 SFX_STOMP
	ret
.kill
	S5 H_KILLED, 1
	ret
; on hit Checkpoint as c { respawn = c.pos }  (hT6 = c's slot index)
HeroHitCheck:
	ldh a, [hT6]            ; c's base: one slot table entry per index (stride 14)
	ld b, a
	add a
	add a
	add a
	sub b
	add a
	add LOW(CHECK0 + 2)
	ld l, a
	ld h, HIGH(CHECK0)
	M1_TO_TMP hT0           ; respawn = c.pos (6 bytes, M1)
	A2
	M1_TO_TMP hT3
	A1 H_RESPAWN
	M1_FROM_TMP hT0
	A2
	M1_FROM_TMP hT3
	ret

; ---- actor Walker (as the platformer's, with level() a run-time handle) --------------
WalkEF:
	L3 W_SQ
	and a
	ret nz
	L3 W_DIR
	C6 0
	jr c, .neg
	A1 2
	XPX_TO_V wf_ax
	A3 wf_ax
	W1 0, 16, 0
	jr .ax
.neg
	A1 2
	XPX_TO_V wf_ax
	A3 wf_ax
	W2 0, 1, 0
.ax
IF !DEF(LEVER_PROPS)
	call LevelFn            ; let wall = platformer.solid_at(level(), ax, pos.y + 8)
	S8 sa_m
ENDC
	XPX_VV sa_x, wf_ax
	A1 5
	XPX_TO_V sa_y
	A3 sa_y
	W1 0, 8, 0
	call SolidAt
	S1 wf_wall
IF !DEF(LEVER_PROPS)
	call LevelFn            ; let ground = platformer.solid_at(level(), ax, pos.y + 16)
	S8 sa_m
ENDC
	XPX_VV sa_x, wf_ax
	A1 5
	XPX_TO_V sa_y
	A3 sa_y
	W1 0, 16, 0
	call SolidAt
	S1 wf_ground
	L2 wf_wall
	and a
	jr nz, .turn
	L2 wf_ground
	and a
	jr nz, .go
.turn
	L3 W_DIR
	U1
	S2 W_DIR
	L3 W_DIR
	C5 0
	C12 nc
	S2 9
.go
	L3 W_DIR
	C6 0
	jr c, .l
	A1 2
	W1 $80, 0, 0
	ret
.l
	A1 2
	W2 $80, 0, 0
	ret
WalkMain:
	S5 12, 1
	T8 W_T + 2, WalkC1
WalkC1:
	L3 W_SQ
	and a
	ret z
	S5 12, 0
	S5 8, 2
	T6N W_T, WalkW30, 30
WalkW30:
	ld a, [de]
	or $40
	ld [de], a
	T10 W_T + 2

; ---- actor Lift: home = pos; loop { repeat 2 { … repeat steps { pos += vel; yield } … } }
LiftMain::
	A1 2                    ; home = pos  (M1, 6 bytes)
	M1_TO_TMP hT0
	A2
	M1_TO_TMP hT3
	A1 L_HOME
	M1_FROM_TMP hT0
	A2
	M1_FROM_TMP hT3
LiftLoop:
	S5 L_R2, 2              ; repeat 2
LiftR2:
	L7 L_DX                 ;   let steps = max(abs(dx), abs(dy)) * 2  (G-8: no rows; If forms)
	bit 7, b
	jr z, .ax
	XNEGW
.ax
	XSTT hT0
	L7 L_DY
	bit 7, b
	jr z, .ay
	XNEGW
.ay
	ld hl, hT0
	XLTW_BH                 ;   (|dy| < |dx|: keep |dx|)
	jr c, .mx
	L7 L_DY
	bit 7, b
	jr z, .s
	XNEGW
	jr .s
.mx
	XLDT hT0
.s
	XSLW 1
	S7 L_STEPS
	L7 L_DX                 ;   vel = (sign(dx) * 0.5, sign(dy) * 0.5)
	call SignHalf
	S7 L_VEL
	L7 L_DY
	call SignHalf
	S7 L_VEL + 2
LiftStep:                   ;   repeat steps { pos += vel; yield }
	L7 L_STEPS
	ld a, b
	or c
	jr z, .done
	dec bc
	S7 L_STEPS
	L7 L_VEL
	A1 2
	XADDPX_FX
	L7 L_VEL + 2
	A1 5
	XADDPX_FX
	T7 L_T, LiftStep
.done
	L7 L_DX                 ;   dx = -dx; dy = -dy
	XNEGW
	S7 L_DX
	L7 L_DY
	XNEGW
	S7 L_DY
	A1 L_R2
	dec [hl]
	jp nz, LiftR2
	jp LiftLoop
SignHalf:                   ; BC = sign(BC) * 0.5 as fx
	ld a, b
	or c
	ret z
	bit 7, b
	ld bc, $0080
	ret z
	ld bc, $FF80
	ret

; ---- phase 4: Hero x Walker (6), Hero x Checkpoint (2), 24-bit px ----------------
MACRO PAIR_AXIS ; other's int offset, older's int var, bias, span, miss label
	ld h, d
	ld a, e
	add \1
	ld l, a
	ld a, [\2]
	ld c, a
	ld a, [hl+]
	sub c
	ld c, a
	ld a, [\2 + 1]
	ld b, a
	ld a, [hl]
	sbc b
	ld b, a
	ld a, c
	add \3
	ld c, a
	ld a, b
	adc 0
	jr nz, \5
	ld a, c
	cp \4
	jr nc, \5
ENDM
PlayCollide::
	ld a, [HERO0]
	add a
	ret z
	ret c
	ld a, [HERO0 + 3]
	ld [wPH], a
	ld a, [HERO0 + 4]
	ld [wPH + 1], a
	ld a, [HERO0 + 6]
	ld [wPH + 2], a
	ld a, [HERO0 + 7]
	ld [wPH + 3], a
	ld de, WALK0
	xor a
	ld [wPIdx], a
.pair
	ld a, [de]
	add a
	jr z, .next
	jr c, .next
	PAIR_AXIS 3, wPH, 13, 27, .next
	PAIR_AXIS 6, wPH + 2, 14, 30, .next
	push de
	ld a, [wPIdx]
	ldh [hT6], a
	ld de, HERO0
	call HeroHitWalker
	pop de
.next
	ld a, e
	add WALK_SIZE
	ld e, a
	ld a, [wPIdx]
	inc a
	ld [wPIdx], a
	cp 6
	jr nz, .pair
	ld de, CHECK0           ; Checkpoint 8 x 16: dx in -5..13
	xor a
	ld [wPIdx], a
.cpair
	ld a, [de]
	add a
	jr z, .cnext
	jr c, .cnext
	PAIR_AXIS 3, wPH, 5, 19, .cnext
	PAIR_AXIS 6, wPH + 2, 14, 30, .cnext
	push de
	ld a, [wPIdx]
	ldh [hT6], a
	ld de, HERO0
	call HeroHitCheck
	pop de
.cnext
	ld a, e
	add CHECK_SIZE
	ld e, a
	ld a, [wPIdx]
	inc a
	ld [wPIdx], a
	cp 2
	jr nz, .cpair
	ret

; ---- phase 5, 6 -----------------------------------------------------------------------
ProgLifecycle:
	ld hl, HERO0
	ld b, 1
	ld c, HERO_SIZE
	call PoolLife
	ld hl, WALK0
	ld b, 6
	ld c, WALK_SIZE
	call PoolLife
	ld hl, LIFT0
	ld b, 4
	ld c, LIFT_STRIDE
	call PoolLife
	ld hl, CHECK0
	ld b, 2
	ld c, CHECK_SIZE
	jp PoolLife

MACRO DRAW_SLOT ; slot, tile
	ld de, \1
	ld a, [de]
	and a
	jr z, .n\@
	ld a, \2
	call DrawActor16
.n\@
ENDM
PlayDraw:
	DRAW_SLOT HERO0, 8
	FOR I, 6
	DRAW_SLOT WALK0 + I * WALK_SIZE, 32
	ENDR
	FOR I, 4
	DRAW_SLOT LIFT0 + I * LIFT_STRIDE, 48
	ENDR
	FOR I, 2
	DRAW_SLOT CHECK0 + I * CHECK_SIZE, 56
	ENDR
	ret
