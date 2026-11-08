; plat11 pessimistic: each of S1's 11 trails is a T record (timer first);
; S1's resumed ones at timer 0, its null ones null. 7 bodies a tick.
INCLUDE "rt.inc"
INCLUDE "sched.inc"
INCLUDE "cw.inc"
DEF SCN EQU $D000       ; id, won, T@2, T@6, T@10
DEF SCN_SIZE EQU 14
DEF HERO0 EQU $D010     ; 25, T@25 29 33 37
DEF HERO_SIZE EQU 42
DEF WALK0 EQU $D040     ; 16, T@16 20
DEF WALK_SIZE EQU 24
SECTION "cw11p", ROM0
SchedInit:
	COPY_IMG ScnImg, SCN, SCN_SIZE
	COPY_IMG HeroImg, HERO0, HERO_SIZE
	COPY_IMG WalkImg, WALK0, WALK_SIZE
	COPY_IMG WalkImg, WALK0 + WALK_SIZE, WALK_SIZE
	ret
ScnImg:
	db 0, 0
	TR4_RESUME StubRet
	TR4_NULL
	TR4_NULL
HeroImg:
	ACTOR_BASE 1
	ds 11, 0
	TR4_NULL
	TR4_RESUME StubRet
	TR4_RESUME StubRet
	TR4_NULL
	db 0
WalkImg:
	ACTOR_BASE 2
	db 1, 0
	TR4_RESUME StubRet
	TR4_RESUME StubRet
SchedSceneWalk:
	ld de, SCN
	CW_T 2
	CW_T 6
	CW_T 10
	CW_SLOT HERO0, HeroWalk
	CW_SLOT WALK0, WalkerWalk
	CW_SLOT WALK0 + WALK_SIZE, WalkerWalk
	ret
HeroWalk:
	CW_T 25
	CW_T 29
	CW_T 33
	CW_T 37
	ret
WalkerWalk:
	CW_T 16
	CW_T 20
	ret
