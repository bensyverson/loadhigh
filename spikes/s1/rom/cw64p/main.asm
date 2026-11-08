; syn64 under the compiled walk, variant p (d: handlers never wait;
; p: every handler a R record; l: as d with pools looped). 27 bodies a tick.
INCLUDE "rt.inc"
INCLUDE "sched.inc"
INCLUDE "cw.inc"
DEF SCN EQU $D000
DEF SCN_SIZE EQU 49
DEF SHIP0 EQU $D040
DEF SHIP_SIZE EQU 27
DEF SLOT_SIZE EQU 20
DEF POOLA EQU $D100
DEF POOLB EQU $D200
DEF POOLC EQU $D300
SECTION "cw64p", ROM0
SchedInit:
	COPY_IMG ScnImg, SCN, SCN_SIZE
	COPY_IMG ShipImg, SHIP0, SHIP_SIZE
	FOR I, 8
	COPY_IMG SlotImg, POOLA + I * SLOT_SIZE, SLOT_SIZE
	ENDR
	FOR I, 12
	COPY_IMG SlotImg, POOLB + I * SLOT_SIZE, SLOT_SIZE
	ENDR
	FOR I, 4
	COPY_IMG SlotImg, POOLC + I * SLOT_SIZE, SLOT_SIZE
	ENDR
	ret
FOR K, 12
Wait{d:K}:
	ld h, d
	ld a, e
	add 1 + 4 * K
	ld l, a
	ld [hl], LOW(40 + K)
	inc l
	ld [hl], HIGH(40 + K)
	ret
ENDR
ScnImg:
	db 0
	FOR K, 12
	TR4_WAIT Wait{d:K}, 3 + 3 * K
	ENDR
ShipImg:
	ACTOR_BASE 1
	ds 4, 0
	TR2_RESUME StubRet
	TR2_NULL
	TR2_RESUME StubRet
	TR2_RESUME StubRet
	db 0
SlotImg:
	ACTOR_BASE 2
	db 0, 0
	TR2_RESUME StubRet
	TR2_NULL
ShipWalk:
	CW_R 18
	CW_R 20
	CW_R 22
	CW_R 24
	ret
SlotWalk:
	CW_R 16
	CW_R 18
	ret
SchedSceneWalk:
	ld de, SCN
	FOR K, 12
	CW_T 1 + 4 * K
	ENDR
	CW_SLOT SHIP0, ShipWalk
	FOR I, 8
	CW_SLOT POOLA + I * SLOT_SIZE, SlotWalk
	ENDR
	FOR I, 12
	CW_SLOT POOLB + I * SLOT_SIZE, SlotWalk
	ENDR
	FOR I, 4
	CW_SLOT POOLC + I * SLOT_SIZE, SlotWalk
	ENDR
	ret
