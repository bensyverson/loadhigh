; Compiled walk per kind (rec-scheduler-walk, leaf MPA6Ll): trail shapes
; inlined at static offsets from DE. Throwaway measurement code.

; D: a handler that never waits: no record, a direct call. 6 M.
MACRO CW_D ; entry
	call \1
ENDM

; R: 2-byte record {hi, lo}, no timer. resumed 18, null 11.
MACRO CW_R ; offset
	ld h, d
	ld a, e
	add \1
	ld l, a
	ld a, [hl+]
	and a
	jr z, .n\@
	ld l, [hl]
	ld h, a
	rst RST_JPHL
.n\@
ENDM

; T: 4-byte record {timer lo, timer hi, hi, lo}, timer first.
; not due 26, due 39, timer 0 resumed 26, null 19.
MACRO CW_T ; offset
	ld h, d
	ld a, e
	add \1
	ld l, a
	ld a, [hl+]
	or [hl]
	jr z, .rdy\@
	dec l
	ld a, [hl]
	sub 1
	ld [hl+], a
	jr nc, .nb\@
	dec [hl]
	jr .n\@
.nb\@
	or [hl]
	jr nz, .n\@
.rdy\@
	inc l
	ld a, [hl+]
	and a
	jr z, .n\@
	ld l, [hl]
	ld h, a
	rst RST_JPHL
.n\@
ENDM

; One actor slot, unrolled: live 16 + the kind walk's ret 4 = 20; free 9.
MACRO CW_SLOT ; slot address, kind walk
	ld de, \1
	ld a, [de]
	add a
	jr z, .f\@
	jr c, .f\@
	call \2
.f\@
ENDM

; A pool as a loop (the ROM-saving form): live 31 + ret 4 = 35.
MACRO CW_POOL ; slot0, capacity, stride, kind walk
	ld de, \1
	ld c, \2
.slot\@
	ld a, [de]
	add a
	jr z, .next\@
	jr c, .next\@
	push bc
	call \4
	pop bc
.next\@
	ld a, e
	add \3
	ld e, a
	jr nc, .nc\@
	inc d
.nc\@
	dec c
	jr nz, .slot\@
ENDM

MACRO TR2_RESUME
	db HIGH(\1), LOW(\1)
ENDM
MACRO TR2_NULL
	db 0, 0
ENDM
MACRO TR4_RESUME ; timer 0
	db 0, 0, HIGH(\1), LOW(\1)
ENDM
MACRO TR4_NULL
	db 0, 0, 0, 0
ENDM
MACRO TR4_WAIT ; label, n
	db LOW(\2), HIGH(\2), HIGH(\1), LOW(\1)
ENDM
