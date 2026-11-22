; 04 §7 ▸ `cut`: while the LCD is off there is no VBlank interrupt, so
; the timer paces the sound: TAC at 4,096 Hz with TMA = 188 overflows
; every 68 counts, 60.24 Hz. ldh-gb embeds this, and defines TIMER, only
; in a program with sound or a song and a write queue (the only one whose
; LCD goes off after start-up). VBlank step 1 starts the timer as it turns the LCD
; off, for a scene change's cut as for a `cut` statement; the next VBlank
; stops it, so the sound is stepped by one source at a time, and the
; frame after LCD-on, which has no VBlank until its end, is not left
; unstepped. The step is SoundStep, the latch's writes (sound.rs), which
; writes nothing the display-off path's own SoundStep calls have not, and
; in a program with a song the driver's tick (music.rs ▸ MusicTick), so a
; song keeps its time behind a cut. Two rules keep it from nesting
; in main code's: queue.asm ▸ FlushPublished turns interrupts off before
; its SoundStep and its OAM DMA (an interrupt during the DMA would run
; from ROM, which the DMA hides), and SoundPublish leaves them off with
; the LCD off until Publish turns them on, so a latch is never written
; between it and the tick's boundary (wTicks), where the oracle reads
; each tick's sound writes.

DEF rTIMA EQU $FF05
DEF rTMA EQU $FF06
DEF rTAC EQU $FF07
DEF TIMER_TMA EQU 188
DEF TAC_4096 EQU %100   ; enabled, 4,096 Hz
DEF IE_TIMER EQU 2      ; the timer's bit in IE and IF

SECTION "timer.asm:@LINE@:vector", ROM0[$0050]
	jp TimerSound

SECTION "timer.asm:@LINE@:code", ROM0
; The timer interrupt: one sound step. AF is saved; SoundStep uses A alone.
TimerSound:
	push af
IF DEF(SOUND)
	call SoundStep
ENDC
IF DEF(MUSIC)
	call MusicTick          ; the driver's tick, every register kept (music.rs)
ENDC
	pop af
	reti

; VBlank step 1, the LCD just turned off. A dies.
TimerStart:
	ld a, TIMER_TMA
	ldh [rTMA], a
	ldh [rTIMA], a
	ldh a, [rIF]
	res IE_TIMER, a
	ldh [rIF], a
	ldh a, [rIE]
	set IE_TIMER, a
	ldh [rIE], a
	ld a, TAC_4096
	ldh [rTAC], a
	ret

; The first VBlank after the LCD is on again. A dies.
TimerStop:
	xor a
	ldh [rTAC], a
	ldh a, [rIE]
	res IE_TIMER, a
	ldh [rIE], a
	ret
