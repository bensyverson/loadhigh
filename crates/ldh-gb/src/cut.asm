; 04 §7 ▸ `cut [fade N] { body }` on the ROM (patterns.md Errata 82 to
; 87). ldh-gb embeds this, and defines CUT, only in a program whose LIR
; holds a cut's arming (Term::WaitBetween). In the armed tick the cutting
; trail stores its record's resume (the body), its base and its record
; in hCutBase and hCutRec, the cut's N in hCutN and its site's lift in
; hCutLiftAt, and sets hCutPending and hCutBody (cuts.rs ▸
; arm). The next VBlank turns the LCD off (runtime.asm ▸ VBlank step 1),
; and MainLoop, having flushed the armed tick's frame, calls CutBetween
; instead of running a tick; after an armed tick that ran with the LCD
; off already, MainLoop calls it at once (Errata 87).

SECTION "cut.asm:@LINE@:hram", HRAM
hCutBody:: db           ; a cut's body is due between ticks
hCutRec:: dw            ; the cutting trail's record (its resume)
hCutBase:: dw           ; the cutting owner's base
hCutN:: dw              ; the cut's N, 0 for a bare cut
hCutLiftAt:: dw         ; its site's lift, CutLift_<site> (cuts.rs)
hCutLift:: dw           ; ticks to the lift, at the start of phase 3 (Errata 83)
hFadeIn:: dw            ; ticks every owner is frozen after a body's `goto` (Errata 84)
hFadeNext:: dw          ; a cut's fade out, held through that freeze (Errata 86)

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
	ld l, a
	ldh a, [hCutN + 1]
	ldh [hFadeIn + 1], a
IF DEF(FADE)
	or l
	ret z
	xor a                   ; the fade in's start, blank, which the scene
	ldh [hPal], a           ; start's identity would show for a frame
ENDC
	ret

; Between phase 1 and phase 3 of every tick. Carry set: every owner is
; frozen in this tick's phases 3 and 4, a fade-in tick after a body's
; `goto` (the new scene's first tick, with the LCD off, runs, and starts
; the fade in from the next); as the freeze ends, a cut's fade out held
; through it starts from the next tick (Errata 86). In every tick but
; that first, a cut's lift counts down, and at 0 its site's lift runs
; (cut_timers.rs ▸ lift), at the start of phase 3 of the tick its trail
; resumes in (Errata 83), with carry set in a fade-in tick, where no walk
; runs (Errata 85). A, HL die.
CutTick:
	ldh a, [hFadeIn]
	ld l, a
	ldh a, [hFadeIn + 1]
	ld h, a
	or l
	jr z, .lift             ; carry clear
	ldh a, [hTickOff]
	and a
	jr nz, .first
	dec hl
	ld a, l
	ldh [hFadeIn], a
	ld a, h
	ldh [hFadeIn + 1], a
IF DEF(FADE)
	or l
	call z, CutFadeOutHeld
ENDC
	scf
	jr .lift
.first
IF DEF(FADE)
	call FadeIn
ENDC
	and a
	ret
.lift
	push af
	ldh a, [hCutLift]
	ld l, a
	ldh a, [hCutLift + 1]
	ld h, a
	or l
	jr z, .none
	dec hl
	ld a, l
	ldh [hCutLift], a
	ld a, h
	ldh [hCutLift + 1], a
	or l
	jr nz, .none
	pop af
	ldh a, [hCutLiftAt]
	ld l, a
	ldh a, [hCutLiftAt + 1]
	ld h, a
	jp hl                   ; returns carry as it came
.none
	pop af
	ret

; A scene start (lifecycle.rs ▸ scene_start): no fade-in freeze, held
; fade out or lift outlives the scene it was for, as ldh-interp's
; start_scene drops its fade-in (review rv97 F3), and the palettes start
; as the identity (04 §7 ▸ The background's palette; Errata 87). A dies.
CutSceneStart:
	xor a
	ldh [hFadeIn], a
	ldh [hFadeIn + 1], a
	ldh [hFadeNext], a
	ldh [hFadeNext + 1], a
	ldh [hCutLift], a
	ldh [hCutLift + 1], a
	ldh [hCutBody], a       ; a cut armed in a goto's tick is dropped (rv155 F1)
IF DEF(FADE)
	ldh [hFadeWay], a
	ld a, $E4
	ldh [hPal], a
ENDC
	ret

IF DEF(FADE)
; Op::Fade out, N in hFadeNext: the fade out from the next tick, or, in
; the first tick of a scene a cut's `goto` faded in, held until the
; freeze after it ends, so the screen fades in, then out (rulings ▸
; Hundred-third round 2; Errata 86). A, HL die.
CutFadeOut:
	ldh a, [hFadeIn]
	ld l, a
	ldh a, [hFadeIn + 1]
	or l
	ret nz                  ; held: CutTick starts it
; A held fade out, if any, from the next tick. A, HL die.
CutFadeOutHeld:
	ldh a, [hFadeNext]
	ld l, a
	ldh a, [hFadeNext + 1]
	ld h, a
	or l
	ret z
	xor a
	ldh [hFadeNext], a
	ldh [hFadeNext + 1], a
	ld a, l
	ldh [hFadeN], a
	ld a, h
	ldh [hFadeN + 1], a
	ld a, FADE_OUT
	ldh [hFadeWay], a
	xor a
	ldh [hFadeSum], a
	ldh [hFadeSum + 1], a
	ldh [hFadeLevel], a
	ret
ENDC
