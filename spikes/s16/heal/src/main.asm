; Spike S16: does rewriting wave RAM while the wave voice is idle heal the
; DMG's retrigger corruption without a click? (project/2026-11-14-spike-s16-wave-heal.md)
;
; Three parts run one after another with interrupts off, so every cycle is
; the same from run to run; render.py reads the results from WRAM and the
; WAV.
;   1. Sweep: for each n of 0..31 and d of 0..127, load the pattern, strike
;      the wave voice, wait 200 + n * COARSE + d M-cycles (COARSE about one
;      sample's time, so n walks the sample index and d the phase within
;      it), strike it again over itself, turn its DAC off and compare the
;      wave RAM with the pattern; a changed one is kept as a record. Three
;      times: period 1792 (a timer period of 256 APU cycles, even) and 1793
;      (255, odd) at full volume, and 1792 at volume 0 (NR32 = 0), the state
;      std.sequencer's stop leaves the voice in. Then 4,096 strikes in a row
;      over one sounding note at varied phases, and the bytes after.
;   2. Landing: a note ended by its length counter, the DAC left on; what
;      NR52 and NR30 read, and whether 16 bytes written then read back. Then
;      a sounding note stopped by a length of 1/256 s written over it: how
;      soon NR52 shows it idle.
;   3. Scene, for the WAV: a note struck, struck over at a corrupting phase
;      found in part 1, ended by its length; ten frames idle; the 16 bytes
;      rewritten (the heal) or the same writes sent to WRAM (the control,
;      HealFlag = 0, in equal time); ten frames; a second note struck from
;      idle; 30 frames; volume 0 (std.sequencer's stop); 20 frames; a
;      third note; 30 frames; a stop by a length of 1/256 s; 20 frames.
;   4. Stops (added 2026-11-14, leaf KVLqXe phase 2): 32 trials, each a note
;      struck from idle, sounded 8 frames plus 200 + k * COARSE M-cycles
;      (k = 0..31 walks the waveform's phase), then stopped. The stop
;      writes volume 0, then (StopFlag = 1, as built) NR31 $FF and NR34
;      length on without the start bit, or (StopFlag = 0, patched by
;      render.py) the same two bytes to WRAM in the same time: question
;      477 (a)'s stop against std.sequencer's volume-0 stop, at the same
;      phases to the cycle. After the stop NR52 is read 40 times, one read
;      every 461 M-cycles (17.6 ms in all, past a frame), into wStopReads;
;      then 8 frames for the high-pass to settle; then the next note, struck
;      with no DAC switch (from idle after the length stop, over the silent
;      voice after the volume-0 one), and 8 frames more. With MuteFlag = 1
;      (patched by render.py) that note is struck at volume 0 and given its
;      volume 200 M-cycles later, after its first sample; with 0 the same
;      volume is written before the strike and again then.
;   5. Idle load (added 2026-11-14, leaf KVLqXe phase 2, question 488): a
;      note struck from idle with Pattern loaded, stopped by the length
;      stop; once NR52 shows it idle, ten frames; then Other, a different
;      shape, written to wave RAM with the DAC left on (as built), or to
;      WRAM (LoadFlag = 0, the control), in the same time. With SwitchFlag
;      = 1 the load also turns the DAC off before the bytes and on after
;      them, as the sound step's load does today (question 466 (a)); with
;      0 those two writes go to WRAM. Then ten frames, the next note struck
;      from idle with no DAC switch, and ten frames more. Then Lengths: for
;      each length L in LengthsL, a note struck from idle with length L, and
;      the polls until NR52 shows it idle; and a note of length 40 (Floppy's)
;      given the length stop three frames in, its length already on.

DEF NR30 EQU $FF1A
DEF NR31 EQU $FF1B
DEF NR32 EQU $FF1C
DEF NR33 EQU $FF1D
DEF NR34 EQU $FF1E
DEF NR50 EQU $FF24
DEF NR51 EQU $FF25
DEF NR52 EQU $FF26
DEF LY EQU $FF44
DEF WAVE EQU $30                      ; $FF30-$FF3F, as ldh [c]'s c

DEF PERIOD_EVEN EQU 1792              ; timer period 2048 - 1792 = 256 APU cycles
DEF PERIOD_ODD EQU 1793               ; 255
DEF ROWS EQU 32                       ; n
DEF COLS EQU 128                      ; d
DEF COARSE_ARG EQU 104                ; DelayA's argument for one step of n
DEF RECS EQU 48                       ; records kept a sweep
DEF REC EQU 20                        ; n, d, mask (2), the 16 bytes

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "Flag", ROM0[$0150]
HealFlag:: db 1                       ; render.py patches it to 0 for the control
StopFlag:: db 1                       ; 1: part 4's stop adds the length stop; render.py patches 0
MuteFlag:: db 0                       ; 1: part 4's next note is struck at volume 0, raised after its first sample
LoadFlag:: db 1                       ; 1: part 5 loads Other into wave RAM; render.py patches 0 (to WRAM)
SwitchFlag:: db 0                     ; 1: part 5's load turns the DAC off and on round it; render.py patches 1

SECTION "Sled", ROM0[$1000]
Sled:
	ds 256, 0                         ; nop
SledEnd:
	ret

SECTION "Data", ROM0
Pattern::                             ; sixteen distinct bytes
	db $01, $23, $45, $67, $89, $AB, $CD, $EF, $FE, $DC, $BA, $98, $76, $54, $32, $10
Other::                               ; every bit of Pattern flipped
	db $FE, $DC, $BA, $98, $76, $54, $32, $10, $01, $23, $45, $67, $89, $AB, $CD, $EF
DEF NLENGTHS EQU 7
LengthsL::                            ; part 5's note lengths, in 256ths of a second
	db 1, 4, 40, 63, 64, 127, 200

SECTION "Vars", WRAM0[$C000]
wDone:: ds 1
wPart:: ds 1                          ; the part running: 1, 2, 3
wN:: ds 1                             ; the sweep's coarse delay
wD:: ds 1                             ; and fine
wI:: ds 1
wK:: ds 1
wMask:: ds 2
wSceneN:: ds 1                        ; the scene's corrupting phase, from the even sweep
wSceneD:: ds 1
wSceneSet:: ds 1                      ; 1 once a hit of several bytes was chosen
wRecN:: ds 1                          ; records written this sweep
wHits0:: ds 2                         ; hits in the even sweep (all, kept or not)
wHits1:: ds 2
wHits2:: ds 2
wVol:: ds 1                           ; the sweep's NR32
wRec0:: ds RECS * REC
wRec1:: ds RECS * REC
wRec2:: ds RECS * REC
wCumMask:: ds 2
wCum:: ds 16                          ; wave RAM after 4,096 strikes in a row
wL52a:: ds 1                          ; NR52 just after the length note's start
wL52b:: ds 1                          ; NR52 once bit 2 cleared
wL30b:: ds 1                          ; NR30 then
wPoll:: ds 2                          ; poll iterations until bit 2 cleared (0 = timed out)
wBefore:: ds 16                       ; wave RAM when idle, before the write
wAfter:: ds 16                        ; after writing Other
wL52c:: ds 1                          ; NR52 after the writes
wL30c:: ds 1
wS52a:: ds 1                          ; NR52 with a note sounding, no length
wSPoll:: ds 2                         ; polls (14 M-cycles each) until it went idle after length 1
wS52b:: ds 1
wS30b:: ds 1
wSceneCorrupt:: ds 16                 ; wave RAM in the scene, idle, before the heal
wSceneHealed:: ds 16                  ; after the heal (or the control's nothing)
wRest52:: ds 1                        ; NR52 after a volume-0 stop of a sounding note
wDummy:: ds 16                        ; the control's writes
	ASSERT LOW(wDummy) < $F0              ; part 4 steps l through it with inc l
wTrial:: ds 1                         ; part 4's trial, k
wDummy2:: ds 1                        ; part 5's DAC writes when SwitchFlag is 0
wILPoll:: ds 2                        ; part 5: polls until the length stop idled the voice
wIL52a:: ds 1                         ; NR52 and NR30 once idle, before the load
wIL30a:: ds 1
wILRam:: ds 16                        ; wave RAM after the load
wIL52b:: ds 1                         ; NR52 and NR30 after the load
wIL30b:: ds 1
wLenPolls:: ds 2 * 9                  ; Lengths: polls until idle, each L, L = 1 with the length on, Floppy's stop

DEF TRIALS EQU 32
DEF READS EQU 40
SECTION "Reads", WRAMX[$D000]
wStopReads:: ds TRIALS * READS        ; NR52 after each stop, READS a trial

SECTION "Main", ROM0

Start:
	di
	ld sp, $DFFF
	ld hl, $C000
	ld bc, $1000
.clear
	xor a
	ld [hl+], a
	dec bc
	ld a, b
	or c
	jr nz, .clear
	ld a, $20
	ld [wVol], a

	ld a, $80
	ldh [NR52], a
	ld a, $77
	ldh [NR50], a
	ld a, $44                         ; the wave voice to both sides
	ldh [NR51], a

	ld a, 1
	ld [wPart], a
	ld b, $80 | HIGH(PERIOD_EVEN)
	ld c, LOW(PERIOD_EVEN)
	ld de, wRec0
	ld hl, wHits0
	call Sweep
	ld b, $80 | HIGH(PERIOD_ODD)
	ld c, LOW(PERIOD_ODD)
	ld de, wRec1
	ld hl, wHits1
	call Sweep
	xor a                             ; again at volume 0: a std.sequencer rest
	ld [wVol], a
	ld b, $80 | HIGH(PERIOD_EVEN)
	ld c, LOW(PERIOD_EVEN)
	ld de, wRec2
	ld hl, wHits2
	call Sweep
	call Cumulative

	ld a, 2
	ld [wPart], a
	call Landing

	ld a, 3
	ld [wPart], a
	call Scene

	ld a, 4
	ld [wPart], a
	call Stops

	ld a, 5
	ld [wPart], a
	call IdleLoad
	call Lengths

	ld a, 1
	ld [wDone], a
.idle
	jr .idle

; Turns the DAC off (the voice stops), loads Pattern, turns the DAC on.
; Keeps bc, de, hl.
LoadP:
	xor a
	ldh [NR30], a
	push hl
	push bc
	ld hl, Pattern
	ld c, WAVE
.l
	ld a, [hl+]
	ldh [c], a
	inc c
	ld a, c
	cp WAVE + 16
	jr nz, .l
	ld a, $80
	ldh [NR30], a
	pop bc
	pop hl
	ret

; Burns a + a constant M-cycles (a = 0..255) by jumping into a NOP sled.
; Clobbers a, e, hl.
DelayA:
	ld e, a
	xor a
	sub e
	ld l, a
	ld h, HIGH(SledEnd)
	jr z, .go                         ; 3 taken; 2 + 1 not
	dec h
.go
	jp hl

; Waits 200 + [wN] * COARSE + [wD] M-cycles, plus a constant. Keeps bc, de, hl.
Wait:
	push bc
	push de
	push hl
	ld c, 50
.w
	dec c
	jr nz, .w
	ld a, [wN]
	ld [wK], a
.coarse
	ld a, [wK]
	and a
	jr z, .fine
	dec a
	ld [wK], a
	ld a, COARSE_ARG
	call DelayA
	jr .coarse
.fine
	ld a, [wD]
	call DelayA
	pop hl
	pop de
	pop bc
	ret

; b = NR34 strike byte, c = NR33, de = the records, hl = the 2-byte hit count.
Sweep:
	xor a
	ld [wRecN], a
	ld [wN], a
.row
	xor a
	ld [wD], a
.loop
	call LoadP
	ld a, [wVol]
	ldh [NR32], a
	ld a, c
	ldh [NR33], a
	ld a, b
	ldh [NR34], a                     ; struck
	call Wait
	ld a, b
	ldh [NR34], a                     ; struck over itself
	push bc
	ld c, 50                          ; let it sound a little
.w
	dec c
	jr nz, .w
	pop bc
	xor a
	ldh [NR30], a                     ; stop: DAC off, nothing struck
	call MaskChanged                  ; a = nonzero if any changed
	and a
	call nz, Hit
	ld a, [wD]
	inc a
	ld [wD], a
	cp COLS
	jr nz, .loop
	ld a, [wN]
	inc a
	ld [wN], a
	cp ROWS
	jr nz, .row
	ret

; A changed wave RAM: counts it at [hl], keeps a record at de while there
; is room, and in the even sweep picks the scene's phase. Keeps b, c, hl;
; de advances by a record.
Hit:
	inc [hl]
	jr nz, .counted
	inc hl
	inc [hl]
	dec hl
.counted
	push hl
	ld a, b
	cp $80 | HIGH(PERIOD_EVEN)
	jr nz, .record
	ld a, c
	cp LOW(PERIOD_EVEN)
	jr nz, .record
	ld a, [wSceneSet]
	and a
	jr nz, .record
	; several bytes changed: mask hi nonzero, or lo with more than one bit
	ld a, [wMask + 1]
	and a
	jr nz, .several
	ld a, [wMask]
	ld l, a
	dec a
	and l
	jr z, .one
.several
	ld a, 1
	ld [wSceneSet], a
.one
	ld a, [wN]                        ; the latest hit, until a several-byte one is fixed
	ld [wSceneN], a
	ld a, [wD]
	ld [wSceneD], a
.record
	ld a, [wRecN]
	cp RECS
	jr nc, .full
	inc a
	ld [wRecN], a
	ld a, [wN]
	ld [de], a
	inc de
	ld a, [wD]
	ld [de], a
	inc de
	ld a, [wMask]
	ld [de], a
	inc de
	ld a, [wMask + 1]
	ld [de], a
	inc de
	push bc
	ld hl, $FF30
	call Copy16
	pop bc
.full
	pop hl
	ret

; wMask = the mask of wave RAM bytes that differ from Pattern (bit i =
; byte i); a = its two bytes or'ed. Keeps bc, de, hl.
MaskChanged:
	push bc
	push de
	push hl
	ld hl, $FF30
	ld de, Pattern
	ld bc, 0
	ld a, 16
	ld [wI], a
.l
	ld a, [de]
	inc de
	cp [hl]
	inc hl
	jr z, .eq
	scf
	jr .sh
.eq
	and a
.sh
	rr b
	rr c
	ld a, [wI]
	dec a
	ld [wI], a
	jr nz, .l
	ld a, c
	ld [wMask], a
	ld a, b
	ld [wMask + 1], a
	or c
	pop hl
	pop de
	pop bc
	ret

; 4,096 strikes in a row over one sounding note at period 1792, each a
; Wait after the last, n and d walked as in Sweep (each wait is the loop's
; few M-cycles longer than Sweep's); then the DAC off and the bytes recorded.
Cumulative:
	call LoadP
	ld a, $20
	ldh [NR32], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld b, $80 | HIGH(PERIOD_EVEN)
	ld a, b
	ldh [NR34], a
	xor a
	ld [wN], a
	ld [wD], a
.row
	xor a
	ld [wD], a
.l
	call Wait
	ld a, b
	ldh [NR34], a
	ld a, [wD]
	inc a
	ld [wD], a
	cp COLS
	jr nz, .l
	ld a, [wN]
	inc a
	ld [wN], a
	cp ROWS
	jr nz, .row
	xor a
	ldh [NR30], a
	call MaskChanged
	ld a, [wMask]
	ld [wCumMask], a
	ld a, [wMask + 1]
	ld [wCumMask + 1], a
	ld hl, $FF30
	ld de, wCum
	call Copy16
	ret

; Copies 16 bytes from hl to de. Clobbers b.
Copy16:
	ld b, 16
.l
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .l
	ret

; Copies 16 bytes from hl to the wave RAM. Clobbers c.
ToWave:
	ld c, WAVE
.l
	ld a, [hl+]
	ldh [c], a
	inc c
	ld a, c
	cp WAVE + 16
	jr nz, .l
	ret

; Spins until NR52 bit 2 (the wave voice on) clears; bc = iterations, 0 if
; it never did in 65,536.
WaitWaveOff:
	ld bc, 0
.p
	inc bc
	ldh a, [NR52]
	and 4
	ret z
	ld a, b
	or c
	jr nz, .p
	ret

; Waits until LY reaches 144 a times. Clobbers d.
WaitFrames:
	ld d, a
.f
	ldh a, [LY]
	cp 144
	jr nz, .f
.g
	ldh a, [LY]
	cp 144
	jr z, .g
	dec d
	jr nz, .f
	ret

Landing:
	call LoadP
	ld a, $20
	ldh [NR32], a
	ld a, $FC                         ; length 4: 4/256 s
	ldh [NR31], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld a, $C0 | HIGH(PERIOD_EVEN)     ; strike, length on
	ldh [NR34], a
	ldh a, [NR52]
	ld [wL52a], a
	call WaitWaveOff
	ld a, c
	ld [wPoll], a
	ld a, b
	ld [wPoll + 1], a
	ldh a, [NR52]
	ld [wL52b], a
	ldh a, [NR30]
	ld [wL30b], a
	ld hl, $FF30
	ld de, wBefore
	call Copy16
	ld hl, Other
	call ToWave
	ld hl, $FF30
	ld de, wAfter
	call Copy16
	ldh a, [NR52]
	ld [wL52c], a
	ldh a, [NR30]
	ld [wL30c], a
	; a stop by length: a sounding note with no length given one of 1/256 s
	call LoadP
	ld a, $20
	ldh [NR32], a
	xor a
	ldh [NR31], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld a, $80 | HIGH(PERIOD_EVEN)     ; strike, length off
	ldh [NR34], a
	ld a, 3
	call WaitFrames
	ldh a, [NR52]
	ld [wS52a], a
	ld a, $FF                         ; length 1
	ldh [NR31], a
	ld a, $40 | HIGH(PERIOD_EVEN)     ; length on, no strike
	ldh [NR34], a
	call WaitWaveOff
	ld a, c
	ld [wSPoll], a
	ld a, b
	ld [wSPoll + 1], a
	ldh a, [NR52]
	ld [wS52b], a
	ldh a, [NR30]
	ld [wS30b], a
	ret

Scene:
	ld a, 10
	call WaitFrames
	call LoadP
	ld a, $20
	ldh [NR32], a
	xor a
	ldh [NR31], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld a, [wSceneN]                   ; struck, and struck over where the sweep saw damage
	ld [wN], a
	ld a, [wSceneD]
	ld [wD], a
	ld b, $80 | HIGH(PERIOD_EVEN)
	ld a, b                           ; the same instructions as Sweep's, so the same phase
	ldh [NR34], a
	call Wait
	ld a, b
	ldh [NR34], a
	ld a, 20
	call WaitFrames
	ld a, $F8                         ; end it by its length: 8/256 s
	ldh [NR31], a
	ld a, $40 | HIGH(PERIOD_EVEN)     ; length on, no strike
	ldh [NR34], a
	call WaitWaveOff
	ld hl, $FF30
	ld de, wSceneCorrupt
	call Copy16
	ld a, 10
	call WaitFrames
	; the heal, or the same writes into WRAM in the same time
	ld hl, $FF30
	ld a, [HealFlag]
	and a
	jr nz, .heal                      ; 3 + 1 + 1
	ld hl, wDummy                     ; 2 + 3
	jr .go
.heal
	nop
	nop
	jr .go
.go
	ld de, Pattern
	ld b, 16
.copy
	ld a, [de]
	inc de
	ld [hl+], a
	dec b
	jr nz, .copy
	ld hl, $FF30
	ld de, wSceneHealed
	call Copy16
	ld a, 10
	call WaitFrames
	ld a, $80 | HIGH(PERIOD_EVEN)     ; a second note, struck from idle
	ldh [NR34], a
	ld a, 30
	call WaitFrames
	xor a                             ; std.sequencer's stop: volume 0
	ldh [NR32], a
	ldh a, [NR52]
	ld [wRest52], a
	ld a, 20
	call WaitFrames
	ld a, $20                         ; a third note, struck over the silent one
	ldh [NR32], a
	ld a, $80 | HIGH(PERIOD_EVEN)
	ldh [NR34], a
	ld a, 30
	call WaitFrames
	ld a, $FF                         ; stopped by a length of 1/256 s instead
	ldh [NR31], a
	ld a, $40 | HIGH(PERIOD_EVEN)
	ldh [NR34], a
	ld a, 20
	call WaitFrames
	ret

; Part 4: TRIALS notes, each stopped at its own phase by volume 0, with or
; without the length stop (StopFlag), then NR52 read READS times. Both
; versions run the same instructions for the same time.
Stops:
	xor a
	ld [wTrial], a
	ld [wD], a
	ld de, wStopReads
.trial
	push de
	call LoadP                        ; DAC off and on: the voice idle, the pattern loaded
	ld a, $20
	ldh [NR32], a
	xor a
	ldh [NR31], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld a, $80 | HIGH(PERIOD_EVEN)     ; struck from idle, length off
	ldh [NR34], a
	ld a, 8
	call WaitFrames
	ld a, [wTrial]
	ld [wN], a
	call Wait                         ; 200 + k * COARSE M-cycles: the stop's phase
	ld hl, NR31
	ld a, [StopFlag]
	and a
	jr nz, .length                    ; 3 + 1 + 1
	ld hl, wDummy                     ; 2 + 3
	jr .stop
.length
	nop
	nop
	jr .stop
.stop
	xor a                             ; std.sequencer's stop: volume 0
	ldh [NR32], a
	ld a, $FF                         ; then length 1: NR31 $FF
	ld [hl], a
	inc l
	inc l
	inc l
	ld a, $40 | HIGH(PERIOD_EVEN)     ; and NR34, length on, no start bit
	ld [hl], a
	pop hl                            ; the trial's reads
	ld b, READS
.read
	ldh a, [NR52]
	ld [hl+], a
	push hl
	ld a, 200
	call DelayA
	ld a, 200
	call DelayA
	pop hl
	dec b
	jr nz, .read
	ld d, h
	ld e, l
	push de
	ld a, 8
	call WaitFrames
	ld a, [MuteFlag]                  ; the next note, struck with no DAC switch: from idle
	and a                             ; after the length stop, over the silent voice after
	ld a, $20                         ; the volume-0 one
	jr z, .vol                        ; 3, or 2 + 1
	xor a                             ; MuteFlag 1: struck at volume 0
.vol
	ldh [NR32], a
	ld a, $80 | HIGH(PERIOD_EVEN)
	ldh [NR34], a
	ld a, 200                         ; past the first sample (128 M-cycles at this period)
	call DelayA
	ld a, $20                         ; the volume (unchanged with MuteFlag 0)
	ldh [NR32], a
	ld a, 8
	call WaitFrames
	pop de
	ld a, [wTrial]
	inc a
	ld [wTrial], a
	cp TRIALS
	jp nz, .trial
	ret

; Part 5: a shape loaded while the voice is idle, its DAC on (LoadFlag 1),
; against the same writes sent to WRAM (LoadFlag 0), and against the load
; with the DAC turned off and on round it (SwitchFlag 1). Every version
; runs the same instructions for the same time.
IdleLoad:
	call LoadP                        ; DAC off and on: the voice idle, Pattern loaded
	ld a, $20
	ldh [NR32], a
	xor a
	ldh [NR31], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld a, $80 | HIGH(PERIOD_EVEN)     ; struck from idle, length off
	ldh [NR34], a
	ld a, 8
	call WaitFrames
	xor a                             ; the length stop: volume 0,
	ldh [NR32], a
	ld a, $FF                         ; NR31 $FF,
	ldh [NR31], a
	ld a, $40 | HIGH(PERIOD_EVEN)     ; NR34 length on, no start bit
	ldh [NR34], a
	call WaitWaveOff
	ld a, c
	ld [wILPoll], a
	ld a, b
	ld [wILPoll + 1], a
	ldh a, [NR52]
	ld [wIL52a], a
	ldh a, [NR30]
	ld [wIL30a], a
	ld a, 10
	call WaitFrames
	ld hl, $FF30                      ; where the samples go
	ld a, [LoadFlag]
	and a
	jr nz, .ram                       ; 3 + 1 + 1
	ld hl, wDummy                     ; 2 + 3
	jr .dac
.ram
	nop
	nop
	jr .dac
.dac
	ld bc, NR30                       ; where the DAC writes go
	ld a, [SwitchFlag]
	and a
	jr nz, .switch                    ; 3 + 1 + 1
	ld bc, wDummy2                    ; 2 + 3
	jr .load
.switch
	nop
	nop
	jr .load
.load
	xor a                             ; the DAC off (or a WRAM byte)
	ld [bc], a
	ld de, Other
	ld a, 16
	ld [wI], a
.copy
	ld a, [de]
	inc de
	ld [hl+], a
	ld a, [wI]
	dec a
	ld [wI], a
	jr nz, .copy
	ld a, $80                         ; the DAC on (or a WRAM byte)
	ld [bc], a
	ld hl, $FF30
	ld de, wILRam
	call Copy16
	ldh a, [NR52]
	ld [wIL52b], a
	ldh a, [NR30]
	ld [wIL30b], a
	ld a, 10
	call WaitFrames
	ld a, $20                         ; the next note, struck from idle, no DAC switch
	ldh [NR32], a
	ld a, $80 | HIGH(PERIOD_EVEN)
	ldh [NR34], a
	ld a, 10
	call WaitFrames
	ret

; Polls until each note of LengthsL, struck from idle with its length,
; goes idle; then a length-40 note given the length stop over its own
; length. bc counts polls of 14 M-cycles (WaitWaveOff), into wLenPolls.
Lengths:
	ld hl, LengthsL
	ld de, wLenPolls
	ld a, NLENGTHS
	ld [wK], a
.l
	call LoadP
	ld a, $20
	ldh [NR32], a
	xor a
	sub [hl]                          ; NR31 = 256 - L
	inc hl
	ldh [NR31], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld a, $C0 | HIGH(PERIOD_EVEN)     ; struck, length on
	ldh [NR34], a
	call WaitWaveOff
	ld a, c
	ld [de], a
	inc de
	ld a, b
	ld [de], a
	inc de
	ld a, [wK]
	dec a
	ld [wK], a
	jr nz, .l
	call LoadP                        ; L = 1 again, the length already on: no length glitch
	ld a, $40 | HIGH(PERIOD_EVEN)     ; the length on, idle, no strike
	ldh [NR34], a
	ld a, $20
	ldh [NR32], a
	ld a, $FF
	ldh [NR31], a
	ld a, $C0 | HIGH(PERIOD_EVEN)
	ldh [NR34], a
	call WaitWaveOff
	ld a, c
	ld [de], a
	inc de
	ld a, b
	ld [de], a
	inc de
	call LoadP                        ; Floppy's: length 40, stopped three frames in
	ld a, $20
	ldh [NR32], a
	ld a, 256 - 40
	ldh [NR31], a
	ld a, LOW(PERIOD_EVEN)
	ldh [NR33], a
	ld a, $C0 | HIGH(PERIOD_EVEN)
	ldh [NR34], a
	push de
	ld a, 3
	call WaitFrames
	pop de
	xor a
	ldh [NR32], a
	ld a, $FF
	ldh [NR31], a
	ld a, $40 | HIGH(PERIOD_EVEN)     ; length on already: not newly enabled
	ldh [NR34], a
	call WaitWaveOff
	ld a, c
	ld [de], a
	inc de
	ld a, b
	ld [de], a
	ret
