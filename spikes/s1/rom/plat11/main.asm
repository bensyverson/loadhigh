; The platformer's level scene (spikes/s4/platformer.ldh), trail structure
; and WRAM layout per patterns.md §8, bodies stubbed (the kernels are S7's):
; scene 3 trails, Hero 4 (on hit, every frame, main, the race's branch),
; 2 Walkers × 2 (every frame, main) = 11.
INCLUDE "rt.inc"
INCLUDE "sched.inc"

DEF SCN EQU $D000       ; +0 id, +1 won, trails at 2 (3), sentinel 14, frame 15
DEF SCN_SIZE EQU 16
DEF SCN_T EQU 2
DEF HERO0 EQU $D010     ; 14 + vel 4 + body 5 + dead + killed = 25; trails 25 (4), sentinel 41, frame 42
DEF HERO_SIZE EQU 43
DEF HERO_T EQU 25
DEF WALK0 EQU $D040     ; 14 + dir + squashed = 16; trails 16 (2), sentinel 24
DEF WALK_SIZE EQU 25
DEF WALK_T EQU 16
DEF MAPSHADOW EQU $D100 ; `map level … ram`: 20 × 18 cells
DEF MAPSHADOW_SIZE EQU 360
EXPORT SCN, HERO0, WALK0, MAPSHADOW

SECTION "plat11", ROM0
SchedInit:
	COPY_IMG ScnImg, SCN, SCN_SIZE
	COPY_IMG HeroImg, HERO0, HERO_SIZE
	COPY_IMG WalkImg, WALK0, WALK_SIZE
	COPY_IMG WalkImg, WALK0 + WALK_SIZE, WALK_SIZE
	ret

ScnImg:
	db 0, 0                 ; id, won
	TR_RESUME StubRet       ; t0 main: wait until won
	TR_NULL                 ; t1, t2: the scene's other two trails, idle
	TR_NULL
	db $FF, 0
HeroImg:
	ACTOR_BASE 1
	ds 11, 0                ; vel, body, dead, killed
	TR_NULL                 ; t0 on hit Walker: idle
	TR_RESUME StubRet       ; t1 every frame when !dead
	TR_RESUME StubRet       ; t2 main: wait until body.hurt || killed
	TR_NULL                 ; t3 the race's second branch: idle until the race
	db $FF, 0
WalkImg:
	ACTOR_BASE 2
	db 1, 0                 ; dir, squashed
	TR_RESUME StubRet       ; t0 every frame when !squashed
	TR_RESUME StubRet       ; t1 main: wait until squashed
	db $FF

SchedSceneWalk:
	WALK_OWNER SCN, SCN_T
	WALK_POOL HERO0, 1, HERO_T, HERO_SIZE
	WALK_POOL WALK0, 2, WALK_T, WALK_SIZE
	ret
