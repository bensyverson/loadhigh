; 04 §7 ▸ `cut [fade N] { body }` on the ROM (patterns.md Errata 82 to
; 84). ldh-gb embeds this, and defines CUT, only in a program whose LIR
; holds a cut's arming (Term::WaitBetween). In the armed tick the cutting
; trail stores its record's resume (the body), its base and its record
; in hCutBase and hCutRec, the cut's N in hCutN and its site's lift in
; hCutLiftAt, and sets hCutPending and hCutBody (cuts.rs ▸
; arm). The next VBlank turns the LCD off (runtime.asm ▸ VBlank step 1),
; and MainLoop, having flushed the armed tick's frame, calls CutBetween
; instead of running a tick.

SECTION "cut.asm:@LINE@:hram", HRAM
hCutBody:: db           ; a cut's body is due between ticks
hCutRec:: dw            ; the cutting trail's record (its resume)
hCutBase:: dw           ; the cutting owner's base
hCutN:: dw              ; the cut's N, 0 for a bare cut
hCutLiftAt:: dw         ; its site's lift, CutLift_<site> (cuts.rs)
hCutLift:: dw           ; ticks to the lift, at the start of phase 3 (Errata 83)
hFadeIn:: dw            ; ticks every owner is frozen after a body's `goto` (Errata 84)

SECTION "cut.asm:@LINE@:between", ROM0
; Between the armed tick and the next, the LCD off and the armed tick's
; frame landed: no tick runs and `ticks` does not advance. The body runs
; as its trail's code with its owner's base, its writes landing
; unbudgeted; a camera's lines land with it, those the armed tick left
; due first, then those the body's move gains. Then, unless the body
; went to another scene, the fade in starts (FADE) and the lift is armed
; N ticks on (1 for a bare cut), and the LCD goes on: MainLoop waits for
; the next VBlank. After a `goto`, the new scene starts here and the LCD
; stays off, so MainLoop runs its first tick with it off, as the
; implicit cut's (Errata 84). Every register dies.
CutBetween:
	xor a
	ldh [hCutBody], a
	inc a
	ldh [hTickOff], a       ; unbudgeted, as a display-off tick's writes
	call QTickBegin
IF DEF(STREAM)
	call StreamStep
	call Publish
	call FlushPublished
	call QTickBegin
ENDC
	ldh a, [hCutBase]
	ld e, a
	ldh a, [hCutBase + 1]
	ld d, a
	ldh a, [hCutRec]
	ld l, a
	ldh a, [hCutRec + 1]
	ld h, a
	ld a, [hl+]
	ld l, [hl]
	ld h, a
	rst RST_JPHL            ; the body, which ends at its trail's next wait
IF DEF(STREAM)
	call StreamStep
ENDC
	call Publish
	call FlushPublished
	ld a, [wNextScene]
	and a
	jr nz, .scene
	ldh a, [hCutN]
	ld l, a
	ldh a, [hCutN + 1]
	ld h, a
	or l
	jr z, .bare
IF DEF(FADE)
	call FadeIn
ENDC
	jr .lift
.bare
	inc l                   ; HL = 1
.lift
	ld a, l
	ldh [hCutLift], a
	ld a, h
	ldh [hCutLift + 1], a
	jp LcdOn
.scene
	call Phase5             ; the old scene ends and the new one starts
	xor a
	ldh [hCutPending], a    ; the LCD is off already: no VBlank turns it off
	ldh a, [hCutN]
	ldh [hFadeIn], a
	ldh a, [hCutN + 1]
	ldh [hFadeIn + 1], a
	ret

; Between phase 1 and phase 3 of every tick. Carry set: every owner is
; frozen in this tick's phases 3 and 4, a fade-in tick after a body's
; `goto` (the new scene's first tick, with the LCD off, runs, and starts
; the fade in from the next). Otherwise a cut's lift counts down, and at
; 0 its site's lift runs (cuts.rs ▸ lifts), the start of phase 3 of the
; tick its trail resumes in (Errata 83). A, HL die.
CutTick:
	ldh a, [hFadeIn]
	ld l, a
	ldh a, [hFadeIn + 1]
	ld h, a
	or l
	jr z, .lift
	ldh a, [hTickOff]
	and a
	jr nz, .first
	dec hl
	ld a, l
	ldh [hFadeIn], a
	ld a, h
	ldh [hFadeIn + 1], a
	scf
	ret
.first
IF DEF(FADE)
	call FadeIn
ENDC
	and a
	ret
.lift
	ldh a, [hCutLift]
	ld l, a
	ldh a, [hCutLift + 1]
	ld h, a
	or l
	ret z
	dec hl
	ld a, l
	ldh [hCutLift], a
	ld a, h
	ldh [hCutLift + 1], a
	or l
	ret nz
	ldh a, [hCutLiftAt]
	ld l, a
	ldh a, [hCutLiftAt + 1]
	ld h, a
	jp hl                   ; returns with carry clear
