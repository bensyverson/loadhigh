; plat11 under the compiled walk, with the platformer's real facts: hero
; on hit never waits (no record), hero and walker every frame never wait (D),
; hero main R, hero race branch T (null), walker main T (in wait until),
; scene main R, the scene's two other trails R (null). 7 bodies a tick.
INCLUDE "rt.inc"
INCLUDE "sched.inc"
INCLUDE "cw.inc"
DEF SCN EQU $D000       ; id, won, R@2, R@4, R@6
DEF SCN_SIZE EQU 8
DEF HERO0 EQU $D010     ; 25 base+fields, R@25, T@27, frame 31
DEF HERO_SIZE EQU 32
DEF WALK0 EQU $D040     ; 16, T@16
DEF WALK_SIZE EQU 20
SECTION "cw11", ROM0
SchedInit:
	COPY_IMG ScnImg, SCN, SCN_SIZE
	COPY_IMG HeroImg, HERO0, HERO_SIZE
	COPY_IMG WalkImg, WALK0, WALK_SIZE
	COPY_IMG WalkImg, WALK0 + WALK_SIZE, WALK_SIZE
	ret
ScnImg:
	db 0, 0
	TR2_RESUME StubRet
	TR2_NULL
	TR2_NULL
HeroImg:
	ACTOR_BASE 1
	ds 11, 0
	TR2_RESUME StubRet
	TR4_NULL
	db 0
WalkImg:
	ACTOR_BASE 2
	db 1, 0
	TR4_RESUME StubRet
SchedSceneWalk:
	ld de, SCN
	CW_R 2
	CW_R 4
	CW_R 6
	CW_SLOT HERO0, HeroWalk
	CW_SLOT WALK0, WalkerWalk
	CW_SLOT WALK0 + WALK_SIZE, WalkerWalk
	ret
HeroWalk:
	CW_D StubRet
	CW_R 25
	CW_T 27
	ret
WalkerWalk:
	CW_D StubRet
	CW_T 16
	ret
