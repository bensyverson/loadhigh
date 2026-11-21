; Sokoban (examples/sokoban/sokoban.ldh) on level 3, with std.grid's bodies (05),
; hand-lowered from project/design/patterns.md (SHA-256 ce0e0b69…) and S7's
; composites. rom/soko, rom/sokot and rom/sokotl include this file with the
; layout flags of grid.inc. Read under G-1's recommendation (`task step`
; awaits `grid.slide`), G-2's `grid.same` for `==` on Cell, and PG-1's
; props_at for `on_target` (`.goal`), as 05 ▸ Sokoban's call sites says.
INCLUDE "rt7.inc"

DEF SC_LEVEL EQU 0
DEF SC_THEEND EQU 1
DEF START_SCENE EQU SC_LEVEL
DEF UNION_BASE EQU $D000
DEF UNION_PAGES EQU 3
DEF K_HERO EQU 1
DEF K_CRATE EQU 2
DEF SFX_PUSH EQU 1
DEF SFX_BUMP EQU 2
DEF F_DOWN EQU 0         ; sprite hero (down, up, side)
DEF F_UP EQU 1
DEF F_SIDE EQU 2

DEF SCN EQU $D000        ; +0 id, +1 moves (u16), +3 history head, +4 count, +5 main (T)
DEF SCN_T EQU 5
DEF HIST EQU $D100       ; history: ring<Move, 64>, 4-byte Moves (from, dir, pushed)
DEF HERO0 EQU $D010      ; 14 base, cell +14, 4 x T at +16..+31, 4 slide frames of 7 at +32
DEF HERO_SIZE EQU 60
DEF CRATE0 EQU $D050     ; 14 base, cell +14: 16
DEF CRATE_SIZE EQU 16
DEF CRATE_N EQU 4
DEF G_CELL EQU 14
DEF MAPSHADOW EQU $D200  ; level 3: 7 x 6 cells

INCLUDE "grid.inc"

SECTION "union", WRAMX[UNION_BASE]
wUnion:: ds UNION_PAGES * 256

SECTION "soko vars", WRAM0
wLevelNo:: db
hs_h: dw                 ; step's first segment (never live across its wait)
hs_d: db
hs_from: dw
hs_pushing: db
hs_moved: db
hs_i: db
sl_next: dw
ds_d: db
fc_h: dw
fc_d: db
ud_m: ds 4
ud_one: dw
so_i: db
ot_c: dw

SECTION "soko flags", ROM0, ALIGN[8]
SokoFlags:               ; tileprops cells { solid: [wall], goal: [target] }
	db PF_SOLID, 0, PF_GOAL
	ds 256 - 3, 0
SECTION "soko cell offsets", ROM0, ALIGN[8]
CellOffTbl:              ; Gridded/Pushable `cell` per kind id (PERKIND)
	db 0, G_CELL, G_CELL
SECTION "soko levels", ROM0, ALIGN[3]
LevelsTbl:               ; let LEVELS: map[3]; only level 3 is built (S7 measures it)
	dw Level3Map, Level3Map, Level3Map

SECTION "soko", ROM0
SceneInitTbl: dw SokoInit, TheEndInit
SceneWalkTbl: dw SokoWalk, TheEndWalk
SceneCollideTbl: dw NoOp, NoOp
SceneDrawTbl: dw SokoDraw, NoOp
NoOp: ret

ProgInit:
	S6 wLevelNo, 2          ; S6's `set level_no = 2`: level 3
	ret

Level3Map:
	db 7, 6, HIGH(SokoFlags)
	dw L3Rows, $9800
L3Rows:
	FOR R, 6
	dw MAPSHADOW + 7 * R
	ENDR
NEWCHARMAP soko
CHARMAP "#", 0
CHARMAP " ", 1
CHARMAP ".", 2
CHARMAP "$", 1
CHARMAP "@", 1
L3Data:
	db "#######"
	db "#.  # #"
	db "#.$   #"
	db "#.## $#"
	db "#  $ @#"
	db "#######"
SETCHARMAP main

; A cell's pixel position: the 7 x 6 level centered below the HUD at (24, 24).
MACRO SOKO_POS ; cx, cy
	db 0, 24 + 16 * (\1), 0, 0, 24 + 16 * (\2), 0
ENDM
HeroImg:
	db K_HERO, 0
	SOKO_POS 5, 4
	db F_DOWN, 0, 0, 1, 0, 0
	db 5, 4                 ; cell
	TR4_RESUME HeroUpE      ; on press up/down/left/right: idle at the edge block
	TR4_RESUME HeroDownE
	TR4_RESUME HeroLeftE
	TR4_RESUME HeroRightE
	ds 28, 0                ; the four call sites' slide frames
MACRO CRATE_IMG ; cx, cy
	db K_CRATE, 0
	SOKO_POS \1, \2
	db 0, 0, 0, 1, 0, 0
	db \1, \2
ENDM
CrateImgs:
	CRATE_IMG 2, 2
	CRATE_IMG 5, 3
	CRATE_IMG 3, 4

Copy:
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	ld a, b
	or c
	jr nz, Copy
	ret

SokoInit:
	ld hl, SCN
	ld [hl], SC_LEVEL
	ld hl, SCN + SCN_T + 2
	ld [hl], HIGH(SokoMain)
	inc l
	ld [hl], LOW(SokoMain)
	ld hl, HeroImg
	ld de, HERO0
	ld bc, HERO_SIZE
	call Copy
	ld hl, CrateImgs
	ld de, CRATE0
	ld bc, 3 * CRATE_SIZE
	call Copy
	ld hl, L3Data
	ld de, MAPSHADOW
	ld bc, 42
	jp Copy

; ---- phase 3 -------------------------------------------------------------------
SokoWalk:
	ld a, [wSuspend]        ; CW_SUSP
	and a
	jp nz, SokoWalkS
	ld de, SCN
	ldh a, [hPressed]       ; on press b { undo() }  (D, the on-press form)
	and J_B
	call nz, Undo
	ldh a, [hPressed]       ; on press select { goto Level }  (D)
	and J_SEL
	call nz, SelGoto
	CW_T SCN_T              ; main
	CW_SLOT HERO0, HeroWalk ; (Crate has no trails: no walk)
	ret
SokoWalkS:
	ld de, SCN
	CW_T SCN_T
	ret
HeroWalk:
	CW_T 16
	CW_T 20
	CW_T 24
	CW_T 28
	ret

SelGoto:
	ld a, SC_LEVEL          ; goto Level  (T15 in a D handler: no record)
	ld [wNextScene], a
	ret

; ---- scene Level's script ----------------------------------------------------
SokoMain:
	call DrawHud            ; draw_hud()
	T8 SCN_T + 2, SokoC1    ; wait until solved()
SokoC1:
	call SokoSolved
	and a
	ret z
	S6 wSuspend, 1          ; suspend others {
	call TextStart          ;   center("CLEAR", 8)
	ld hl, .s
	call TextStr
	ld bc, $9800 + 32 * 8 + 7
	call TextQueue
	T6N SCN_T, SokoW90, 90  ;   wait 90
.s db "CLEAR", 0
SokoW90:
	S6 wSuspend, 0          ; }
	L2 wLevelNo             ; if level_no == 2 { goto TheEnd }
	C1 2
	jr nz, .n
	T15 SC_THEEND, SCN_T + 2
.n
	B5 wLevelNo             ; level_no += 1
	T15 SC_LEVEL, SCN_T + 2 ; goto Level

; proc draw_hud() { text "L{level_no + 1}  MOVES {Level.moves:3}" at (0, 0) on win }
DrawHud:
	call TextStart
	ld hl, .s1
	call TextStr
	L2 wLevelNo
	add 1
	call TextU8
	ld hl, .s2
	call TextStr
	ld a, [SCN + 1]
	ld l, a
	ld a, [SCN + 2]
	ld h, a
	call TextU16W3
	ld bc, $9800
	jp TextQueue
.s1 db "L", 0
.s2 db "  MOVES ", 0

; `{x:3}` of a u16: K9 has only an unpadded u8 piece. A runtime routine S7
; adds; values below 1,000.
TextU16W3:
	push de                 ; DE kept (the owner)
	ld de, wTextBuf + 24
	push de
	ld a, ' '
	ldh [hT6], a            ; the pad, until a digit is written
	ld c, 100
	call .digit
	ld c, 10
	call .digit
	ld a, l
	add '0'
	ld [de], a
	inc de
	xor a
	ld [de], a
	pop hl
	pop de
	jp TextStr
.digit                      ; HL = value, C = 100 or 10 -> one character
	ld b, '0'
.d
	ld a, l
	sub c
	ld l, a
	ld a, h
	sbc 0
	jr c, .done
	ld h, a
	inc b
	jr .d
.done
	ld a, l
	add c
	ld l, a
	ld a, b
	cp '0'
	jr nz, .nz
	ldh a, [hT6]
	ld [de], a
	inc de
	ret
.nz
	ld [de], a
	inc de
	ld a, '0'
	ldh [hT6], a
	ret

; fn level() -> map { return LEVELS[level_no] }  (a ROM array index: no row)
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

; fn solved() -> bool { return all(crates, on_target(it.cell)) }
SokoSolved::
	push de                 ; all(crates, …): a pool walk (no row)
	ld de, CRATE0
	S6 so_i, CRATE_N
.slot
	ld a, [de]
	add a
	jr z, .next
	jr c, .next
	A1 G_CELL               ;   on_target(it.cell)  (Crate: a static kind)
	ld c, [hl]
	A2
	ld b, [hl]
	S8 ot_c
	call OnTarget
	and a
	jr z, .false
.next
	ld a, e
	add CRATE_SIZE
	ld e, a
	jr nc, .nc
	inc d
.nc
	ld hl, so_i
	dec [hl]
	jr nz, .slot
	pop de
	ld a, 1
	ret
.false
	pop de
	xor a
	ret
; fn on_target(c: Cell) -> bool { return props_at(level(), c.x as i16, c.y as i16).goal }
OnTarget:
	L2 ot_c
	XI8T hT0
	L2 ot_c + 1
	XI8T hT2
	call LevelFn
	ld h, b
	ld l, c
	call PropsAt
	and PF_GOAL
	ret z
	ld a, 1
	ret

; ---- actor Hero ------------------------------------------------------------------
; proc face(h: Hero, d: Dir)  (sokoban.ldh's own)
Face:
	L2 fc_d                 ; if d == Dir.up { h.frame = hero.up }
	C1 DIR_UP
	jr nz, .1
	XRARG fc_h
	XS5R 8, F_UP
.1
	L2 fc_d                 ; if d == Dir.down { h.frame = hero.down }
	C1 DIR_DOWN
	jr nz, .2
	XRARG fc_h
	XS5R 8, F_DOWN
.2
	L2 fc_d                 ; if d == Dir.left || d == Dir.right
	C1 DIR_LEFT
	jr z, .s
	L2 fc_d
	C1 DIR_RIGHT
	ret nz
.s
	XRARG fc_h              ;   h.frame = hero.side
	XS5R 8, F_SIDE
	L2 fc_d                 ;   h.flip = d == Dir.left
	C1 DIR_LEFT
	C12 nz
	S3 hT0
	XRARG fc_h
	L4 hT0
	S4 9
	ret

; task step(h: Hero, d: Dir): its first segment, up to `await grid.slide`
; (no wait before it). A = 1 when the slide follows (the call site's part).
HeroStep:
	XFWD fc_h, hs_h         ; face(h, d)
	L2 hs_d
	S1 fc_d
	call Face
	XRARG hs_h              ; let from = h.cell  (Hero: a static kind)
	XLW_REF G_CELL
	S8 hs_from
	push de                 ; let pushing = any(Pushable, grid.same(it.cell, ahead(from, d)))
	ld de, CRATE0
	S6 hs_i, CRATE_N
.slot
	ld a, [de]
	add a
	jr z, .next
	jr c, .next
	XFWD ah_c, hs_from
	L2 hs_d
	S1 ah_d
	call Ahead
	S8 sm_b
	CELL_WALK
	ld c, [hl]
	A2
	ld b, [hl]
	S8 sm_a
	call Same
	and a
	jr nz, .found
.next
	ld a, e
	add CRATE_SIZE
	ld e, a
	jr nc, .nc
	inc d
.nc
	ld hl, hs_i
	dec [hl]
	jr nz, .slot
	pop de
	S6 hs_pushing, 0
	jr .pd
.found
	pop de
	S6 hs_pushing, 1
.pd
	XFWD pu_mover, hs_h     ; let moved = grid.push(h, d, level(), cells)
	L2 hs_d
	S1 pu_dir
	call LevelFn
	S8 pu_level
	XARGC pu_props, SokoFlags
.pc
	call GridPush
.pr
	S1 hs_moved
	L2 hs_moved             ; if !moved { play bump_sfx; return }
	and a
	jr nz, .m
	K11 SFX_BUMP
	xor a
	ret
.m
	L2 hs_pushing           ; if pushing { play push_sfx }
	and a
	jr z, .np
	K11 SFX_PUSH
.np
	call HistPush           ; Level.history.push(Move(from: from, dir: d, pushed: pushing))
	XINCV SCN + 1, 1        ; Level.moves += 1
	call DrawHud            ; draw_hud()
	ld a, 1
	ret

; ring<Move, 64>.push (no row): a full ring drops its oldest (G22 open).
HistPush:
	ld hl, SCN + 4
	ld a, [hl]
	cp 64
	jr nc, .full
	ld b, a
	inc [hl]
	dec l
	ld a, [hl]
	add b
	and 63
	jr .w
.full
	dec l
	ld a, [hl]
	ld b, a
	inc a
	and 63
	ld [hl], a
	ld a, b
.w
	add a
	add a
	ld l, a
	ld h, HIGH(HIST)
	ld a, [hs_from]
	ld [hl+], a
	ld a, [hs_from + 1]
	ld [hl+], a
	ld a, [hs_d]
	ld [hl+], a
	ld a, [hs_pushing]
	ld [hl], a
	ret

; Dir as a unit v2 times an i16 (no row): hT4 = t -> hT0 = vx, hT2 = vy.
DirScale:
	xor a
	ldh [hT0], a
	ldh [hT1], a
	ldh [hT2], a
	ldh [hT3], a
	L2 ds_d
	C1 DIR_UP
	jr nz, .1
	XLDT hT4
	XNEGW
	XSTT hT2
	ret
.1
	L2 ds_d
	C1 DIR_DOWN
	jr nz, .2
	XLDT hT4
	XSTT hT2
	ret
.2
	L2 ds_d
	C1 DIR_LEFT
	jr nz, .3
	XLDT hT4
	XNEGW
	XSTT hT0
	ret
.3
	XLDT hT4
	XSTT hT0
	ret

; One `on press <d> { await step(self, d) }` handler: trail record at t (T),
; its slide frame at f (mover 2, dir, frames, i, done 2). `step` is lowered
; once per call site (T18), so the slide's waits store to this handler's
; record; step's shared first segment is HeroStep.
MACRO STEP_SITE ; edge label, mask, dir, t, f
\1:
	T9EDGE \2               ; the edge block (the idle resume)
	ld h, d                 ; await step(self, d)  (T18: args, then its entry)
	ld l, e
	XSTHL hs_h
	S6 hs_d, \3
	call HeroStep
	and a
	jp z, .end\@
	L6 hs_h                 ; await grid.slide(h, d, 8): args to its frame (in the slot)
	S7 \5
	L2 hs_d
	S2 \5 + 2
	L1 8
	S2 \5 + 3
	L3 \5 + 3               ; if frames == 0 { … }  (never: 8 is constant; not lowered)
	C1 0
	jp z, .end\@
	S5 \5 + 4, 0            ; var i: u8 = 0
	S5 \5 + 5, 0            ; var done: i16 = 0
	S5 \5 + 6, 0
.loop\@
	L3 \5 + 3               ; while i < frames max 1  (C7 via a tmp)
	S3 hT0
	L3 \5 + 4
	ld b, a
	ldh a, [hT0]
	ld c, a
	ld a, b
	cp c
	jp nc, .end\@
	B6 \5 + 4               ;   i += 1
	L3 \5 + 4               ;   let next = slide_px(i, frames)
	S1 sp_i
	L3 \5 + 3
	S1 sp_n
	call SlidePx
	S8 sl_next
	L7 \5 + 5               ;   mover.pos += dir * (next - done)
	XSTT hT4
	L6 sl_next
	XSUBW_T hT4
	XSTT hT4
	L3 \5 + 2
	S1 ds_d
	call DirScale
	L7 \5                   ;     (rarg from a loc: L7, then BC to HL)
	ld h, b
	ld l, c
	A4 2
	XLDT hT0
	XADDPX_W
	L7 \5
	ld h, b
	ld l, c
	A4 5
	XLDT hT2
	XADDPX_W
	L6 sl_next              ;   done = next
	S7 \5 + 5
	T6N \4, .loop\@, 1      ;   wait 1
.end\@
	A1 \4 + 2               ; the handler ends: idle at its edge block (T11, 16)
	ld [hl], HIGH(\1)
	A2
	ld [hl], LOW(\1)
	ret
ENDM
	STEP_SITE HeroUpE, J_UP, DIR_UP, 16, 32
	STEP_SITE HeroDownE, J_DOWN, DIR_DOWN, 20, 39
	STEP_SITE HeroLeftE, J_LEFT, DIR_LEFT, 24, 46
	STEP_SITE HeroRightE, J_RIGHT, DIR_RIGHT, 28, 53

; ---- scene Level: on press b { undo() } (D, DE = the scene record) ------------
; proc undo()
Undo:
	ld hl, SCN + 4          ; let m = Level.history.pop() else { return }  (ring pop: no row)
	ld a, [hl]
	and a
	ret z
	dec a
	ld [hl], a
	ld b, a
	dec l
	ld a, [hl]
	add b
	and 63
	add a
	add a
	ld l, a
	ld h, HIGH(HIST)
	ld a, [hl+]
	ld [ud_m], a
	ld a, [hl+]
	ld [ud_m + 1], a
	ld a, [hl+]
	ld [ud_m + 2], a
	ld a, [hl]
	ld [ud_m + 3], a
	XFWD ah_c, ud_m         ; let one = ahead(m.from, m.dir)
	L2 ud_m + 2
	S1 ah_d
	call Ahead
	S8 ud_one
	L2 ud_m + 3             ; if m.pushed
	and a
	jr z, .np
	XFWD ah_c, ud_one       ;   if let c = grid.at(ahead(one, m.dir))
	L2 ud_m + 2
	S1 ah_d
	call Ahead
	S8 at_c
	call At
	ld a, b
	or c
	jr z, .np
	S8 pl_mover             ;     grid.place(c, one)
	XFWD pl_to, ud_one
	call Place
.np
	K6 HERO0, .na           ; if Hero.alive
	XARGC pl_mover, HERO0   ;   grid.place(Hero, m.from)
	XFWD pl_to, ud_m
	call Place
	XARGC fc_h, HERO0       ;   face(Hero, m.dir)
	L2 ud_m + 2
	S1 fc_d
	call Face
.na
	A3 SCN + 1              ; Level.moves -= 1
	W7 $FF, $FF
	call DrawHud            ; draw_hud()
	ret

; ---- phase 5, 6 ----------------------------------------------------------------
ProgLifecycle:
	ld a, [wScene]
	and a
	ret nz
	ld hl, HERO0
	ld b, 1
	ld c, HERO_SIZE
	call PoolLife
	ld hl, CRATE0
	ld b, CRATE_N
	ld c, CRATE_SIZE
	jp PoolLife

SokoDraw:
	ld de, HERO0
	ld a, [de]
	and a
	jr z, .c
	ld a, 8
	call DrawActor16
.c
	FOR I, CRATE_N
	ld de, CRATE0 + I * CRATE_SIZE
	ld a, [de]
	and a
	jr z, .n\@
	ld a, 40
	call DrawActor16
.n\@
	ENDR
	ret

; ---- scene TheEnd ------------------------------------------------------------------
TheEndInit:
	ld hl, SCN
	ld [hl], SC_THEEND
	ld hl, SCN + SCN_T + 2
	ld [hl], HIGH(TheEndMain)
	inc l
	ld [hl], LOW(TheEndMain)
	ret
TheEndWalk:
	ld de, SCN
	CW_T SCN_T
	ret
TheEndMain:
	call TextStart          ; center("THE END", 8)
	ld hl, .s
	call TextStr
	ld bc, $9800 + 32 * 8 + 6
	call TextQueue
	T9 SCN_T + 2, TheEndE   ; wait press start
.s db "THE END", 0
TheEndE:
	T9EDGE J_START
	S6 wLevelNo, 0          ; level_no = 0
	T15 SC_LEVEL, SCN_T + 2 ; goto Level
