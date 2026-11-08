; Spike S0 (job Cq2plK): spikes/s0/s0.ldh, hand-lowered from the frozen
; pattern table spikes/patterns.md (SHA-256 ce0e0b69…) only. Row ids are the
; macros' names (S1's include/rows.inc and rows2.inc; include/rows3.inc for
; Errata 2's T6); the compiled walk is S1's include/cw.inc (patterns.md §9).
; Runtime code (phase 4's pair test, phase 5, phase 6, scene init) is §10's
; and says so. Sections are named for the source construct they lower
; (06 ▸ Stages, R16's fallback), and every statement's code starts at a label
; `.L<n>`, n its line in s0.ldh, so a PC maps to a statement through the .sym.
INCLUDE "rt.inc"
INCLUDE "cw.inc"
INCLUDE "rows3.inc"

; The runtime's contract (rt.inc): the start scene and the union's place.
DEF SC_PLAY EQU 0
DEF START_SCENE EQU SC_PLAY
DEF UNION_BASE EQU $D000
DEF UNION_PAGES EQU 1

; Each construct's layout constants follow its SECTION line, so an error in
; one maps to the construct through the section name above it.
SECTION "s0.ldh:23 scene Play: the scene union", WRAMX[UNION_BASE]
; Scene union (one page), records per patterns.md §8.
DEF SCN   EQU $D000     ; Play's owner record
DEF PAD0  EQU $D010     ; Paddle: a single kind, a one-slot pool
DEF BALL0 EQU $D020     ; Ball: a single kind, a one-slot pool
wUnion:: ds 256

SECTION "s0.ldh:5 var misses", WRAM0
wMisses:: db

SECTION "s0.ldh:6 actor Paddle: slot table", ROM0, ALIGN[8]
PadAddrTbl: dw PAD0
SECTION "s0.ldh:12 actor Ball: slot table", ROM0, ALIGN[8]
BallAddrTbl: dw BALL0

SECTION "s0.ldh:6 actor Paddle", ROM0
DEF K_PADDLE EQU 1
DEF PAD_SIZE EQU 14     ; actor base; no kind fields; every frame is D (no record)
PaddleDesc: db 1, PAD_SIZE, K_PADDLE, PAD_SIZE
	dw PAD0, PaddleTpl
PaddleTpl:              ; from +2: pos, frame, flip, pal, visible, anim, anim_t
	db 0,0,0, 0,0,0, 0, 0, 0, 1, 0, 0

; every frame (line 7): D, entered by the walk's call (T11: ret)
Paddle_every_L7::
.L8                     ; if held.up && pos.y > 8 { pos.y -= 2 }
	K14 J_UP
	jr z, .L9
	A1 5
	C9F 1, 8, 0             ; > 8: C10, imm + 1 ulp, NC
	jr c, .L9
	A1 5
	W2 0, 2, 0
.L9                     ; if held.down && pos.y < 120 { pos.y += 2 }
	K14 J_DOWN
	jr z, .end
	A1 5
	C9F 0, 120, 0           ; < 120: C9, C
	jr nc, .end
	A1 5
	W1 0, 2, 0
.end
	ret

; Paddle's walk (patterns.md §9): its one trail, D.
Paddle_walk::
	CW_D Paddle_every_L7
	ret

SECTION "s0.ldh:12 actor Ball", ROM0
DEF K_BALL EQU 2
DEF BALL_SIZE EQU 20    ; base 14, vx, vy, on hit's T record 4; every frame is D
DEF B_VX EQU 14
DEF B_VY EQU 15
DEF B_T  EQU 16         ; on hit Paddle: T {timer lo, timer hi, resume hi, lo}
BallDesc: db 1, BALL_SIZE, K_BALL, BALL_SIZE
	dw BALL0, BallTpl
BallTpl:
	db 0,0,0, 0,0,0, 0, 0, 0, 1, 0, 0
	db $FF, 1               ; vx -1, vy 1
	db 0, 0, 0, 0           ; on hit: T, null, timer 0

; on hit Paddle as p (line 15): T (it reaches wait 8), entered by phase 4
; with DE = the ball and hT6 = the paddle's slot index, only while null.
Ball_hit_L15::
.L15
	S5 B_VX, 3              ; vx = 3
	T6E2 B_T, .w15, 8       ; wait 8
.w15
	S5 B_VX, 2              ; vx = 2
	T10 B_T + 2             ; T11: a waiting on hit ends as T10, at resume hi

; every frame (line 16): D
Ball_every_L16::
.L17                    ; pos.x += vx
	L3 B_VX
	W4 hT0
	A1 2
	W3 add, adc, hT0, hT3
	A1 2
	M1_FROM_TMP hT3
.L18                    ; pos.y += vy
	L3 B_VY
	W4 hT0
	A1 5
	W3 add, adc, hT0, hT3
	A1 5
	M1_FROM_TMP hT3
.L19                    ; if pos.y <= 8 || pos.y >= 136 { vy = -vy }
	A1 5
	C9F 1, 8, 0             ; <= 8: C10, C
	jr c, .do19
	A1 5
	C9F 0, 136, 0           ; >= 136: C9, NC
	jr c, .L20
.do19
	L3 B_VY
	U1
	S2 B_VY
.L20                    ; if pos.x >= 152 { vx = -2 }
	A1 2
	C9F 0, 152, 0
	jr c, .end
	S5 B_VX, $FE
.end
	ret

; Ball's walk (patterns.md §9): its trails in declaration order.
Ball_walk::
	CW_T B_T                ; on hit Paddle (line 15)
	CW_D Ball_every_L16     ; every frame (line 16)
	ret

SECTION "s0.ldh:23 scene Play", ROM0
; Play: +0 id, +1 main's R record {resume hi, lo}, +3 the frame: b (index, gen)
DEF PL_T EQU 1
DEF PL_B EQU 3

; main script (line 23), R (its one wait is untimed); DE = SCN
Play_main_L23::
.L24                    ; spawn Paddle(pos: (8, 64))  (K3)
	ld hl, PaddleDesc
	call Spawn
	ld a, h
	or l
	jr z, .L25
	SETREF_PX 2, 0, 8, 0
	SETREF_PX 1, 0, 64, 0
.L25                    ; let b = spawn Ball(pos: (80, 72)) else { goto Play }
	ld hl, BallDesc
	call Spawn
	S3 hT0                  ; index
	ld a, h
	or l
	jr nz, .ok25
	T15 SC_PLAY, PL_T
.ok25
	SETREF_PX 2, 0, 80, 0
	SETREF_PX 1, 0, 72, 0
	A4 -6                   ; gen at +1
	ld a, [hl]
	S3 hT1
	L4 hT0
	S2 PL_B
	L4 hT1
	S2 PL_B + 1
.L26                    ; loop
.L27                    ; text "MISS {misses}" at (1, 0)  (K9)
	call TextStart
	ld hl, .s27
	call TextStr
	L2 wMisses
	call TextU8
	ld bc, $9800 + 1
	call TextQueue
.L28                    ; wait until b.pos.x < 0  (T8: falls into the test)
	T8 PL_T, .L28c
.L28c
	K5 PL_B, BallAddrTbl, .none
	A4 2
	C9F 0, 0, 0
	jr c, .L29
.none
	ret
.L29                    ; misses += 1
	B5 wMisses
.L30                    ; b.pos = (80, 72)
	K5 PL_B, BallAddrTbl, .none
	SETREF_PX 2, 0, 80, 0
	SETREF_PX 1, 0, 72, 0
.L31                    ; b.vx = -1
	K5 PL_B, BallAddrTbl, .none
	SETREF B_VX, $FF
.L32                    ; let r = rand(0, 1)  (K12)
	call Rand0
	ld b, 2
	ld c, 0
	call Range
	S3 hT0
.L33                    ; b.vy = if r == 0 { -1 } else { 1 }
	L4 hT0
	C1 0
	jr nz, .e33
	L1 $FF
	jr .s33
.e33
	L1 1
.s33
	S3 hT1
	K5 PL_B, BallAddrTbl, .none
	L4 hT1
	S4 B_VY
.L26j                   ; the loop's back edge (line 26)
	jp .L26                 ; T1
.s27 db "MISS ", 0

SECTION "s0.ldh:23 scene Play: phases 3-6", ROM0

SceneInitTbl: dw PlayInit
SceneWalkTbl: dw Phase3_Play
SceneCollideTbl: dw PlayCollide
SceneDrawTbl: dw PlayDraw

; phase 5's scene start (§10): the owner record's id and idle main trail.
PlayInit:
	ld hl, SCN
	ld [hl], SC_PLAY
	ld hl, SCN + PL_T
	ld [hl], HIGH(Play_main_L23)
	inc l
	ld [hl], LOW(Play_main_L23)
	ret

; phase 3: the compiled walk (patterns.md §9). No suspend: no CW_SUSP.
Phase3_Play::
	ld de, SCN
	CW_R PL_T               ; the scene's main script
	CW_SLOT PAD0, Paddle_walk     ; kinds in declaration order: Paddle,
	CW_SLOT BALL0, Ball_walk      ; then Ball
	ret

; phase 4 (§10): the one ordered pair, Paddle (older kind) × Ball; only
; Ball has an on hit. Hitboxes at floor(pos), sized by the sprite, strict
; overlap (S2's SPIKE CHOICE): -8 < ball.x - pad.x < 8, -8 < ball.y - pad.y < 24.
PlayCollide:
	ld a, [PAD0]
	add a
	ret z
	ret c
	ld a, [BALL0]
	add a
	ret z
	ret c
	ld a, [BALL0 + B_T + 2] ; a waiting on hit is entered only while null
	and a
	ret nz
	ld hl, PAD0 + 3         ; dx = ball.x - pad.x (integer bytes), 16-bit
	ld a, [BALL0 + 3]
	sub [hl]
	ld c, a
	inc l
	ld a, [BALL0 + 4]
	sbc [hl]
	ld b, a
	ld a, c                 ; dx + 7 in 0..14
	add 7
	ld c, a
	ld a, b
	adc 0
	ret nz
	ld a, c
	cp 15
	ret nc
	ld hl, PAD0 + 6         ; dy = ball.y - pad.y
	ld a, [BALL0 + 6]
	sub [hl]
	ld c, a
	inc l
	ld a, [BALL0 + 7]
	sbc [hl]
	ld b, a
	ld a, c                 ; dy + 7 in 0..30
	add 7
	ld c, a
	ld a, b
	adc 0
	ret nz
	ld a, c
	cp 31
	ret nc
	xor a
	ldh [hT6], a            ; p: the paddle's slot index
	ld de, BALL0
	jp Ball_hit_L15

; phase 5 (§10): reserved spawns become live.
ProgLifecycle:
	ld hl, PAD0
	ld b, 1
	ld c, PAD_SIZE
	call LivenPool
	ld hl, BALL0
	ld b, 1
	ld c, BALL_SIZE
	jp LivenPool

; phase 6 (§10): shadow OAM, slot order (S1's Pong drawing).
PlayDraw:
	ld a, [PAD0]
	and a
	jr z, .ball
	ld a, [PAD0 + 7]
	and a
	jr nz, .ball
	ld a, [PAD0 + 6]
	add 16
	ld b, a
	ld a, [PAD0 + 3]
	add 8
	ld c, a
	push bc
	ld a, 2
	call ObjAt
	pop bc
	ld a, b
	add 16
	ld b, a
	ld a, 4
	call ObjAt
.ball
	ld a, [BALL0]
	and a
	ret z
	ld a, [BALL0 + 4]
	ld b, a
	ld a, [BALL0 + 7]
	or b
	ret nz
	ld a, [BALL0 + 6]
	add 16
	ld b, a
	ld a, [BALL0 + 3]
	add 8
	ld c, a
	ld a, 4
	jp ObjAt
