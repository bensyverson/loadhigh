; Synthetic 64-trail scene in the shmup's mix (10 ▸ S1, Revision 2): 24 pool
; slots (pools of 8, 12 and 4) with an `every frame` and an `on hit` trail
; each = 48; the ship's 4 (every frame, on hit, and two `wait until`: the main
; script and its par branch) = 4; 12 scene trails on `wait N` = 12. Bodies
; stubbed; a due `wait N` re-arms with T6 (24 M, the body's).
INCLUDE "rt.inc"
INCLUDE "sched.inc"

DEF SCN EQU $D000       ; +0 id, trails at 1 (12), sentinel 49
DEF SCN_SIZE EQU 50
DEF SCN_T EQU 1
DEF SHIP0 EQU $D040     ; 14 + 4 fields; trails 18 (4), sentinel 34, frame 35 (par count)
DEF SHIP_SIZE EQU 36
DEF SHIP_T EQU 18
DEF SLOT_SIZE EQU 25    ; 14 + 2 fields; trails 16 (2), sentinel 24
DEF SLOT_T EQU 16
DEF POOLA EQU $D100     ; 8 slots, stride 25 (200 B, one page)
DEF POOLB EQU $D200     ; 12 slots: 300 B > a page, so stride 32 (§9)
DEF POOLC EQU $D380     ; 4 slots, stride 25
EXPORT SCN, SHIP0, POOLA, POOLB, POOLC

SECTION "syn64", ROM0
SchedInit:
	COPY_IMG ScnImg, SCN, SCN_SIZE
	COPY_IMG ShipImg, SHIP0, SHIP_SIZE
	FOR I, 8
	COPY_IMG SlotImg, POOLA + I * 25, SLOT_SIZE
	ENDR
	FOR I, 12
	COPY_IMG SlotImg, POOLB + I * 32, SLOT_SIZE
	ENDR
	FOR I, 4
	COPY_IMG SlotImg, POOLC + I * 25, SLOT_SIZE
	ENDR
	ret

; Scene trail k waits 40 + k ticks, forever: `loop { wait N; … }`.
FOR K, 12
Wait{d:K}:
	T6 SCN_T + 4 * K, Wait{d:K}, 40 + K
ENDR

ScnImg:
	db 0
	FOR K, 12
	TR_WAIT Wait{d:K}, 3 + 3 * K   ; staggered first deadlines
	ENDR
	db $FF
ShipImg:
	ACTOR_BASE 1
	ds 4, 0
	TR_RESUME StubRet       ; every frame
	TR_NULL                 ; on hit
	TR_RESUME StubRet       ; main: wait until
	TR_RESUME StubRet       ; par branch: wait until
	db $FF, 0
SlotImg:
	ACTOR_BASE 2
	db 0, 0
	TR_RESUME StubRet       ; every frame
	TR_NULL                 ; on hit
	db $FF

SchedSceneWalk:
	WALK_OWNER SCN, SCN_T
	WALK_POOL SHIP0, 1, SHIP_T, SHIP_SIZE
	WALK_POOL POOLA, 8, SLOT_T, 25
	WALK_POOL POOLB, 12, SLOT_T, 32
	WALK_POOL POOLC, 4, SLOT_T, 25
	ret
