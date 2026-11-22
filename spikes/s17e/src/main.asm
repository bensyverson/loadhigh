; S17e step 1 (from S17d's probe): which byte does a landed write replace, and where
; does the window recur? x is patchable (RunX, 1792 = 8,192 Hz: 512 T a sample).
;
; S17d: how wide is the DMG's wave RAM write window?
;
; One static 32-sample tone on the wave voice (no reloads, so the only artifact
; in a recording is the probe's write), and optionally a CPU loop that writes $FF
; to wave RAM byte 0 once a block while the voice plays. On a DMG a write while
; the channel is on lands only in a short window around the channel's own fetch
; of a byte, else it is ignored; the question is how short. A write that lands
; changes a byte of the table for good, so it reads as a 2-sample spike every
; block: a buzz at the block rate (scripts/wav_probe.py buzz_db at 257 Hz).
;
; The block is 32 samples of 512 T (x = 1792, the production rate): 16,384 T,
; 256.0 Hz. (S17d used x = 1793, 510 T a sample, to reach both APU-cycle phases.)
;
; Set the run with `gbcli run --patch` (or by patching the ROM at the symbol):
;   RunMarker 1  byte 0 of the table is $FF from the start: what a landed write
;                sounds like, the control for "I heard nothing"
;   RunProbe  1  run the writer
;   RunStep   0  the writer's period is exactly the block, 16,320 T: its phase
;                against the channel is fixed by RunDelay
;   RunStep   1  the period is 16,324 T: the phase slips 4 T a block, so one
;                recording visits every phase (the sweep)
;   RunDelay  16 T a unit, from the trigger to the first write
;   RunFine   4 T a unit, added to RunDelay's delay (0..255: one sample's
;             510 T has both of the CPU's APU-cycle phases within 1,020 T)
;
; The loop is CPU-only with interrupts off, so its timing is exact: 16,384 T
; (see the sum beside it) and gbcli's measure confirms it.

DEF rNR50 EQU $FF24
DEF rNR51 EQU $FF25
DEF rNR52 EQU $FF26
DEF rNR30 EQU $FF1A
DEF rNR32 EQU $FF1C
DEF rNR33 EQU $FF1D
DEF rNR34 EQU $FF1E

DEF PAYLOAD EQU 16             ; bytes of header before the packed levels
DEF BLOCK EQU 16               ; packed bytes in wave RAM (32 samples)
DEF WAIT EQU 583               ; the delay loop's count: see Block's sum

SECTION "Restart vectors", ROM0[$0000]
    ds $40, $FF

SECTION "Header", ROM0[$0100]
    nop
    jp Start
    ds $0150 - @, 0

SECTION "Samples", ROM0
ToneFile:
    INCBIN "tone8k.bin"

SECTION "Config", ROM0
RunMarker::
    db 0
RunProbe::
    db 0
RunStep::
    db 0
RunDelay::
    db 0
RunFine::
    db 0
RunX::
    dw 1792                    ; the frequency register's 11 bits

SECTION "Start", ROM0
Start:
    di
    ld a, $80
    ldh [rNR52], a             ; APU on; the boot ROM may have left it off
    ld a, $77
    ldh [rNR50], a
    ld a, $FF
    ldh [rNR51], a
    ld a, $20
    ldh [rNR32], a             ; wave volume 100%
    ld hl, ToneFile + PAYLOAD
    ld c, $30
    REPT BLOCK
        ld a, [hl+]
        ldh [c], a
        inc c
    ENDR
    ld a, [RunMarker]
    or a
    jr z, .plain
    ld a, $FF
    ldh [$FF30], a             ; the marker: byte 0 already as a landed write leaves it
.plain:
    ld a, $80
    ldh [rNR30], a
    ld a, [RunX]
    ldh [rNR33], a             ; x: (2048 - x) * 2 T a sample
    ld a, [RunX + 1]
    or $80
    ldh [rNR34], a             ; trigger
    ld a, [RunProbe]
    or a
    jr nz, Probe
Hold:
    jr Hold

; The writer. Its first write comes RunDelay * 16 T (and a constant) after the
; trigger; each pass of Block is exactly 16,384 T (RunStep 0) or 16,388 T (1):
;   ld [hl], e            8
;   ld a, [RunStep]      16
;   or a                  4
;   jr z                 12 taken (step 0), 8 + two nops 8 = 16 (step 1)
;   ld bc, WAIT          12
;   the count loop       28 a pass, the last one 24 (dec bc 8, ld 4, or 4, jr 12):
;                        28 * 583 - 4 = 16,320
;   jr Block             12
;   total                16,384
Probe:
    ld a, [RunDelay]
    ld b, a
    or a
    jr z, .go
.wait:
    dec b
    jr nz, .wait               ; 16 T a unit
.go:
    ld a, [RunFine]
    ld c, a
    ld a, LOW(SledEnd)
    sub c
    ld l, a
    ld a, HIGH(SledEnd)
    sbc 0
    ld h, a
    jp hl                      ; into the sled RunFine nops from its end
Sled:
    REPT 255
        nop
    ENDR
SledEnd:
    ld hl, $FF30
    ld e, $FF
Block:
    ld [hl], e                 ; the probe write, to byte 0
    ld a, [RunStep]
    or a
    jr z, .period
    nop
    nop
.period:
    ld bc, WAIT
.count:
    dec bc
    ld a, b
    or c
    jr nz, .count
    jr Block
