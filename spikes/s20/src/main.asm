; S20: a sample arena in battery-backed cart SRAM, streamed through the wave
; voice, survived by a power-cycle, and validated against an interrupted write.
;
; This extends S17's reload loop (spikes/s17/src/main.asm). The wave voice
; holds 32 samples (16 bytes); a timer interrupt every 32 samples turns the
; DAC off, writes the next 16 bytes, turns it on and retriggers. S17 read
; those bytes from ROM. Here they come from an SRAM arena, so the extra costs
; are the MBC5 RAM enable, the bank register and a bank-boundary check.
;
; The arena (linear offsets within the 32 KB of SRAM):
;   $0000-$1FFF  bank 0, left to the save game's slots (the design puts them
;                in the first bank); the arena never writes it
;   $2000-$7DFF  sample slots, packed from $2000 up, 16-byte aligned
;   $7E00-$7FFF  the directory: 16-byte header, then 8 bytes a slot (62 slots)
;
; Directory header: "S20A", version 1, count, next_free (u16), free (u16), zeroes.
; Entry: offset (u16, linear), length (u16), patch hash (u16), checksum (u16).
; An entry's checksum is 0 while it is being written and after it is deleted,
; so a torn bake or a flipped payload byte is invalid and is dropped (and its
; space compacted) on the next boot. Ids are positions and never renumber: a
; deletion leaves a hole, so a pattern that names a deleted slot falls back
; instead of silently playing a later slot that moved into its number.
;
; Config bytes, patched by `gbcli run --patch` (their addresses are in the
; .sym, so the same bytes make a patched ROM run the same way on a DMG):
;   RunMode      0 idle, 1 bake both slots, 2 stream SRAM, 3 stream ROM,
;                4 bake slot 0 then a torn slot 1, 5 delete slot 0 and play
;                the pattern's slot (fallback), 6 request a bake of free+1
;   RunMethod    0 ROM copy, 1 SRAM enabled once, 2 SRAM re-enabled per
;                reload, 3 SRAM with the bank register written per reload
;   RunSample    the slot to stream (0 bass, 1 chord)
;   RunCut       0 none, 1 hard, 2 an NR32=0 block before the retrigger
;   RunCutSlot   the slot the cut goes to (0 bass)
;   RunCutBlock  the block the cut happens after (0.98 s at 250)
;   RunSong      1 starts the WRAM pattern's pulse and noise melody

DEF rNR10 EQU $FF10
DEF rNR12 EQU $FF12
DEF rNR13 EQU $FF13
DEF rNR14 EQU $FF14
DEF rNR30 EQU $FF1A
DEF rNR31 EQU $FF1B
DEF rNR32 EQU $FF1C
DEF rNR33 EQU $FF1D
DEF rNR34 EQU $FF1E
DEF rNR42 EQU $FF21
DEF rNR43 EQU $FF22
DEF rNR44 EQU $FF23
DEF rNR50 EQU $FF24
DEF rNR51 EQU $FF25
DEF rNR52 EQU $FF26
DEF rTIMA EQU $FF05
DEF rTMA  EQU $FF06
DEF rTAC  EQU $FF07
DEF rIF   EQU $FF0F
DEF rIE   EQU $FFFF

DEF INT_TIMER EQU $50

DEF SRAM_EN   EQU $0000
DEF SRAM_BANK EQU $4000
DEF ARENA_START EQU $2000
DEF ARENA_HI  EQU ARENA_START >> 8
DEF ARENA_LO  EQU ARENA_START & $FF
DEF DIR_LINEAR EQU $7E00
DEF DIR_ENTRIES EQU DIR_LINEAR + 16
DEF DIR_HI    EQU DIR_LINEAR >> 8
DEF DIR_LO    EQU DIR_LINEAR & $FF
DEF ARENA_CAPACITY EQU DIR_LINEAR - ARENA_START
DEF MAX_SLOTS EQU 62

DEF MAGIC0 EQU $53              ; "S20A"
DEF MAGIC1 EQU $32
DEF MAGIC2 EQU $30
DEF MAGIC3 EQU $41
DEF DIR_VERSION EQU 1

DEF PAYLOAD EQU 16              ; bytes of packed header before the levels
DEF BLOCK EQU 16                ; packed bytes a reload writes (32 samples)

INCLUDE "arena.inc"

SECTION "Restart vectors", ROM0[$0000]
    ds $40, $FF

SECTION "VBlank vector", ROM0[$0040]
    jp VBlankISR

SECTION "Timer vector", ROM0[INT_TIMER]
    jp TimerISR

SECTION "Header", ROM0[$0100]
    nop
    jp Start
    ds $0147 - @, 0
    db $1B                      ; MBC5 + RAM + BATTERY
    ds $0149 - @, 0
    db $03                      ; 32 KB SRAM: four 8 KB banks
    ds $0150 - @, 0

; ---------------------------------------------------------------------------
; The samples, in ROMX bank 1, where the ROM stream's copy and the bake read
; them. A 32 KB ROM has only bank 1 there, and MBC5 maps it at $4000-$7FFF by
; default, so plain addresses reach them.

SECTION "SampleData", ROMX, BANK[1]
BassFile:
    INCBIN "bass.bin"
ChordFile:
    INCBIN "chord.bin"

; ---------------------------------------------------------------------------
; The run's selection, in ROM so a patched ROM runs as `--patch` runs it here.

SECTION "Config", ROM0
RunMode::     db 0
RunMethod::   db 1
RunSample::   db 1
RunCut::      db 0
RunCutSlot::  db 0
RunCutBlock:: db 0
RunSong::     db 1

; ---------------------------------------------------------------------------
; The status block the harness reads. Its first 20 bytes are a fixed report.

SECTION "Status", WRAM0[$C000]
wStatus::    ds 1               ; $52 = the scenario reached the main loop
wDirOk::     ds 1               ; 1 = the directory's magic and version were accepted
wFresh::     ds 1               ; 1 = the arena was formatted this boot
wBCount::    ds 1               ; entries in use (trailing invalid ones trimmed)
wBValid::    ds 1               ; entries that validated this boot
wBDropped::  ds 1               ; entries discarded this boot
wPlayed::    ds 1               ; the slot the note played ($FF none)
wFallback::  ds 1               ; 1 = the named slot was missing
wRefused::   ds 1               ; 1 = a bake was refused
wFree::      ds 2               ; free bytes in the arena
wNext::      ds 2               ; next free linear offset
wEntryOff::  ds 2               ; the played slot's offset
wEntryLen::  ds 2               ; the played slot's length
wEntryHash:: ds 2
wEntrySum::  ds 2

; ---------------------------------------------------------------------------
; The rest of the state.

wMode:       ds 1
wMethod:     ds 1
wSongOn:     ds 1
wPlayReq:    ds 1
wEditSlot:   ds 1
wFlag:       ds 1

wEoff:       ds 2
wElen:       ds 2
wEhash:      ds 2
wEsum:       ds 2

wHdr:        ds 16

wBakeSrc:    ds 2
wBakeLen:    ds 2
wBakeHash:   ds 2
wSrc:        ds 2
wDest:       ds 2
wRem:        ds 2
wCur:        ds 2
wWrite:      ds 2
wByte:       ds 1
wSum:        ds 2

wPos:        ds 2
wPtr:        ds 2
wLoopStart:  ds 2
wLoopEnd:    ds 2
wWin:        ds 2
wLeft:       ds 2
wSrcBank:    ds 1
wNR33:       ds 1
wNR34:       ds 1
wTma:        ds 1
wTac:        ds 1
wCutLeft:    ds 1
wCutMode:    ds 1
wCutSlot:    ds 1
wCutRestore: ds 1
wVB:         ds 1
wSongPos:    ds 1
wSongPulse:  ds 16
wSongNoise:  ds 16

; ---------------------------------------------------------------------------
; The pattern, copied to WRAM at boot: the song never needs the SRAM window.

SECTION "Song", ROM0
SongPulseRom:
    db $06, $39, $59, $83, $59, $39, $21, $06
    db $39, $59, $83, $59, $39, $21, $06, $06
SongNoiseRom:
    db $55, $00, $66, $00, $44, $00, $55, $00
    db $66, $00, $44, $00, $55, $00, $33, $00

SECTION "Start", ROM0

; HL is a SRAM linear offset in; out comes the window address, with MBC5 RAM
; enabled and the bank selected. Bank = bits 15-13; window = $A000 + the low 13.
SramAddr:
    ld a, $0A
    ld [SRAM_EN], a
    ld a, h
    rrca
    rrca
    rrca
    rrca
    rrca
    and $07
    ld [SRAM_BANK], a
    ld a, h
    and $1F
    or $A0
    ld h, a
    ret

; The SRAM state for a stream starting at HL: bank, window, and bytes to the
; end of that 8 KB bank.
SramSeek:
    ld a, $0A
    ld [SRAM_EN], a
    ld a, h
    rrca
    rrca
    rrca
    rrca
    rrca
    and $07
    ld [wSrcBank], a
    ld [SRAM_BANK], a
    ld a, h
    and $1F
    or $A0
    ld [wWin + 1], a
    ld a, l
    ld [wWin], a
    ld [wLeft], a
    ld a, h
    and $1F
    ld [wLeft + 1], a
    xor a
    ld hl, wLeft
    sub [hl]
    ld [hl+], a
    ld a, $20
    sbc a, [hl]
    ld [hl], a
    ret

; A = slot id -> HL = the linear address of its 8-byte directory entry.
DirEntryAddr:
    ld l, a
    ld h, 0
    add hl, hl
    add hl, hl
    add hl, hl
    ld de, DIR_ENTRIES
    add hl, de
    ret

; A = slot id -> wEoff, wElen, wEhash, wEsum from its directory entry.
ReadEntry:
    call DirEntryAddr
    call SramAddr
    ld a, [hl+]
    ld [wEoff], a
    ld a, [hl+]
    ld [wEoff + 1], a
    ld a, [hl+]
    ld [wElen], a
    ld a, [hl+]
    ld [wElen + 1], a
    ld a, [hl+]
    ld [wEhash], a
    ld a, [hl+]
    ld [wEhash + 1], a
    ld a, [hl+]
    ld [wEsum], a
    ld a, [hl+]
    ld [wEsum + 1], a
    ret

; A = slot id; writes wEoff..wEsum to its directory entry.
WriteEntry:
    call DirEntryAddr
    call SramAddr
    ld a, [wEoff]
    ld [hl+], a
    ld a, [wEoff + 1]
    ld [hl+], a
    ld a, [wElen]
    ld [hl+], a
    ld a, [wElen + 1]
    ld [hl+], a
    ld a, [wEhash]
    ld [hl+], a
    ld a, [wEhash + 1]
    ld [hl+], a
    ld a, [wEsum]
    ld [hl+], a
    ld a, [wEsum + 1]
    ld [hl+], a
    ret

; 16-bit checksum of the slot at wEoff, wElen bytes, into wSum; 0 reads as 1
; so 0 can mean "being written" or "deleted".
ChecksumSlot:
    ld a, [wEoff]
    ld [wCur], a
    ld a, [wEoff + 1]
    ld [wCur + 1], a
    ld a, [wElen]
    ld [wRem], a
    ld a, [wElen + 1]
    ld [wRem + 1], a
    ld b, 0
    ld c, 0
.block:
    ld a, [wRem]
    or a
    jr nz, .more
    ld a, [wRem + 1]
    or a
    jp z, .done
.more:
    ld a, [wCur]
    ld l, a
    ld a, [wCur + 1]
    ld h, a
    call SramAddr
    REPT BLOCK
        ld a, [hl+]
        add a, b
        ld b, a
        ld a, c
        adc a, 0
        ld c, a
    ENDR
    ld a, [wCur]
    add BLOCK
    ld [wCur], a
    ld a, [wCur + 1]
    adc a, 0
    ld [wCur + 1], a
    ld a, [wRem]
    sub BLOCK
    ld [wRem], a
    ld a, [wRem + 1]
    sbc a, 0
    ld [wRem + 1], a
    jp .block
.done:
    ld a, b
    or c
    jr nz, .store
    inc b
.store:
    ld a, b
    ld [wSum], a
    ld a, c
    ld [wSum + 1], a
    ret

; 1 in wFlag when the entry in wEoff is usable: nonzero length, nonzero
; checksum, inside the arena, and the checksum matches the bytes.
ValidateEntry:
    xor a
    ld [wFlag], a
    ld a, [wEsum]
    or a
    ret z
    ld a, [wEsum + 1]
    or a
    ret z
    ld a, [wElen]
    or a
    ret z
    ld a, [wElen + 1]
    or a
    ret z
    ld a, [wElen]
    and $0F
    ret nz
    ld a, [wEoff + 1]
    cp ARENA_HI
    ret c                       ; offset below the arena
    ld a, [wEoff]
    ld e, a
    ld a, [wEoff + 1]
    ld d, a
    ld a, [wElen]
    ld l, a
    ld a, [wElen + 1]
    ld h, a
    add hl, de
    ld a, h
    cp DIR_HI
    jr c, .sum
    ret nz                      ; offset + length past the directory
    ld a, l
    or a
    ret nz
.sum:
    call ChecksumSlot
    ld a, [wSum]
    ld hl, wEsum
    cp [hl]
    ret nz
    ld a, [wSum + 1]
    inc hl
    cp [hl]
    ret nz
    ld a, 1
    ld [wFlag], a
    ret

; Formats a blank arena: the magic, count 0, next_free at ARENA_START, free
; the whole capacity. A cart with no battery comes back blank and lands here.
FormatArena:
    ld a, 1
    ld [wDirOk], a
    xor a
    ld [wBCount], a
    ld [wBValid], a
    ld [wBDropped], a
    ld a, ARENA_LO
    ld [wNext], a
    ld a, ARENA_HI
    ld [wNext + 1], a
    call WriteHeader
    ret

; Writes the 16-byte directory header from wBCount, wNext (and derives wFree).
WriteHeader:
    ld a, [wNext]
    ld e, a
    ld a, [wNext + 1]
    ld d, a
    ld a, e
    sub ARENA_LO
    ld e, a
    ld a, d
    sbc a, ARENA_HI
    ld d, a
    ld a, ARENA_CAPACITY & $FF
    sub e
    ld [wFree], a
    ld a, ARENA_CAPACITY >> 8
    sbc a, d
    ld [wFree + 1], a
    ld hl, DIR_LINEAR
    call SramAddr
    ld a, MAGIC0
    ld [hl+], a
    ld a, MAGIC1
    ld [hl+], a
    ld a, MAGIC2
    ld [hl+], a
    ld a, MAGIC3
    ld [hl+], a
    ld a, DIR_VERSION
    ld [hl+], a
    ld a, [wBCount]
    ld [hl+], a
    ld a, [wNext]
    ld [hl+], a
    ld a, [wNext + 1]
    ld [hl+], a
    ld a, [wFree]
    ld [hl+], a
    ld a, [wFree + 1]
    ld [hl+], a
    xor a
    REPT 6
        ld [hl+], a
    ENDR
    ret

; Validates every entry and compacts the payloads to the front of the arena.
; An invalid entry is cleared, its space reclaimed and, when it is the last
; entry, the count trimmed. wNext ends at the first free byte.
CheckAndCompact:
    ld a, 1
    ld [wDirOk], a
    ld a, ARENA_LO
    ld [wNext], a
    ld a, ARENA_HI
    ld [wNext + 1], a
    xor a
    ld [wBValid], a
    ld [wBDropped], a
    ld [wEditSlot], a
.slot:
    ld a, [wBCount]
    ld hl, wEditSlot
    cp [hl]
    jr z, .trim
    ld a, [wEditSlot]
    call ReadEntry
    call ValidateEntry
    ld a, [wFlag]
    or a
    jr z, .invalid
    ld a, [wBValid]
    inc a
    ld [wBValid], a
    ld a, [wEoff]
    ld hl, wNext
    cp [hl]
    jr nz, .move
    inc hl
    ld a, [wEoff + 1]
    cp [hl]
    jr z, .placed
.move:
    call MoveSlotDown
    ld a, [wNext]
    ld [wEoff], a
    ld a, [wNext + 1]
    ld [wEoff + 1], a
    ld a, [wEditSlot]
    call WriteEntry
.placed:
    ld a, [wNext]
    ld hl, wElen
    add a, [hl]
    ld [wNext], a
    inc hl
    ld a, [wNext + 1]
    adc a, [hl]
    ld [wNext + 1], a
    jr .next
.invalid:
    xor a
    ld [wEoff], a
    ld [wEoff + 1], a
    ld [wElen], a
    ld [wElen + 1], a
    ld [wEhash], a
    ld [wEhash + 1], a
    ld [wEsum], a
    ld [wEsum + 1], a
    ld a, [wBDropped]
    inc a
    ld [wBDropped], a
    ld a, [wEditSlot]
    call WriteEntry
.next:
    ld a, [wEditSlot]
    inc a
    ld [wEditSlot], a
    jp .slot
.trim:
    ld a, [wBCount]
    or a
    jr z, .write
    dec a
    ld [wEditSlot], a
    call ReadEntry
    ld a, [wEsum]
    or a
    jr nz, .write
    ld a, [wElen]
    or a
    jr nz, .write
    ld a, [wEditSlot]
    ld [wBCount], a
    jr .trim
.write:
    call WriteHeader
    ret

; Copies wElen bytes from wEoff down to wNext.
MoveSlotDown:
    ld a, [wEoff]
    ld [wCur], a
    ld a, [wEoff + 1]
    ld [wCur + 1], a
    ld a, [wNext]
    ld [wWrite], a
    ld a, [wNext + 1]
    ld [wWrite + 1], a
    ld a, [wElen]
    ld [wRem], a
    ld a, [wElen + 1]
    ld [wRem + 1], a
.loop:
    ld a, [wRem]
    or a
    jr nz, .more
    ld a, [wRem + 1]
    or a
    ret z
.more:
    ld a, [wCur]
    ld l, a
    ld a, [wCur + 1]
    ld h, a
    call SramAddr
    ld a, [hl]
    ld [wByte], a
    ld a, [wWrite]
    ld l, a
    ld a, [wWrite + 1]
    ld h, a
    call SramAddr
    ld a, [wByte]
    ld [hl], a
    ld a, [wCur]
    add 1
    ld [wCur], a
    ld a, [wCur + 1]
    adc a, 0
    ld [wCur + 1], a
    ld a, [wWrite]
    add 1
    ld [wWrite], a
    ld a, [wWrite + 1]
    adc a, 0
    ld [wWrite + 1], a
    ld a, [wRem]
    sub 1
    ld [wRem], a
    ld a, [wRem + 1]
    sbc a, 0
    ld [wRem + 1], a
    jr .loop

; Boot: accept the directory's magic and version, or format a blank one; then
; validate and compact it. The report lands in the status block.
ValidateArena:
    xor a
    ld [wDirOk], a
    ld [wFresh], a
    ld [wBDropped], a
    ld hl, DIR_LINEAR
    call SramAddr
    ld a, [hl+]
    cp MAGIC0
    jr nz, .fresh
    ld a, [hl+]
    cp MAGIC1
    jr nz, .fresh
    ld a, [hl+]
    cp MAGIC2
    jr nz, .fresh
    ld a, [hl+]
    cp MAGIC3
    jr nz, .fresh
    ld a, [hl+]
    cp DIR_VERSION
    jr nz, .fresh
    ld a, [hl+]
    cp MAX_SLOTS + 1
    jr nc, .fresh
    ld [wBCount], a
    call CheckAndCompact
    ret
.fresh:
    ld a, 1
    ld [wFresh], a
    call FormatArena
    ret

; ---------------------------------------------------------------------------
; Baking: copy a packed sample from ROM into the arena, checksum it, publish
; the checksum last. A power loss before the publish leaves checksum 0.

; A = the sample table index.
BakeFromTable:
    call BakeFields
    jp BakeSlot

; A = the sample table index -> wBakeSrc, wBakeLen, wBakeHash.
BakeFields:
    ld l, a
    ld h, 0
    add hl, hl
    ld e, l
    ld d, h
    add hl, hl
    add hl, de                  ; *6
    ld de, SampleTable
    add hl, de
    ld a, [hl+]
    ld [wBakeSrc], a
    ld a, [hl+]
    ld [wBakeSrc + 1], a
    ld a, [hl+]
    ld [wBakeLen], a
    ld a, [hl+]
    ld [wBakeLen + 1], a
    ld a, [hl+]
    ld [wBakeHash], a
    ld a, [hl+]
    ld [wBakeHash + 1], a
    ret

; wBakeSrc, wBakeLen, wBakeHash -> reserves a slot and sets the copy up.
; Refuses a bake whose length does not fit before the directory.
BakePrep:
    xor a
    ld [wFlag], a
    ld a, [wBCount]
    cp MAX_SLOTS
    jp nc, BakeRefuse
    ld a, [wBakeLen]
    ld l, a
    ld a, [wBakeLen + 1]
    ld h, a
    ld a, h
    or l
    jp z, BakeRefuse
    ld a, [wBakeLen]
    and $0F                     ; a slot is a 16-byte multiple (the editor rounds)
    jp nz, BakeRefuse
    ld a, [wNext]
    ld e, a
    ld a, [wNext + 1]
    ld d, a
    add hl, de
    ld a, h
    cp DIR_HI
    jp c, .fits
    jp nz, BakeRefuse
    ld a, l
    or a
    jp nz, BakeRefuse
.fits:
    ld a, [wBCount]
    ld [wEditSlot], a
    ld a, [wNext]
    ld [wEoff], a
    ld a, [wNext + 1]
    ld [wEoff + 1], a
    ld a, [wBakeLen]
    ld [wElen], a
    ld a, [wBakeLen + 1]
    ld [wElen + 1], a
    ld a, [wBakeHash]
    ld [wEhash], a
    ld a, [wBakeHash + 1]
    ld [wEhash + 1], a
    xor a
    ld [wEsum], a
    ld [wEsum + 1], a
    ld a, [wEditSlot]
    call WriteEntry
    ld a, [wEditSlot]
    inc a
    ld [wBCount], a             ; the reservation: count includes this slot
    call WriteHeader            ; publish the reservation, not the payload
    ld a, [wNext]
    ld [wDest], a
    ld a, [wNext + 1]
    ld [wDest + 1], a
    ld a, [wBakeLen]
    ld [wRem], a
    ld a, [wBakeLen + 1]
    ld [wRem + 1], a
    ld a, [wBakeSrc]
    ld [wSrc], a
    ld a, [wBakeSrc + 1]
    ld [wSrc + 1], a
    ld a, 1
    ld [wFlag], a
    ret

BakeSlot:
    call BakePrep
    ld a, [wFlag]
    or a
    ret z
    call CopyAndSum
    call BakePublish
    ret

; Publishes the checksum last, then advances the free pointer and the header.
; An interrupted bake never reaches the checksum, so the entry stays invalid.
BakePublish:
    ld a, [wSum]
    ld [wEsum], a
    ld a, [wSum + 1]
    ld [wEsum + 1], a
    ld a, [wEditSlot]
    call WriteEntry
    ld a, [wNext]
    ld hl, wElen
    add a, [hl]
    ld [wNext], a
    inc hl
    ld a, [wNext + 1]
    adc a, [hl]
    ld [wNext + 1], a
    call WriteHeader
    ret

BakeRefuse:
    ld a, 1
    ld [wRefused], a
    ret

; Copies wRem bytes from wSrc (ROM) to wDest (SRAM linear), summing them into
; wSum. Lengths are multiples of 16 and the destination is 16-aligned, so no
; block crosses a bank.
CopyAndSum:
    ld b, 0
    ld c, 0
.block:
    ld a, [wRem]
    or a
    jr nz, .more
    ld a, [wRem + 1]
    or a
    jp z, .done
.more:
    ld a, [wDest]
    ld l, a
    ld a, [wDest + 1]
    ld h, a
    call SramAddr
    ld a, [wSrc]
    ld e, a
    ld a, [wSrc + 1]
    ld d, a
    REPT BLOCK
        ld a, [de]
        inc de
        ld [hl+], a
        add a, b
        ld b, a
        ld a, c
        adc a, 0
        ld c, a
    ENDR
    ld a, e
    ld [wSrc], a
    ld a, d
    ld [wSrc + 1], a
    ld a, [wDest]
    add BLOCK
    ld [wDest], a
    ld a, [wDest + 1]
    adc a, 0
    ld [wDest + 1], a
    ld a, [wRem]
    sub BLOCK
    ld [wRem], a
    ld a, [wRem + 1]
    sbc a, 0
    ld [wRem + 1], a
    jp .block
.done:
    ld a, b
    or c
    jr nz, .store
    inc b
.store:
    ld a, b
    ld [wSum], a
    ld a, c
    ld [wSum + 1], a
    ret

; A = slot id: mark it invalid and compact everything after it down.
DeleteSlot:
    ld [wEditSlot], a
    call ReadEntry
    xor a
    ld [wEoff], a
    ld [wEoff + 1], a
    ld [wElen], a
    ld [wElen + 1], a
    ld [wEhash], a
    ld [wEhash + 1], a
    ld [wEsum], a
    ld [wEsum + 1], a
    ld a, [wEditSlot]
    call WriteEntry
    call CheckAndCompact
    ret

; ---------------------------------------------------------------------------
; Playing: a slot id's entry, or the first usable entry when the named slot
; was deleted (the pattern falls back), then the packed loop's bounds.

; A = the requested slot id.
PlaySlot:
    ld [wPlayReq], a
    xor a
    ld [wFallback], a
    ld a, $FF
    ld [wPlayed], a
    ld a, [wPlayReq]
    ld hl, wBCount
    cp [hl]
    jr nc, .fallback
    call ReadEntry
    call EntryUsable
    or a
    jr z, .fallback
    ld a, [wPlayReq]
    jr .use
.fallback:
    ld a, 1
    ld [wFallback], a
    xor a
    ld [wEditSlot], a
.scan:
    ld a, [wBCount]
    ld hl, wEditSlot
    cp [hl]
    jr z, .none
    ld a, [wEditSlot]
    call ReadEntry
    call EntryUsable
    or a
    jr nz, .found
    ld a, [wEditSlot]
    inc a
    ld [wEditSlot], a
    jr .scan
.found:
    ld a, [wEditSlot]
.use:
    ld [wPlayed], a
    call SetupStream
    ret
.none:
    ret

; A = 1 when the entry just read can play.
EntryUsable:
    ld a, [wEsum]
    or a
    ret z
    ld a, [wElen]
    or a
    ret z
    ld a, 1
    ret

; Reads the played entry's packed header from SRAM and derives the loop and
; the initial window from it. The status block keeps the entry's figures.
SetupStream:
    ld a, [wEoff]
    ld [wEntryOff], a
    ld a, [wEoff + 1]
    ld [wEntryOff + 1], a
    ld a, [wElen]
    ld [wEntryLen], a
    ld a, [wElen + 1]
    ld [wEntryLen + 1], a
    ld a, [wEhash]
    ld [wEntryHash], a
    ld a, [wEhash + 1]
    ld [wEntryHash + 1], a
    ld a, [wEsum]
    ld [wEntrySum], a
    ld a, [wEsum + 1]
    ld [wEntrySum + 1], a
    ld a, [wEoff]
    ld l, a
    ld a, [wEoff + 1]
    ld h, a
    ld de, wHdr
    ld b, PAYLOAD
    call SramReadBlock
    ld a, [wEoff]
    add PAYLOAD
    ld [wPos], a
    ld a, [wEoff + 1]
    adc a, 0
    ld [wPos + 1], a
    call ComputeLoop
    ld a, [wPos]
    ld l, a
    ld a, [wPos + 1]
    ld h, a
    call SramSeek
    ret

; HL = a ROM packed file; the same loop bounds, and the stream pointer set.
SetupStreamRom:
    ld a, l
    ld [wPos], a
    ld a, h
    ld [wPos + 1], a
    ld de, wHdr
    ld b, PAYLOAD
.copy:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .copy
    ld a, [wPos]
    add PAYLOAD
    ld [wPos], a
    ld a, [wPos + 1]
    adc a, 0
    ld [wPos + 1], a
    call ComputeLoop
    ld a, [wPos]
    ld [wPtr], a
    ld a, [wPos + 1]
    ld [wPtr + 1], a
    ret

; wPos + header start.. → wLoopStart, wLoopEnd. All counts are samples, so
; every byte bound is a count halved; the packed levels start at wPos.
ComputeLoop:
    ld a, [wHdr + 4]
    ld e, a
    ld a, [wHdr + 5]
    ld d, a
    srl d
    rr e
    ld a, [wPos]
    add a, e
    ld [wLoopStart], a
    ld a, [wPos + 1]
    adc a, d
    ld [wLoopStart + 1], a
    ld a, [wHdr + 6]
    ld e, a
    ld a, [wHdr + 7]
    ld d, a
    srl d
    rr e
    ld a, [wLoopStart]
    add a, e
    ld [wLoopEnd], a
    ld a, [wLoopStart + 1]
    adc a, d
    ld [wLoopEnd + 1], a
    ret

; HL = linear SRAM start, DE = WRAM dest, B = count (a block, so no crossing).
SramReadBlock:
    call SramAddr
.loop:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .loop
    ret

; ---------------------------------------------------------------------------
; The wave voice: 8,192 Hz (x = 1,792), a timer block of 16,384 T.

InitRate:
    ld a, $00
    ld [wNR33], a
    ld a, $87
    ld [wNR34], a
    xor a
    ld [wTma], a
    ld a, $06                   ; enable, 65,536 Hz: 256 ticks is 16,384 T
    ld [wTac], a
    ret

; Copy 16 bytes at HL to wave RAM and advance HL past them.
MACRO COPY_BLOCK
    ld c, $30
    REPT BLOCK
        ld a, [hl+]
        ldh [c], a
        inc c
    ENDR
ENDM

TriggerWave:
    xor a
    ldh [rNR30], a
    ld a, $80
    ldh [rNR30], a
    ld a, [wNR33]
    ldh [rNR33], a
    ld a, [wNR34]
    ldh [rNR34], a
    ret

; wPos += 16; wLeft -= 16; wrap the loop at wLoopEnd (a seek also fixes the
; bank and the boundary counter).
SramConsume:
    ld a, [wPos]
    add BLOCK
    ld [wPos], a
    ld a, [wPos + 1]
    adc a, 0
    ld [wPos + 1], a
    ld a, [wLeft]
    sub BLOCK
    ld [wLeft], a
    ld a, [wLeft + 1]
    sbc a, 0
    ld [wLeft + 1], a
    ld a, [wPos]
    ld hl, wLoopEnd
    cp [hl]
    jr nz, .done
    inc hl
    ld a, [wPos + 1]
    cp [hl]
    jr nz, .done
    ld a, [wLoopStart]
    ld [wPos], a
    ld a, [wLoopStart + 1]
    ld [wPos + 1], a
    ld a, [wPos]
    ld l, a
    ld a, [wPos + 1]
    ld h, a
    call SramSeek
.done:
    ret

; At the block boundary, move to the next bank when the last block ended one.
SramAdvance:
    ld a, [wLeft]
    or a
    jr nz, .ret
    ld a, [wLeft + 1]
    or a
    jr nz, .ret
    ld a, [wSrcBank]
    inc a
    and $03
    ld [wSrcBank], a
    ld [SRAM_BANK], a
    ld a, $00
    ld [wWin], a
    ld a, $A0
    ld [wWin + 1], a
    xor a
    ld [wLeft], a
    ld a, $20
    ld [wLeft + 1], a         ; 8,192 bytes in a fresh bank
.ret:
    ret

; The cut, at a block boundary: RunCut 1 switches at once; RunCut 2 holds
; NR32 = 0 for the block before it and restores 100% after the retrigger.
CutTick:
    ld a, [wCutRestore]
    or a
    jr z, .noRestore
    xor a
    ld [wCutRestore], a
    ld a, $20
    ldh [rNR32], a
.noRestore:
    ld a, [wCutLeft]
    or a
    ret z
    ld a, [wCutMode]
    cp 2
    jr nz, .count
    ld a, [wCutLeft]
    cp 2
    jr nz, .count
    xor a
    ldh [rNR32], a
.count:
    ld a, [wCutLeft]
    dec a
    ld [wCutLeft], a
    ret nz
    ld a, [wCutSlot]
    call PlaySlot
    ld a, [wCutMode]
    cp 2
    jr nz, .done
    ld a, 1
    ld [wCutRestore], a
.done:
    ret

; ---------------------------------------------------------------------------
; The four reload bodies. Each pays the same dispatch in TimerISR, so the
; measured span $0050..MainLoop compares like with like.

ReloadRom:
    ld a, [wPtr]
    ld l, a
    ld a, [wPtr + 1]
    ld h, a
    xor a
    ldh [rNR30], a             ; DAC off only across the 16-byte copy
    COPY_BLOCK
    ld a, $80
    ldh [rNR30], a
    ld a, [wNR34]
    ldh [rNR34], a             ; retrigger at once; the bookkeeping can wait
    ld a, l
    ld [wPtr], a
    ld a, h
    ld [wPtr + 1], a
    ld a, l
    ld [wPos], a
    ld a, h
    ld [wPos + 1], a
    call WrapRom
    reti

WrapRom:
    ld a, [wPos]
    ld hl, wLoopEnd
    cp [hl]
    ret nz
    inc hl
    ld a, [wPos + 1]
    cp [hl]
    ret nz
    ld a, [wLoopStart]
    ld [wPtr], a
    ld [wPos], a
    ld a, [wLoopStart + 1]
    ld [wPtr + 1], a
    ld [wPos + 1], a
    ret

; The three SRAM bodies keep every register/bank write outside the DAC-off
; window: only the copy is inside it, so the reload's silent gap stays 16
; bytes wide however much bookkeeping the stream needs.
ReloadSram1:
    call CutTick
    call SramAdvance
    ld a, [wWin]
    ld l, a
    ld a, [wWin + 1]
    ld h, a
    xor a
    ldh [rNR30], a
    COPY_BLOCK
    ld a, $80
    ldh [rNR30], a
    ld a, [wNR34]
    ldh [rNR34], a             ; retrigger at once; the bookkeeping can wait
    ld a, l
    ld [wWin], a
    ld a, h
    ld [wWin + 1], a
    call SramConsume
    reti

ReloadSram2:
    ld a, $0A
    ld [SRAM_EN], a
    call CutTick
    call SramAdvance
    ld a, [wWin]
    ld l, a
    ld a, [wWin + 1]
    ld h, a
    xor a
    ldh [rNR30], a
    COPY_BLOCK
    ld a, $80
    ldh [rNR30], a
    ld a, [wNR34]
    ldh [rNR34], a             ; retrigger at once; the bookkeeping can wait
    ld a, l
    ld [wWin], a
    ld a, h
    ld [wWin + 1], a
    call SramConsume
    xor a
    ld [SRAM_EN], a
    reti

ReloadSram3:
    ld a, $0A
    ld [SRAM_EN], a
    ld a, [wSrcBank]
    ld [SRAM_BANK], a
    call CutTick
    call SramAdvance
    ld a, [wWin]
    ld l, a
    ld a, [wWin + 1]
    ld h, a
    xor a
    ldh [rNR30], a
    COPY_BLOCK
    ld a, $80
    ldh [rNR30], a
    ld a, [wNR34]
    ldh [rNR34], a             ; retrigger at once; the bookkeeping can wait
    ld a, l
    ld [wWin], a
    ld a, h
    ld [wWin + 1], a
    call SramConsume
    xor a
    ld [SRAM_EN], a
    reti

; The timer vector dispatches on RunMethod once an interrupt.
TimerISR:
    ld a, [wMethod]
    add a, a
    ld e, a
    ld d, 0
    ld hl, ReloadTable
    add hl, de
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    jp hl

ReloadTable:
    dw ReloadRom
    dw ReloadSram1
    dw ReloadSram2
    dw ReloadSram3

; ---------------------------------------------------------------------------
; The song: a VBlank counter steps a pulse and noise pattern out of WRAM.

VBlankISR:
    push af
    push bc
    push de
    push hl
    ld a, [wSongOn]
    and 1
    jr z, .done
    ld a, [wVB]
    inc a
    ld [wVB], a
    and $07
    jr nz, .done
    ld a, [wSongPos]
    ld e, a
    ld d, 0
    ld hl, wSongPulse
    add hl, de
    ld a, [hl]
    ldh [rNR13], a
    ld a, $87
    ldh [rNR14], a
    ld hl, wSongNoise
    add hl, de
    ld a, [hl]
    ldh [rNR43], a
    ld a, $80
    ldh [rNR44], a
    ld a, e
    inc a
    and $0F
    ld [wSongPos], a
.done:
    pop hl
    pop de
    pop bc
    pop af
    reti

; ---------------------------------------------------------------------------
; Starting the sound and the loop.

StartStreamSram:
    ld a, [wWin]
    ld l, a
    ld a, [wWin + 1]
    ld h, a
    COPY_BLOCK
    ld a, l
    ld [wWin], a
    ld a, h
    ld [wWin + 1], a
    call SramConsume
    call TriggerWave
    jp StartTimerAndSong

StartStreamRom:
    ld a, [wPtr]
    ld l, a
    ld a, [wPtr + 1]
    ld h, a
    COPY_BLOCK
    ld a, l
    ld [wPtr], a
    ld a, h
    ld [wPtr + 1], a
    ld a, l
    ld [wPos], a
    ld a, h
    ld [wPos + 1], a
    call WrapRom
    call TriggerWave
    jp StartTimerAndSong

; The wave timer, the song's VBlank, and the main loop.
StartTimerAndSong:
    ld a, [wTma]
    ldh [rTMA], a
    xor a
    ldh [rTIMA], a
    ld a, [wTac]
    ldh [rTAC], a
    ld a, [wSongOn]
    and 1
    jr z, .noSong
    ld a, $05
    ldh [rIE], a
    jr .go
.noSong:
    ld a, $04
    ldh [rIE], a
.go:
    ld a, $52
    ld [wStatus], a
    ei
    jp MainLoop

; No sample: keep the song (or nothing) and enter the same loop.
StartSongOnly:
    ld a, [wSongOn]
    and 1
    jr z, .noSong
    ld a, $05
    ldh [rIE], a
    jr .go
.noSong:
    xor a
    ldh [rIE], a
.go:
    ld a, $52
    ld [wStatus], a
    ei
    jp MainLoop

MainLoop:
    halt
    jr MainLoop

; ---------------------------------------------------------------------------
; The scenarios.

ModeIdle:
    jp StartSongOnly

ModeBake:
    xor a
    call BakeFromTable
    ld a, 1
    call BakeFromTable
    jp StartSongOnly

; The measurement and audio scenarios start from a blank cart: bake when the
; arena has fewer than two slots, then stream like ModeStreamSram.
ModeBakeStream:
    call EnsureBaked
    jp ModeStreamSram

; A fresh cart gets the two slots; a powered-on one keeps its arena.
EnsureBaked:
    ld a, [wBCount]
    cp 2
    ret nc
    xor a
    call BakeFromTable
    ld a, 1
    call BakeFromTable
    ret

ModeStreamSram:
    ld a, [RunCut]
    ld [wCutMode], a
    or a
    jr nz, .armed
    xor a
    ld [wCutLeft], a
    jr .play
.armed:
    ld a, [RunCutBlock]
    ld [wCutLeft], a
.play:
    ld a, [RunCutSlot]
    ld [wCutSlot], a
    ld a, [RunSample]
    call PlaySlot
    ld a, [wPlayed]
    cp $FF
    jp z, StartSongOnly
    jp StartStreamSram

ModeStreamRom:
    xor a
    ld [wMethod], a             ; the ROM copy is method 0, whatever RunMethod says
    ld a, [RunSample]
    cp 1
    jr z, .chord
    ld hl, BassFile
    jr .go
.chord:
    ld hl, ChordFile
.go:
    call SetupStreamRom
    jp StartStreamRom

ModeTorn:
    xor a
    call BakeFromTable         ; slot 0 lands whole
    ld a, 1
    call BakeFields
    call BakePrep
    ld a, [wFlag]
    or a
    jp z, StartSongOnly
    call CopyAndSum
TornStop:                      ; the harness stops here: a power loss before the
    call BakePublish           ; publish leaves slot 1's checksum 0
    jp StartSongOnly

ModeDelete:
    call EnsureBaked
    xor a
    call DeleteSlot
    xor a
    call PlaySlot
    ld a, [wPlayed]
    cp $FF
    jp z, StartSongOnly
    jp StartStreamSram

ModeOversize:
    call EnsureBaked
    ld a, [wFree]
    add 1
    ld [wBakeLen], a
    ld a, [wFree + 1]
    adc a, 0
    ld [wBakeLen + 1], a
    ld hl, ChordFile
    ld a, l
    ld [wBakeSrc], a
    ld a, h
    ld [wBakeSrc + 1], a
    ld a, $99
    ld [wBakeHash], a
    xor a
    ld [wBakeHash + 1], a
    call BakeSlot
    jp StartSongOnly

ModeTable:
    dw ModeIdle
    dw ModeBake
    dw ModeStreamSram
    dw ModeStreamRom
    dw ModeTorn
    dw ModeDelete
    dw ModeOversize
    dw ModeBakeStream

; Copy the pattern into WRAM at boot: from then on the sequencer reads only
; WRAM, so the song never opens the SRAM window.
CopySongToWram:
    ld hl, SongPulseRom
    ld de, wSongPulse
    ld b, 16
    call CopyRomToWram
    ld hl, SongNoiseRom
    ld de, wSongNoise
    ld b, 16
    call CopyRomToWram
    ret

CopyRomToWram:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, CopyRomToWram
    ret

; The sample table: source (ROM), stored length, patch hash.
SampleTable:
    dw BassFile, BASS_LEN, BASS_HASH
    dw ChordFile, CHORD_LEN, CHORD_HASH

; ---------------------------------------------------------------------------
; Boot.

Start:
    di
    ld sp, $E000
    ld a, $80
    ldh [rNR52], a
    ld a, $77
    ldh [rNR50], a
    ld a, $FF
    ldh [rNR51], a
    ld a, $20
    ldh [rNR32], a
    xor a
    ldh [rNR30], a
    ld a, $A2
    ldh [rNR12], a
    ld a, $80
    ldh [rNR42], a
    ld a, [RunMode]
    ld [wMode], a
    ld a, [RunMethod]
    and $03
    ld [wMethod], a
    ld a, [RunSong]
    and 1
    ld [wSongOn], a
    xor a
    ld [wRefused], a
    ld [wVB], a
    ld [wSongPos], a
    ld [wCutMode], a
    ld [wCutLeft], a
    ld [wCutRestore], a
    ld a, $FF
    ld [wPlayed], a
    call ValidateArena
    call CopySongToWram
    call InitRate
    ld a, [wMode]
    and $07
    add a, a
    ld e, a
    ld d, 0
    ld hl, ModeTable
    add hl, de
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    jp hl
