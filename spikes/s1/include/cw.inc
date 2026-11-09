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
; resumes at t + N (rulings, Fourteenth round 9). A `wait press` takes the
; yield's branch (Errata 5; rulings, Nineteenth round 4): its edge is first
; tested at t + 1. An entry that can leave only a `wait until` gets no raise.
; 11 no wait; 26 after a wait (29 when the low byte carries); 31 after a
; yield or a `wait press`.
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

; CW_SUSP guard: skip to the label while any of BITS is set in byte i of
; wSuspend. In the second walk (patterns.md Errata 5) every trail or run of
; trails that a suspension can freeze sits under one, testing the bits at its
; turn, so a suspension that ends in the issuer's turn lets later trails run
; that tick (rulings, Nineteenth round 1). 8 run; 9 skipped.
MACRO SUSP_GUARD ; i, BITS, skip label
	ld a, [wSuspend + \1]
	and \2
	jr nz, \3
ENDM

; K8's freeze test (Errata 5): before an emit's entry into a handler that a
; suspension can freeze, skip it while any of BITS is set (rulings, Nineteenth
; round 2: an emit does not enter a frozen owner's handler). 8 run; 9 skipped.
MACRO EMIT_FREEZE ; i, BITS, skip label
	ld a, [wSuspend + \1]
	and \2
	jr nz, \3
ENDM

; K8's slot test (Errata 5): F1's test on an actor slot's kind byte before an
; emit's (or phase 4's) entry, skipping a free, reserved or kill-pending slot
; (rulings, Nineteenth round 3). 9 live; 10 skipped. (Errata 4 and before:
; `add a` / `jr z` / `jr c`, which entered a kill-pending slot.)
MACRO EMIT_SLOT ; slot address, skip label
	ld a, [\1]
	dec a
	cp $3F
	jr nc, \2
ENDM

; Errata 6: the raise list. In a scene with a suspend site, a raised record
; that a suspension then freezes at its turn in the same tick never has the
; raise taken back by CW_T, so its wait would end a tick late (04 §3: that
; turn neither counts nor resumes; 04 §5: a frozen turn neither runs nor
; counts). Each raise therefore notes the record's timer address in wRaised
; (count wRaisedN, cleared at the top of phase 3; wRaised directly after it,
; both in one page), and a
; CW_SUSP guard whose run holds a record K8 raise can reach skips through
; RAISE_UNDO_TEST / RAISE_UNDO, which take this tick's raise back.
;
; EMIT_RAISE with the note: the raised paths go on to RAISE_NOTE's 19, the
; no-wait path does not. 11 no wait; 45 after a wait (48 when the low byte
; carries); 50 after a yield or a `wait press`.
MACRO EMIT_RAISE_L ; k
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
	jr nz, .l\@
	inc l
	inc [hl]
.l\@
	RAISE_NOTE \1
.x\@
ENDM

; The note: append DE + k (the record's timer, which never crosses a page)
; to wRaised. 19.
MACRO RAISE_NOTE ; k
	ld hl, wRaisedN
	ld a, [hl]
	inc [hl]
	add a
	add LOW(wRaised)
	ld l, a
	ld a, e
	add \1
	ld [hl+], a
	ld [hl], d
ENDM

; At the top of phase 3, in a scene with a suspend site and a raise. 5.
MACRO RAISE_CLEAR
	xor a
	ld [wRaisedN], a
ENDM

; A guard's skip path: on to the label when nothing was raised this tick. 8
; empty (to the label); 7 otherwise, then RAISE_UNDO per record.
MACRO RAISE_UNDO_TEST ; done label
	ld a, [wRaisedN]
	and a
	jr z, \1
ENDM

; Per record of the run that K8 raise can reach, its timer at a static
; address (a pooled kind: BC from DE + k per slot). 9 + RaiseUndo.
MACRO RAISE_UNDO ; timer address
	ld bc, \1
	call RaiseUndo
ENDM

; RaiseUndo: BC = a frozen record's timer; if this tick's list holds it, its
; timer - 1 (the raise taken back; a record is raised at most once a tick,
; since K8 enters only an idle trail). The caller has seen wRaisedN > 0.
; Preserves DE. Setup 10 (after RAISE_UNDO's call); per entry passed 11 (the
; low byte differs) or 15 (the high byte differs), the last one 1 less, then
; 7 when not found; the entry that matches 29 (31 with a borrow), its `ret`
; included.
MACRO RAISE_UNDO_ROUTINE
RaiseUndo:
	push de
	ld hl, wRaisedN
	ld a, [hl+]
	ld e, a
.loop\@
	ld a, [hl+]
	cp c
	jr nz, .no\@
	ld a, [hl]
	cp b
	jr z, .hit\@
.no\@
	inc l
	dec e
	jr nz, .loop\@
	pop de
	ret
.hit\@
	ld h, b
	ld l, c
	ld a, [hl]
	sub 1
	ld [hl+], a
	jr nc, .d\@
	dec [hl]
.d\@
	pop de
	ret
ENDM

; Errata 7: the raise marks, replacing Errata 6's list (kept above for S2's
; calibrations). Every raisable record (a T record K8 raise can reach, in a
; scene with a suspend site) has a 2-byte link directly before it, at k - 2
; (lo) and k - 1 (hi), 0 while unmarked. A raise links the record into this
; tick's chain, its link taking the old head and the head (wRaisedH, a word
; in the scene record, never crossing a page) taking the link's address. The
; chain ends at a head whose hi byte is $FF (no WRAM address), the head's idle
; value, so a marked link's hi byte is never 0: one test reads "raised this
; tick" at the record itself. Every path that skips a raisable record's turn
; takes the raise back through RAISE_TAKE in O(1); RAISE_UNMARK, after phase 3,
; unmarks the chain in O(raises). No bound: each record holds its own link.
;
; EMIT_RAISE with the mark: the raised paths go on to RAISE_MARK's 23, the
; no-wait path does not. 11 no wait; 49 after a wait (52 when the low byte
; carries); 54 after a yield or a `wait press`.
MACRO EMIT_RAISE_M ; k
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
	jr nz, .l\@
	inc l
	inc [hl]
.l\@
	RAISE_MARK \1
.x\@
ENDM

; The mark: link DE + k - 2 into the chain. Clobbers BC. 23.
MACRO RAISE_MARK ; k
	ld hl, wRaisedH
	ld a, [hl+]
	ld c, a
	ld b, [hl]
	ld [hl], d
	dec l
	ld a, e
	add \1 - 2
	ld [hl], a
	ld l, a
	ld h, d
	ld [hl], c
	inc l
	ld [hl], b
ENDM

; A skip path's first test: on to the label when nothing was raised this
; tick. 8 empty (to the label); 7 otherwise, then RAISE_TAKE per record.
MACRO RAISE_TAKE_TEST ; done label
	ld a, [wRaisedH + 1]
	inc a
	jr z, \1
ENDM

; Per raisable record the path skips, DE = its owner, the record at k: if it
; was raised this tick, its timer - 1. 11 not raised; 19 taken back (21 with
; a borrow).
MACRO RAISE_TAKE ; k
	ld h, d
	ld a, e
	add \1 - 1
	ld l, a
	ld a, [hl+]
	and a
	jr z, .n\@
	ld a, [hl]
	sub 1
	ld [hl+], a
	jr nc, .n\@
	dec [hl]
.n\@
ENDM

; The same at a static address (a slot named absolutely): 9; 17 (19).
MACRO RAISE_TAKE_A ; the record's timer address
	ld hl, \1 - 1
	ld a, [hl+]
	and a
	jr z, .n\@
	ld a, [hl]
	sub 1
	ld [hl+], a
	jr nc, .n\@
	dec [hl]
.n\@
ENDM

; After phase 3, in a scene with a suspend site and a raise: unmark this
; tick's chain. 8 empty; else 13 + RaiseUnmark (28 + 17n in all).
MACRO RAISE_UNMARK
	ld a, [wRaisedH + 1]
	inc a
	jr z, .d\@
	call RaiseUnmark
.d\@
ENDM

; RaiseUnmark: zero each link of the chain and leave it empty. Clobbers HL,
; A, B. Setup 12; 17 per link (16 the last); `ret` 4: 15 + 17n.
MACRO RAISE_UNMARK_ROUTINE
RaiseUnmark:
	ld hl, wRaisedH
	ld a, [hl+]
	ld b, [hl]
	ld [hl], $FF
	ld l, a
	ld h, b
.loop\@
	ld a, [hl]
	ld [hl], 0
	inc l
	ld b, [hl]
	ld [hl], 0
	ld l, a
	ld h, b
	inc b
	jr nz, .loop\@
	ret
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
