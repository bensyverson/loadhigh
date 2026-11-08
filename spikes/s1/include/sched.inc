; Scheduler-measurement scaffolding shared by rom/plat11 and rom/syn64: one
; scene whose records are copied from ROM images at init, every resumed body
; a bare `ret` (StubRet, 4 M, the body's), so SchedBegin..SchedEnd minus
; 4 M per resumed trail is the walk's overhead (patterns.md §9).
DEF START_SCENE EQU 0
DEF UNION_BASE EQU $D000
DEF UNION_PAGES EQU 4

SECTION "union", WRAMX[UNION_BASE]
wUnion:: ds UNION_PAGES * 256

SECTION "sched scaffold", ROM0
SceneInitTbl: dw SchedInit
SceneWalkTbl: dw SchedSceneWalk
SceneCollideTbl: dw NoOp
SceneDrawTbl: dw NoOp
ProgLifecycle:
NoOp:
	ret
StubRet::
	ret

MACRO TR_RESUME ; label: a trail resumed every tick (timer 0)
	db HIGH(\1), LOW(\1), 0, 0
ENDM
MACRO TR_NULL
	db 0, 0, 0, 0
ENDM
MACRO TR_WAIT ; label, n
	db HIGH(\1), LOW(\1), LOW(\2), HIGH(\2)
ENDM
MACRO ACTOR_BASE ; kind
	db \1, 0, 0,0,0, 0,0,0, 0, 0, 0, 1, 0, 0
ENDM

; In: HL = image, DE = destination, B = length (0 = 256).
CopyImg::
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, CopyImg
	ret
MACRO COPY_IMG ; image, dest, len
	ld hl, \1
	ld de, \2
	ld b, \3
	call CopyImg
ENDM
