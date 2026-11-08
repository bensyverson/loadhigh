; Pong (spikes/s4/pong.ldh, design 01's program), hand-lowered from
; spikes/patterns.md only. Row ids are the macros' names (rows.inc); the LIR
; is spikes/s1/pong.lir. Runtime code (collisions, OAM, scene init) is §10's.
INCLUDE "rt.inc"

DEF SC_TITLE  EQU 0
DEF SC_PLAY   EQU 1
DEF SC_RESULT EQU 2
DEF START_SCENE EQU SC_TITLE
DEF SFX_BLIP EQU 1
DEF SFX_BLOOP EQU 2
DEF SFX_POINT EQU 3
DEF K_PADDLE EQU 1
DEF K_BALL EQU 2

; Scene union (one page). Records per patterns.md §8.
DEF UNION_BASE EQU $D000
DEF UNION_PAGES EQU 1
DEF SCN  EQU $D000      ; scene owner record
DEF PAD0 EQU $D010      ; paddles: 2 slots, stride 20
DEF PAD1 EQU $D024
DEF BALL0 EQU $D040     ; Ball: 1 slot, 27 bytes
DEF PAD_SIZE EQU 20
DEF BALL_SIZE EQU 27
; Paddle: +14 cpu; trails at 15: t0 every frame; sentinel 19
DEF P_CPU EQU 14
DEF P_T EQU 15
; Ball: +14 vx +15 vy +16 moving +17 hits; trails at 18: t0 on hit, t1 every frame; sentinel 26
DEF B_VX EQU 14
DEF B_VY EQU 15
DEF B_MOV EQU 16
DEF B_HITS EQU 17
DEF B_T EQU 18
; Play: +0 id, +1 b.index, +2 b.gen, trails at 3: t0 main; sentinel 7
DEF PL_B EQU 1
DEF PL_T EQU 3
; Title, Result: +0 id, trails at 1: t0 main; sentinel 5
DEF TI_T EQU 1

SECTION "union", WRAMX[UNION_BASE]
wUnion:: ds 256

SECTION "vars", WRAM0
wP1:: db
wP2:: db
wLoser:: db             ; Side: 0 player, 1 cpu

SECTION "pong tables", ROM0, ALIGN[8]
PadAddrTbl: dw PAD0, PAD1
BallAddrTbl: dw BALL0

SECTION "pong", ROM0

SceneInitTbl: dw TitleInit, PlayInit, ResultInit
SceneWalkTbl: dw TitleWalk, PlayWalk, TitleWalk
SceneCollideTbl: dw NoOp, PlayCollide, NoOp
SceneDrawTbl: dw NoOp, PlayDraw, NoOp
NoOp: ret

PaddleDesc: db 2, PAD_SIZE, K_PADDLE, PAD_SIZE
	dw PAD0, PaddleTpl
PaddleTpl:              ; from +2: pos, frame, flip, pal, visible, anim, anim_t, cpu, trail, sentinel
	db 0,0,0, 0,0,0, 0, 0, 0, 1, 0, 0, 0
	db HIGH(PadEF), LOW(PadEF), 0, 0, $FF
BallDesc: db 1, BALL_SIZE, K_BALL, BALL_SIZE
	dw BALL0, BallTpl
BallTpl:
	db 0,0,0, 0,0,0, 0, 0, 0, 1, 0, 0
	db 1, 1, 0, 0           ; vx 1, vy 1, moving false, hits 0
	db 0, 0, 0, 0           ; t0 on hit: null
	db HIGH(BallEF), LOW(BallEF), 0, 0
	db $FF

; ---- scene init (phase 5): the owner record's idle trails; text rows blanked
MACRO SCENE_REC ; id, trail offset, entry
	ld hl, SCN
	ld [hl], \1
	ld hl, SCN + \2
	ld [hl], HIGH(\3)
	inc l
	ld [hl], LOW(\3)
	inc l
	inc l
	inc l
	ld [hl], $FF
ENDM
TitleInit:
	SCENE_REC SC_TITLE, TI_T, TitleMain
	jr ClearText
ResultInit:
	SCENE_REC SC_RESULT, TI_T, ResultMain
	jr ClearText
PlayInit:
	SCENE_REC SC_PLAY, PL_T, PlayMain
ClearText:
	ld bc, $9800
	call .row
	ld bc, $9800 + 32 * 6
	call .row
	ld bc, $9800 + 32 * 8
	call .row
	ld bc, $9800 + 32 * 12
.row
	push bc
	call TextStart
	ld hl, Blank20
	call TextStr
	pop bc
	jp TextQueue
Blank20: db "                    ", 0

; ---- phase 3 walks (§9)
TitleWalk:
	WALK_OWNER SCN, TI_T
	ret
PlayWalk:
	WALK_OWNER SCN, PL_T
	WALK_POOL PAD0, 2, P_T, PAD_SIZE
	WALK_POOL BALL0, 1, B_T, BALL_SIZE
	ret

; ---- phase 5: reserved spawns become live
ProgLifecycle:
	ld hl, PAD0
	ld b, 2
	ld c, PAD_SIZE
	call LivenPool
	ld hl, BALL0
	ld b, 1
	ld c, BALL_SIZE
	jp LivenPool

; ===========================================================================
; actor Paddle: every frame (t0)
PadEF:
	L3 P_CPU                ; if cpu
	and a
	jp z, .human
	K6J BALL0, .clamp        ; if Ball.alive
	ld hl, BALL0 + 5        ; K7 Ball.pos.y
	M1_TO_TMP hT0
	A3 hT0                  ; + 4
	W1 0, 4, 0
	A1 5                    ; pos.y + 12
	M1_TO_TMP hT3
	A3 hT3
	W1 0, 12, 0
	A3 hT0                  ; d = hT0 - hT3
	W3 sub, sbc, hT3, hT0
	A3 hT0                  ; if d > 4
	C9F 1, 4, 0             ; (C10: imm + 1 ulp; NC = >)
	jr c, .n1
	A1 5
	W1 0, 1, 0              ; pos.y += 1
.n1
	A3 hT0                  ; if d < -4
	C9F 0, $FC, $FF
	jr nc, .clamp
	A1 5
	W2 0, 1, 0              ; pos.y -= 1
	jr .clamp
.human
	K14 J_UP
	jr z, .n2
	A1 5
	W2 0, 2, 0
.n2
	K14 J_DOWN
	jr z, .clamp
	A1 5
	W1 0, 2, 0
.clamp                      ; pos.y = clamp(pos.y, 8, 120): std fn, inlined (no row; D2)
	A1 5
	C9F 0, 8, 0
	jr nc, .c2
	SETFLD_PX 5, 0, 8, 0
.c2
	A1 5
	C9F 1, 120, 0           ; > 120 (C10)
	jr c, .done
	SETFLD_PX 5, 0, 120, 0
.done
	ret                     ; T11: no wait in the body

; ===========================================================================
; actor Ball: on hit Paddle as p when moving (t0), entered by phase 4 with
; DE = the ball, hT6 = the paddle's slot index.
BallHit::
	L3 B_MOV                ; when moving
	and a
	ret z
	L3 B_VX                 ; a = vx < 0
	C5 0
	C12 nc
	S3 hT0
	ldh a, [hT6]            ; p's base (K5 without the gen check: a live pair)
	add a
	ld hl, PadAddrTbl
	add l
	ld l, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	A4 2                    ; C11 (corrected, D1): p.pos.x < pos.x
	ld a, [hl]
	ldh [hT4], a
	A2
	ld a, [hl]
	ldh [hT5], a
	A2
	ld a, [hl]
	xor $80
	ldh [hT6], a
	A1 4
	ld a, [hl]
	xor $80
	ld b, a
	A1 2
	ld a, [hl]
	ld c, a
	ldh a, [hT4]
	sub c
	A2
	ld a, [hl]
	ld c, a
	ldh a, [hT5]
	sbc c
	ldh a, [hT6]
	sbc b
	C12 nc                  ; bool
	ld b, a                 ; C7: == a
	ldh a, [hT0]
	ld c, a
	ld a, b
	cp c
	jr nz, .end
	L3 B_VX                 ; vx = -vx
	U1
	S2 B_VX
	B6 B_HITS               ; hits += 1
	L3 B_HITS               ; hits % 4 == 0
	and 3
	jr nz, .play
	L3 B_VX                 ; && abs(vx) < 3
	U3
	cp 3
	jr nc, .play
	L3 B_VX                 ; vx += sign(vx)
	U4
	S3 hT0
	L3 B_VX
	B2 add, hT0
	S2 B_VX
.play
	K11 SFX_BLIP
.end
	ret

; Ball: every frame when moving (t1)
BallEF:
	L3 B_MOV
	and a
	ret z
	L3 B_VX                 ; pos.x += vx
	W4 hT0
	A1 2
	W3 add, adc, hT0, hT3
	A1 2
	M1_FROM_TMP hT3
	L3 B_VY                 ; pos.y += vy
	W4 hT0
	A1 5
	W3 add, adc, hT0, hT3
	A1 5
	M1_FROM_TMP hT3
	A1 5                    ; pos.y <= 8 && vy < 0
	C9F 1, 8, 0
	jr nc, .alt
	L3 B_VY
	C5 0
	jr c, .do
.alt
	A1 5                    ; || pos.y >= 136 && vy > 0
	C9F 0, 136, 0
	jr c, .end
	L3 B_VY
	C6 0
	jr c, .end
.do
	L3 B_VY                 ; vy = -vy
	U1
	S2 B_VY
	K11 SFX_BLOOP
.end
	ret

; ===========================================================================
; proc show_scores() { text "P1 {p1}   CPU {p2}" at (1, 0) }   (K9)
ShowScores:
	call TextStart
	ld hl, .s1
	call TextStr
	L2 wP1
	call TextU8
	ld hl, .s2
	call TextStr
	L2 wP2
	call TextU8
	ld bc, $9800 + 1
	jp TextQueue
.s1 db "P1 ", 0
.s2 db "   CPU ", 0

; ===========================================================================
; scene Play: main script (t0), DE = SCN
PlayMain:
	ld hl, PaddleDesc       ; spawn Paddle(pos: (8, 64)) in paddles (K3)
	call Spawn
	ld a, h
	or l
	jr z, .s2
	SETREF_PX 2, 0, 8, 0
	SETREF_PX 1, 0, 64, 0
.s2
	ld hl, PaddleDesc       ; spawn Paddle(pos: (144, 64), cpu: true)
	call Spawn
	ld a, h
	or l
	jr z, .s3
	SETREF_PX 2, 0, 144, 0
	SETREF_PX 1, 0, 64, 0
	SETREF P_CPU - 7, 1
.s3
	ld hl, BallDesc         ; let b = spawn Ball(pos: (76, 72)) else { goto Title }
	call Spawn
	S3 hT0                  ; index
	ld a, h
	or l
	jr nz, .ok
	T15 SC_TITLE, PL_T
.ok
	SETREF_PX 2, 0, 76, 0
	SETREF_PX 1, 0, 72, 0
	A4 -6                   ; gen at +1
	ld a, [hl]
	S3 hT1
	L4 hT0
	S2 PL_B
	L4 hT1
	S2 PL_B + 1
	call ShowScores         ; show_scores() (K1)
PlayLoop:
	K5 PL_B, BallAddrTbl, PlayNone      ; b.pos = (76, 72)
	SETREF_PX 2, 0, 76, 0
	SETREF_PX 1, 0, 72, 0
	K5 PL_B, BallAddrTbl, PlayNone      ; b.hits = 0
	SETREF B_HITS, 0
	K5 PL_B, BallAddrTbl, PlayNone      ; b.moving = false
	SETREF B_MOV, 0
	L2 wLoser               ; b.vx = if loser == Side.player { -1 } else { 1 }
	C1 0
	jr nz, .e1
	L1 $FF
	jr .s1
.e1
	L1 1
.s1
	S3 hT1
	K5 PL_B, BallAddrTbl, PlayNone
	L4 hT1
	S4 B_VX
	call Rand0              ; let r = rand(0, 1)  (K12)
	ld b, 2
	ld c, 0
	call Range
	S3 hT0
	L4 hT0                  ; b.vy = if r == 0 { -1 } else { 1 }
	C1 0
	jr nz, .e2
	L1 $FF
	jr .s2
.e2
	L1 1
.s2
	S3 hT1
	K5 PL_B, BallAddrTbl, PlayNone
	L4 hT1
	S4 B_VY
	T6 PL_T, PlayW1, 60     ; wait 60
PlayW1:
	K5 PL_B, BallAddrTbl, PlayNone      ; b.moving = true
	SETREF B_MOV, 1
	T8 PL_T, PlayC1         ; wait until b.pos.x <= -8 || b.pos.x >= 160
PlayC1:
	K5 PL_B, BallAddrTbl, PlayNone
	A4 2
	C9F 1, $F8, $FF         ; <= -8 (C10)
	jr c, PlayA
	K5 PL_B, BallAddrTbl, PlayNone
	A4 2
	C9F 0, 160, 0
	jr nc, PlayA
PlayNone:
	ret
PlayA:
	K5 PL_B, BallAddrTbl, PlayNone      ; if b.pos.x < 0
	A4 2
	C9F 0, 0, 0
	jr nc, .else
	B5 wP2                  ; p2 += 1
	S6 wLoser, 0            ; loser = Side.player
	jr .fi
.else
	B5 wP1
	S6 wLoser, 1
.fi
	K11 SFX_POINT
	call ShowScores
	L2 wP1                  ; if p1 == 5 || p2 == 5 { goto Result }
	C1 5
	jr z, .res
	L2 wP2
	C1 5
	jr z, .res
	jp PlayLoop
.res
	T15 SC_RESULT, PL_T

; ===========================================================================
; scene Title
TitleMain:
	call TextStart          ; center("PONG", 6)  (std proc, constant args: K9)
	ld hl, TitlePong
	call TextStr
	ld bc, $9800 + 32 * 6 + 8
	call TextQueue
	call TextStart          ; center("PRESS START", 12)
	ld hl, TitlePress
	call TextStr
	ld bc, $9800 + 32 * 12 + 4
	call TextQueue
	T9 TI_T, TitleE         ; wait press start
TitleE:
	T9EDGE J_START
	S6 wP1, 0
	S6 wP2, 0
	S6 wLoser, 0
	T15 SC_PLAY, TI_T
TitlePong: db "PONG", 0
TitlePress: db "PRESS START", 0

; scene Result
ResultMain:
	call TextStart
	L2 wP1
	C1 5
	jr nz, .cpu
	ld hl, ResWin
	jr .t
.cpu
	ld hl, ResLose
.t
	call TextStr
	ld bc, $9800 + 32 * 8 + 6
	call TextQueue
	T9 TI_T, ResultE
ResultE:
	T9EDGE J_START
	T15 SC_TITLE, TI_T
ResWin: db "YOU WIN", 0
ResLose: db "CPU WINS", 0

; ===========================================================================
; phase 4 (§10): Ball × Paddle, paddles older; the ball's on hit enters
; only while its trail is null.
PlayCollide:
	K6 BALL0, .done
	ld a, [BALL0 + 4]
	ld b, a
	ld a, [BALL0 + 7]
	or b
	ret nz                  ; off the 0..255 square: no paddle there
	ld de, PAD0
	ld c, 0
.pad
	ld a, [de]
	add a
	jr z, .next
	jr c, .next
	ld h, d
	ld a, e
	add 3
	ld l, a
	ld a, [BALL0 + 3]       ; dx = bx - px in -7..7
	sub [hl]
	add 7
	cp 15
	jr nc, .next
	ld a, l
	add 3
	ld l, a
	ld a, [BALL0 + 6]       ; dy = by - py in -7..23
	sub [hl]
	add 7
	cp 31
	jr nc, .next
	ld a, [BALL0 + B_T]
	and a
	jr nz, .next
	push de
	push bc
	ld a, c
	ldh [hT6], a
	ld de, BALL0
	call BallHit
	pop bc
	pop de
.next
	ld a, e
	add PAD_SIZE
	ld e, a
	inc c
	ld a, c
	cp 2
	jr nz, .pad
.done
	ret

; phase 6: shadow OAM
PlayDraw:
	ld de, PAD0
	call .pad
	ld de, PAD1
	call .pad
	K6 BALL0, .nb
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
.nb
	ret
.pad
	ld a, [de]
	and a
	ret z
	ld h, d
	ld a, e
	add 6
	ld l, a
	ld a, [hl]
	add 16
	ld b, a
	dec l
	dec l
	dec l
	ld a, [hl]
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
	jp ObjAt
