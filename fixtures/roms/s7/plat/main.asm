; The platformer's level scene (examples/platformer/platformer.ldh), hand-lowered from
; project/design/patterns.md (SHA-256 ce0e0b69…) and S7's composites, on S1's
; compiled walk (cw.inc) and S3's hardware layer. Kernels: platformer.inc.
; The suspension (LevelWalk, LevelWalkS) and phase 4 (LevelCollide) were
; re-lowered on 2026-11-09 from the table as amended by Errata 6 (leaf HwXQiq);
; Errata 7 dropped phase 4's dead freeze test (leaf mk5GSM).
; The animation counter (PlatDraw16, and the restarts at the `anim` stores)
; is 04 §7 ▸ Animation's as ruled (rulings ▸ Eighty-second round 7, question
; 436), since 2026-11-14 (leaf Hn3eEA); it was rt7.inc's DrawActor16 counter.
INCLUDE "rt7.inc"
DEF KMAP_W EQU 20       ; Lever 1: the constant map's facts
DEF KMAP_H EQU 18
DEF KMAP_ROWS EQUS "LevelRows"
DEF KMAP_FLAGS EQUS "FlagTbl"
INCLUDE "platformer.inc"

DEF SC_LEVEL EQU 0
DEF SC_GAMEOVER EQU 1
DEF START_SCENE EQU SC_LEVEL
DEF UNION_BASE EQU $D000
DEF UNION_PAGES EQU 3
DEF K_HERO EQU 1
DEF K_WALKER EQU 2
DEF SFX_JUMP EQU 1
DEF SFX_LAND EQU 2
DEF SFX_STOMP EQU 3
DEF SFX_COIN EQU 4
DEF SFX_OPEN EQU 5
DEF SFX_DIE EQU 6
DEF COINS EQU 8
; tile kinds (tiles level_tiles, in order)
DEF T_EMPTY EQU 0
DEF T_DOOROPEN EQU 6
; sprite frames: hero (idle, run1, run2, jump, fall, dead); walker (walk1, walk2, squashed)
DEF F_IDLE EQU 0
DEF F_JUMP EQU 3
DEF F_FALL EQU 4
DEF F_DEAD EQU 5
DEF A_RUN EQU 2          ; anim id k cycles frames k - 1, k (0 is none): run1, run2
DEF F_SQUASHED EQU 2
DEF A_WALK EQU 1         ; walk1, walk2

; Scene union. Records per patterns.md §8 (Errata 2).
DEF SCN EQU $D000        ; +0 id, +1 won, +2 main (R)
DEF SCN_T EQU 2
DEF HERO0 EQU $D010      ; 14 base, vel +14, body +18, dead +23, killed +24,
DEF H_VEL EQU 14         ; main R +25, race branch T +27, race state +31: 32
DEF H_BODY EQU 18
DEF H_DEAD EQU 23
DEF H_KILLED EQU 24
DEF H_T0 EQU 25
DEF H_T1 EQU 27
DEF H_RACE EQU 31
DEF HERO_SIZE EQU 32
DEF WALK0 EQU $D030      ; 14 base, dir +14, squashed +15, main T +16: 20
DEF WALK1 EQU $D044
DEF W_DIR EQU 14
DEF W_SQ EQU 15
DEF W_T EQU 16
DEF WALK_SIZE EQU 20
DEF MAPSHADOW EQU $D100  ; `map level … ram`: 20 x 18
EXPORT SCN, HERO0, WALK0, WALK1, MAPSHADOW

SECTION "union", WRAMX[UNION_BASE]
wUnion:: ds UNION_PAGES * 256

SECTION "vars", WRAM0
wLives:: db
wCoins:: db
hf_hit: ds 5             ; Hero every frame's `let hit` (static: never live across a wait)
wf_ax: ds 3              ; Walker every frame's locals
wf_wall: db
wf_ground: db
tk_c: dw                 ; take_coin(c)
an_h: dw                 ; animate(h)
wPH: ds 4                ; phase 4: the older owner's pixel x, y
wPIdx: db

SECTION "plat tables", ROM0, ALIGN[8]
FlagTbl:                 ; tileprops level_tiles, one flag byte per tile kind
	db 0, PF_SOLID, PF_ONEWAY, PF_HAZARD, PF_PICKUP, 0, PF_EXIT
	ds 256 - 7, 0
SECTION "plat rows", ROM0, ALIGN[8]
LevelRows:               ; the map's row table (page-aligned for Lever 1)
	FOR R, 18
	dw MAPSHADOW + 20 * R
	ENDR
SECTION "plat addr tables", ROM0, ALIGN[8]
WalkAddrTbl: dw WALK0, WALK1
SECTION "hero body", ROM0, ALIGN[5]
HeroBody:                ; let HERO_BODY = platformer.Body(…)
	dw $0020, $0040, $0180, $0040, $0400, $FC00, $FF00
	db 6, 4, 2, 1, 12, 15

SECTION "plat", ROM0
SceneInitTbl: dw LevelInit, GameOverInit
SceneWalkTbl: dw LevelWalk, GameOverWalk
SceneCollideTbl: dw LevelCollide, NoOp
SceneDrawTbl: dw LevelDraw, NoOp
NoOp: ret

ProgInit:
	S6 wLives, 3
	S6 wCoins, 0
	ret

LevelMap:                ; the map handle: width, height, flag page, rows, VRAM
	db 20, 18, HIGH(FlagTbl)
	dw LevelRows, $9800

NEWCHARMAP lvl
CHARMAP ".", 0
CHARMAP "#", 1
CHARMAP "=", 2
CHARMAP "^", 3
CHARMAP "o", 4
CHARMAP "D", 5
CHARMAP "@", 0
CHARMAP "w", 0
LevelData:
	db "...................."
	db "####################"
	db "#..................#"
	db "#.o..............o.#"
	db "#...====.....====..#"
	db "#..................#"
	db "#.......o..o.......#"
	db "#......######......#"
	db "#..................#"
	db "#.o..............o.#"
	db "#####..........#####"
	db "#..................D"
	db "#..o...........w...D"
	db "#######......#######"
	db "#..................#"
	db "#@......o....w.....#"
	db "#.....^^...........#"
	db "####################"
SETCHARMAP main

HeroImg:                 ; Hero at START (8, 120)
	db K_HERO, 0, 0, 8, 0, 0, 120, 0, F_IDLE, 0, 0, 1, 0, 0
	ds 4, 0              ; vel
	ds 5, 0              ; body
	db 0, 0              ; dead, killed
	TR2_RESUME HeroMain  ; main (R): idle at its entry
	TR4_NULL             ; the race's second branch (T)
	db 0                 ; race state
WalkImg0:                ; legend 'w' at row 12, col 15: see the finding (corpus defect)
	db K_WALKER, 0, 0, 120, 0, 0, 88, 0, 0, 0, 0, 1, 0, 0
	db 1, 0
	TR4_RESUME WalkMain
WalkImg1:                ; row 15, col 13
	db K_WALKER, 0, 0, 104, 0, 0, 120, 0, 0, 0, 0, 1, 0, 0
	db 1, 0
	TR4_RESUME WalkMain

MACRO COPY_TO ; src, dest, len
	ld hl, \1
	ld de, \2
	ld bc, \3
	call Copy
ENDM
Copy:
	ld a, [hl+]
	ld [de], a
	inc de
	dec bc
	ld a, b
	or c
	jr nz, Copy
	ret

; ---- scene Level: phase 5 init (the union is already zero) -----------------
LevelInit:
	ld hl, SCN
	ld [hl], SC_LEVEL
	ld hl, SCN + SCN_T
	ld [hl], HIGH(LevelMain)
	inc l
	ld [hl], LOW(LevelMain)
	COPY_TO HeroImg, HERO0, HERO_SIZE
	COPY_TO WalkImg0, WALK0, WALK_SIZE
	COPY_TO WalkImg1, WALK1, WALK_SIZE
	COPY_TO LevelData, MAPSHADOW, 360
	ldh a, [rLCDC]
	bit 7, a
	ret nz
	ld hl, LevelData        ; boot: the LCD is off, so the map goes straight in
	ld de, $9800
	ld b, 20
	ld c, 18
	jp MapToVram

; ---- phase 3: the compiled walk (patterns.md §9) ---------------------------
; (Re-lowered 2026-11-09 from Errata 6, which keeps Errata 4's and 5's
; suspension rows here: was Errata 3's, a second walk with the scene's trail
; alone and no test at the statement. The scene holds no emit, so Errata 6's
; raise list does not apply.)
LevelWalk:
	ld a, [wSuspend]        ; CW_SUSP: the scene has a `suspend others`
	and a
	jp nz, LevelWalkS
	ld de, SCN
	CW_R SCN_T
.st
	ld a, [wSuspend]        ; CW_SUSP at the statement (Errata 4): the site's bit
	and 1
	jp nz, .end
	CW_SLOT HERO0, HeroWalk
	CW_SLOT WALK0, WalkWalk
	CW_SLOT WALK1, WalkWalk
.end
	ret
LevelWalkS:                 ; Errata 5: every trail; the scene's main is the
	ld de, SCN              ; issuing script (no other site: no guard), the
	CW_R SCN_T              ; actors one run under a CW_SUSP guard
.g
	SUSP_GUARD 0, 1, .ge
	CW_SLOT HERO0, HeroWalk
	CW_SLOT WALK0, WalkWalk
	CW_SLOT WALK1, WalkWalk
.ge
	ret
HeroWalk:
	CW_D HeroEF             ; every frame when !dead (never waits: D)
	CW_R H_T0               ; main
	CW_T H_T1               ; the race's second branch
	ret
WalkWalk:
	CW_D WalkEF             ; every frame when !squashed (D)
	CW_T W_T                ; main
	ret

; ---- scene Level's script ----------------------------------------------------
LevelMain:
	call DrawHud            ; draw_hud()
	T8 SCN_T, LevelC1       ; wait until won
LevelC1:
	L3 1
	and a
	ret z
	S6 wSuspend, 1          ; suspend others {   (T16)
	call TextStart          ;   center("YOU WIN", 8)  (K9, constant arguments)
	ld hl, .win
	call TextStr
	ld bc, $9800 + 32 * 8 + 6
	call TextQueue
	T9 SCN_T, LevelE        ;   wait press start
.win db "YOU WIN", 0
LevelE:
	T9EDGE J_START
	S6 wSuspend, 0          ; }
	call Restart            ; restart()
	T15 SC_LEVEL, SCN_T     ; goto Level

Restart:
	S6 wLives, 3
	S6 wCoins, 0
	ret

; proc draw_hud() { text "♥{lives}  ●{coins}/8" at (0, 0) on win }  (K9)
DrawHud:
	call TextStart
	ld hl, .s1
	call TextStr
	L2 wLives
	call TextU8
	ld hl, .s2
	call TextStr
	L2 wCoins
	call TextU8
	ld hl, .s3
	call TextStr
	ld bc, $9800
	jp TextQueue
.s1 db "H", 0
.s2 db "  C", 0
.s3 db "/8", 0

; proc take_coin(c: platformer.TileCell)
TakeCoin:
	L2 tk_c                 ; settile(level, c.x, c.y, level_tiles.empty)  (K10)
	S3 hT0
	L2 tk_c + 1
	S3 hT2
	L1 T_EMPTY
	S3 hT4
	ld hl, LevelMap
	call SetTile
	B5 wCoins               ; coins += 1
	K11 SFX_COIN            ; play coin_sfx
	call DrawHud            ; draw_hud()
	L2 wCoins               ; if coins == COINS
	C1 COINS
	ret nz
	L1 19                   ;   settile(level, 19, 11, level_tiles.door_open)
	S3 hT0
	L1 11
	S3 hT2
	L1 T_DOOROPEN
	S3 hT4
	ld hl, LevelMap
	call SetTile
	L1 19                   ;   settile(level, 19, 12, level_tiles.door_open)
	S3 hT0
	L1 12
	S3 hT2
	L1 T_DOOROPEN
	S3 hT4
	ld hl, LevelMap
	call SetTile
	K11 SFX_OPEN            ;   play open_sfx
	ret

; ---- actor Hero ----------------------------------------------------------------
; every frame when !dead (D handler, DE = the hero)
HeroEF:
	L3 H_DEAD
	and a
	ret nz
KernelBegin::
	XARGF ctl_vel, H_VEL    ; platformer.control(&vel, &body, HERO_BODY)
	XARGF ctl_body, H_BODY
	XARGC ctl_k, HeroBody
	call Control
ControlEnd::
	XARGF st_pos, 2         ; let hit = platformer.step(&self.pos, &vel, &body, HERO_BODY, level)
	XARGF st_vel, H_VEL
	XARGF st_body, H_BODY
	XARGC st_k, HeroBody
	XARGCM st_level, LevelMap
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
	L2 hf_hit               ; if hit.ground && !body.was_grounded { play land_sfx }
	and a
	jr z, .1
	L3 H_BODY + SB_WAS
	and a
	jr nz, .1
	K11 SFX_LAND
.1
	L2 hf_hit + 2           ; if hit.picked { take_coin(hit.pickup) }
	and a
	jr z, .2
	L2 hf_hit + 3
	S1 tk_c
	L2 hf_hit + 4
	S1 tk_c + 1
	call TakeCoin
.2
	L2 hf_hit + 1           ; if hit.exit { Level.won = true }
	and a
	jr z, .3
	S6 SCN + 1, 1
.3
	ld h, d                 ; animate(self)  (K2: the actor's address)
	ld l, e
	XSTHL an_h
	call Animate
	ret

; proc animate(h: Hero)
Animate:
	K14 J_LEFT              ; if held.left { h.flip = true }
	jr z, .1
	XRARG an_h
	XS5R 9, 1
.1
	K14 J_RIGHT             ; if held.right { h.flip = false }
	jr z, .2
	XRARG an_h
	XS5R 9, 0
.2
	XRARG an_h              ; if !h.body.grounded
	L5 H_BODY + SB_GROUNDED
	and a
	jr nz, .gr
	XRARG an_h              ;   h.anim = none
	XS5R 12, 0
	XRARG an_h              ;   h.frame = if h.vel.y < 0 { hero.jump } else { hero.fall }
	A4 H_VEL + 2
	C8 0, 0
	jr nc, .fall
	L1 F_JUMP
	jr .fr
.fall
	L1 F_FALL
.fr
	S3 hT0
	XRARG an_h
	L4 hT0
	S4 8
	ret
.gr
	XRARG an_h              ; else if h.vel.x != 0
	A4 H_VEL
	XZW_HL
	jr z, .idle
	XRARG an_h              ;   if h.anim != hero.run { h.anim = hero.run }
	L5 12
	C1 A_RUN
	ret z
	XRARG an_h
	XS5R 12, A_RUN
	XRARG an_h              ;   (a different animation restarts the cycle)
	XS5R 13, 0
	ret
.idle
	XRARG an_h              ; else { h.anim = none; h.frame = hero.idle }
	XS5R 12, 0
	XRARG an_h
	XS5R 8, F_IDLE
	ret

; on hit Walker as w when !dead && !w.squashed (D: entered by phase 4 with
; DE = the hero, hT6 = w's slot index; S1's D5 form resolves it)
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
	A1 H_VEL + 2            ; if vel.y > 0 && pos.y + 16 <= w.pos.y + 4
	C8 1, 0
	jp c, .kill
	A1 5                    ;   pos.y + 16 -> hT0..2
	M1_TO_TMP hT0
	A3 hT0
	W1 0, 16, 0
	RESOLVE_W               ;   w.pos.y + 4 -> hT3..5
	A4 5
	M1_TO_TMP hT3
	A3 hT3
	W1 0, 4, 0
	XLTPX_TT hT3, hT0       ;   <= is !(w + 4 < pos + 16)
	jr c, .kill
	RESOLVE_W               ;   w.squashed = true
	XS5R W_SQ, 1
	A1 H_VEL + 2            ;   vel.y = -3
	ld [hl], 0
	A2
	ld [hl], $FD
	K11 SFX_STOMP           ;   play stomp_sfx
	ret
.kill
	S5 H_KILLED, 1          ; else { killed = true }
	ret

; main: loop { wait until body.hurt || killed; … }  (trail H_T0, R)
HeroMain:
	T8 H_T0, HeroC1
HeroC1:
	L3 H_BODY + SB_HURT
	and a
	jr nz, HeroDie
	L3 H_KILLED
	and a
	ret z
HeroDie:
	S5 H_DEAD, 1            ; dead = true
	S5 12, 0                ; anim none
	S5 8, F_DEAD            ; frame = hero.dead
	K11 SFX_DIE             ; play die_sfx
	A1 H_VEL                ; vel = (0, -3)
	ld [hl], 0
	A2
	ld [hl], 0
	A2
	ld [hl], 0
	A2
	ld [hl], $FD
	T7NORET H_T1 + 2, HeroB2 ; race {…} with {…}  (T12: branch 2's T record)
	S5 H_RACE, 0
HeroB1:                     ; loop { vel.y = min(vel.y + 0.25, 4); pos.y += vel.y; yield }
	L7 H_VEL + 2            ;   min has no row (G-8): Bin, then If and store
	XADDWI $40, 0
	XSTT hT0
	ld hl, hT0
	C8 $01, $04             ;   > 4 is !(< 4 + 1 ulp)
	jr c, .ok
	ld bc, $0400
	XSTT hT0
.ok
	XLDT hT0
	S7 H_VEL + 2
	L7 H_VEL + 2            ;   pos.y += vel.y
	A1 5
	XADDPX_FX
	T7 H_T0, HeroB1         ;   yield
HeroB2:                     ; with { wait 90 }
	T6N H_T1, HeroB2W, 90
HeroB2W:                    ; branch 2 completes (T13): the R loser, then join
	S5 H_T0, 0
	A1 H_T1 + 2             ; (the winner's own record nulled: no row says so)
	ld [hl], 0
	ld hl, wLives           ; lives -= 1
	dec [hl]
	call DrawHud            ; draw_hud()
	L2 wLives               ; if lives == 0 { goto GameOver }
	C1 0
	jr nz, .alive
	T15 SC_GAMEOVER, H_T0
.alive
	SETFLD_PX 2, 0, 8, 0    ; pos = START
	SETFLD_PX 5, 0, 120, 0
	A1 H_VEL                ; vel = (0, 0)
	ld [hl], 0
	A2
	ld [hl], 0
	A2
	ld [hl], 0
	A2
	ld [hl], 0
	S5 H_BODY, 0            ; body = platformer.State()
	S5 H_BODY + 1, 0
	S5 H_BODY + 2, 0
	S5 H_BODY + 3, 0
	S5 H_BODY + 4, 0
	S5 H_KILLED, 0          ; killed = false
	S5 H_DEAD, 0            ; dead = false
	jp HeroMain             ; the loop: its waits store to the parent trail

; ---- actor Walker -----------------------------------------------------------------
; every frame when !squashed (D, DE = the walker)
WalkEF:
	L3 W_SQ
	and a
	ret nz
	L3 W_DIR                ; let ax = if dir > 0 { pos.x + 16 } else { pos.x - 1 }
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
	XARGCM sa_m, LevelMap    ; let wall = platformer.solid_at(level, ax, pos.y + 8)
	XPX_VV sa_x, wf_ax
	A1 5
	XPX_TO_V sa_y
	A3 sa_y
	W1 0, 8, 0
	call SolidAt
	S1 wf_wall
	XARGCM sa_m, LevelMap    ; let ground = platformer.solid_at(level, ax, pos.y + 16)
	XPX_VV sa_x, wf_ax
	A1 5
	XPX_TO_V sa_y
	A3 sa_y
	W1 0, 16, 0
	call SolidAt
	S1 wf_ground
	L2 wf_wall              ; if wall || !ground { dir = -dir; flip = dir < 0 }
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
	L3 W_DIR                ; if dir > 0 { pos.x += 0.5 } else { pos.x -= 0.5 }
	C6 0
	jr c, .l
	A1 2
	W1 $80, 0, 0
	ret
.l
	A1 2
	W2 $80, 0, 0
	ret

; main: anim walk; wait until squashed; anim none; frame = squashed; wait 30; kill
WalkMain:
	L3 12                   ; anim walk: the one playing is a no-op, a
	C1 A_WALK               ;   different one restarts the cycle
	jr z, .walking
	S5 12, A_WALK
	S5 13, 0
.walking
	T8 W_T + 2, WalkC1
WalkC1:
	L3 W_SQ
	and a
	ret z
	S5 12, 0
	S5 8, F_SQUASHED
	T6N W_T, WalkW30, 30
WalkW30:
	ld a, [de]              ; kill (K4)
	or $40
	ld [de], a
	T10 W_T + 2

; ---- phase 4: Hero x Walker, 24-bit px (§10's pass; finding ▸ collision) -----
; One pair: the hero's box (2, 1, 12, 15) against the walker's (0, 0, 16, 16),
; on the pixel (integer) parts of 16.8 px: dx = w.x - h.x in -13..13 and
; dy = w.y - h.y in -14..15 overlap. Each axis is a 16-bit subtract and a
; biased unsigned range test.
MACRO PAIR_AXIS ; walker int offset, older's int tmp, bias, span, miss label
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
; (Re-lowered 2026-11-09 from Errata 6: the pass is skipped while the site's
; bit is set, §10 (Errata 4); the slot tests are F1's, which skip a slot
; killed this tick (Errata 5; was K6's `add a` / `jr z` / `jr c`). The
; hero's slot test stays once per pass: no `on hit` here can kill. Errata 6
; also put K8's freeze test before the entry (rulings ▸ Twenty-second round
; 2); Errata 7 drops it, as §10 allows: no `on hit` here reaches a site, so
; no bit can be set within the pass, and the pass returns above while one is.)
LevelCollide::
	ld a, [wSuspend]        ; §10: no phase 4 while a suspension is active
	and a
	ret nz
	ld a, [HERO0]           ; the hero's slot test (F1's)
	dec a
	cp $3F
	ret nc
	ld a, [HERO0 + 3]       ; the older owner's pixel x, y: once per pass
	ld [wPH], a
	ld a, [HERO0 + 4]
	ld [wPH + 1], a
	ld a, [HERO0 + 6]
	ld [wPH + 2], a
	ld a, [HERO0 + 7]
	ld [wPH + 3], a
	ld de, WALK0
	xor a
	ld [wPIdx], a           ; the walker's slot index
.pair
	ld a, [de]              ; the walker's slot test (F1's)
	dec a
	cp $3F
	jr nc, .next
.pb
	PAIR_AXIS 3, wPH, 13, 27, .next
	PAIR_AXIS 6, wPH + 2, 14, 30, .next
.ph
	push de                ; enter Hero's on hit with DE = the hero (§10)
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
	cp 2
	jr nz, .pair
	ret

; ---- phase 5 -------------------------------------------------------------------
ProgLifecycle:
	ld a, [wScene]
	and a
	ret nz
	ld hl, HERO0
	ld b, 1
	ld c, HERO_SIZE
	call PoolLife
	ld hl, WALK0
	ld b, 2
	ld c, WALK_SIZE
	jp PoolLife

; ---- phase 6: shadow OAM, slot order ----------------------------------------------
LevelDraw:
	ld de, HERO0
	ld a, [de]
	and a
	jr z, .w0
	ld a, 8
	call PlatDraw16
.w0
	ld de, WALK0
	ld a, [de]
	and a
	jr z, .w1
	ld a, 32
	call PlatDraw16
.w1
	ld de, WALK1
	ld a, [de]
	and a
	ret z
	ld a, 32
	jp PlatDraw16

; One actor's animation step and draw (04 §7 ▸ Animation as ruled; question
; 436): an actor playing an animation, visible and not frozen, steps its
; counter `anim_t` (+13), which wraps at the cycle's length (every 8 ticks x 2
; frames = 16), then shows frame anim - 1 + (anim_t >> 3 & 1) at +8. The
; level scene is the only issuer of a suspension, so while one is active
; (wSuspend) every actor is frozen and its counter stops. A different
; animation restarts the cycle at its store (Animate, WalkMain); a store of
; `none` need not, since the counter stands still under `none` and the next
; animation's store restarts it. DE = the slot base, A = its first tile; DE kept.
PlatDraw16:
	ldh [hT6], a
	ld h, d
	ld a, e
	add 11
	ld l, a
	ld a, [hl+]             ; visible
	and a
	ret z
	ld a, [wSuspend]        ; frozen: the counter stops
	and a
	jp nz, DrawActor16Box
	ld a, [hl]              ; anim
	and a
	jp z, DrawActor16Box
	ld b, a
	inc l
	ld a, [hl]              ; anim_t + 1, mod 16
	inc a
	and 15
	ld [hl], a
	rrca
	rrca
	rrca
	and 1
	add b
	dec a
	ld b, a
	ld a, l
	sub 5
	ld l, a
	ld [hl], b              ; frame
	jp DrawActor16Box

; ---- scene GameOver --------------------------------------------------------------
GameOverInit:
	ld hl, SCN
	ld [hl], SC_GAMEOVER
	ld hl, SCN + SCN_T
	ld [hl], HIGH(GameOverMain)
	inc l
	ld [hl], LOW(GameOverMain)
	ret
GameOverWalk:
	ld de, SCN
	CW_R SCN_T
	ret
GameOverMain:
	call TextStart          ; center("GAME OVER", 8)
	ld hl, .s
	call TextStr
	ld bc, $9800 + 32 * 8 + 5
	call TextQueue
	T9 SCN_T, GameOverE     ; wait press start
.s db "GAME OVER", 0
GameOverE:
	T9EDGE J_START
	call Restart            ; lives = 3; coins = 0
	T15 SC_LEVEL, SCN_T     ; goto Level
