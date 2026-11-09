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

; The slot test (patterns.md Errata 4): live kind ids are 1-63, so after
; `dec a` a live slot is 0-62 and free (0), reserved (bit 7) and kill-pending
; (bit 6) slots are all >= $3F: one compare skips all three.
; One actor slot, unrolled: live 16 + the kind walk's ret 4 = 20; free,
; reserved or killed 11. (Errata 3 and before: `add a` / `jr z` / `jr c`,
; free 9, and a kill-pending slot ran its turn.)
MACRO CW_SLOT ; slot address, kind walk
	ld de, \1
	ld a, [de]
	dec a
	cp $3F
	jr nc, .f\@
	call \2
.f\@
ENDM

; In a kind's walk, after a trail that can kill its own slot (K4): a slot
; killed this tick runs nothing more this tick (rulings, Fifteenth round 1).
; 6 alive; 9 killed (leaves the kind walk, whose `ret` it replaces).
MACRO CW_KILL
	ld a, [de]
	bit 6, a
	ret nz
ENDM

; A pool as a loop (the ROM-saving form): live 31 + ret 4 = 35; free,
; reserved or killed 19.
MACRO CW_POOL ; slot0, capacity, stride, kind walk
	ld de, \1
	ld c, \2
.slot\@
	ld a, [de]
	dec a
	cp $3F
	jr nc, .next\@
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

; F1, `for k in pool` (and `any`, `all`): the loop variable's slot base in
; DE, the owner's base saved on the stack, the count in a static byte (the
; body's calls clobber BC). FOR_INIT, then at the loop label FOR_TEST to the
; step label, the body, the step label, FOR_STEP.
; init 13; per visited slot 7 + body + 16; per skipped slot 8 + 16; the last
; slot's step 15; the end's `pop de` 3.
MACRO FOR_INIT ; slot0, capacity, count byte
	push de
	ld de, \1
	ld a, \2
	ld [\3], a
ENDM
MACRO FOR_TEST ; step label
	ld a, [de]
	dec a
	cp $3F
	jr nc, \1
ENDM
MACRO FOR_STEP ; stride, count byte, loop label
	ld a, e
	add \1
	ld e, a
	jr nc, .nc\@
	inc d
.nc\@
	ld hl, \2
	dec [hl]
	jr nz, \3
	pop de
ENDM

; K8 raise: after an emit's entry into a waiting handler whose T record, at
; DE + k, lies ahead of the emitter in this tick's walk, raise its timer by 1
; if the entry left its resume set; a yield's timer 0 becomes 2. The walk
; takes the extra count back at the record's turn this tick, so the wait
; resumes at t + N (rulings, Fourteenth round 9).
; 11 no wait; 26 after a wait (29 when the low byte carries); 31 after a yield.
MACRO EMIT_RAISE ; k
	ld h, d
	ld a, e
	add \1 + 2
	ld l, a
	ld a, [hl]
	and a
	jr z, .x\@
	dec l
	dec l
	ld a, [hl+]
	or [hl]
	jr nz, .nz\@
	dec l
	ld [hl], 1
	jr .inc\@
.nz\@
	dec l
.inc\@
	inc [hl]
	jr nz, .x\@
	inc l
	inc [hl]
.x\@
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
