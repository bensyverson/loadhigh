; S3(c): the table-driven STAT handler writing SCX on 96 lines (24..119; the
; writes land in the HBlanks of lines 23..118), with the window on and 10
; objects on the lines DENSE_FIRST..DENSE_FIRST+63. 40 objects of 8 x 16
; cover 640 object-lines, so 10 objects on all 96 lines (960) cannot be built
; in one frame: two ROMs put the dense 64 lines at the top (DENSE_FIRST = 23)
; and the bottom (55), so every write's line has 10 objects in one of them.
; Define DENSE_FIRST, then include this file.

DEF STAT_SCHED EQU 1
DEF TEST_TICK_POST EQU 1
DEF BAND_FIRST EQU 24
DEF BAND_N EQU 96
DEF WIN_X EQU 87               ; the window covers screen x 80..159

INCLUDE "harness.inc"

SECTION "test", ROM0

; v(k), the SCX of band line BAND_FIRST + k: fine scroll 7, the longest
; mode 3 the background adds [Pan Docs ▸ Rendering].
MACRO BANDV
	DEF V = ((8 * (\1) + 7) & 255)
ENDM

BandSrc:
	; T[0] unused; T[i] = v(97 - i) for i = 1..97, with v(96) = v(95)
	db 0
FOR I, 1, BAND_N + 2
	IF I == 1
		BANDV BAND_N - 1
	ELSE
		BANDV BAND_N + 1 - I
	ENDC
	db V
ENDR
.end

TestInit:
	ld hl, BandSrc
	ld de, wBand
	ld c, BandSrc.end - BandSrc
.band
	ld a, [hl+]
	ld [de], a
	inc e
	dec c
	jr nz, .band
	ld hl, wSched
IF DEF(NO_BAND)
	ld a, SCHED_END
	ld [hl], a
	ret
ENDC
	ld a, BAND_FIRST - 1
	ld [hl+], a
	ld a, BAND_N
	ld [hl+], a
	ld a, LOW(BandStart)
	ld [hl+], a
	ld a, HIGH(BandStart)
	ld [hl+], a
	ld a, SCHED_END
	ld [hl+], a
TestTick:
TestCutBody:
	ret

TestTickPost:
	ld a, LCDC_BASE | LCDC_WIN_ON
	ld [wShLCDC], a
	ld a, WIN_X
	ld [wShWX], a
IF DEF(NO_BAND)
	ld a, SCHED_END
ELSE
	ld a, BAND_FIRST - 1
ENDC
	ld [wShLYC], a
	; 4 rows of 10 objects, row g on lines DENSE_FIRST + 16g .. + 15
	ld hl, wShadowOAM
	ld b, DENSE_FIRST + 16      ; OAM Y = line + 16
.grp
	ld c, 0
.obj
	ld a, b
	ld [hl+], a
	ld a, c
	swap a                  ; 16i
	add 8                   ; OAM X = screen x + 8
	ld [hl+], a
	ld a, OBJ_TILE
	ld [hl+], a
	xor a
	ld [hl+], a
	inc c
	ld a, c
	cp 10
	jr nz, .obj
	ld a, b
	add 16
	ld b, a
	cp DENSE_FIRST + 16 + 64
	jr nz, .grp
	ret
