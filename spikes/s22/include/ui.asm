; S24: the prototype synth UI (RunMode 11, the ROM's default): three pages of parameters edited with the D-pad, an
; audition (A), and a full bake and play (START). It edits the builder's input (wBPatch, wBTonic, wBNotes, wBOffs in
; records.asm) and hands it to the builder, the bake and the stream through the same flows as RunModes 10 and 12.
;
; Screen: 20 x 18 tiles, one font tile a character (include/ui-font.bin, make_ui_data.py). The text is kept in a shadow
; map (wShadow); a row changed is flagged and the main loop copies up to four flagged rows to the BG map each VBlank.
; Pages (SELECT): SOUND (voices, ratio, index, detune a voice), ENVELOPE (one of the four ADSRs at a time), CHORD (the
; root, the note count, three semitone offsets). UP/DOWN move the cursor, LEFT/RIGHT change the value (B held: coarse).
;
; A row is 13 bytes: label (dw), format (db; bit 7: the address is an offset into the selected envelope), address (dw), min,
; max, step, coarse step (dw each). Values are edited as signed 16-bit numbers and clamped to [min, max].

DEF UI_BANK   EQU 16
DEF UI_COLS   EQU 20
DEF UI_ROWS   EQU 18
DEF TILE_FONT EQU 16            ; font tiles: 16..79 normal, 80..143 inverse (the cursor row)
DEF TILE_INV  EQU 64
DEF ROW_LEN   EQU 13
DEF FLUSH_ROWS EQU 4            ; rows copied to VRAM a VBlank (a row is about 190 M-cycles of the 1,140)

DEF F_NUM8    EQU 0
DEF F_NUM16   EQU 1
DEF F_SIGNED  EQU 2
DEF F_NOTE    EQU 3
DEF F_MS      EQU 4
DEF F_ENVSEL  EQU 5
DEF F_ENVREL  EQU $80

DEF PAGES     EQU 3
DEF FIRST_ROW EQU 2             ; screen row of a page's first parameter
DEF STATUS_ROW EQU 17

SECTION "UiRam", WRAM0
wShadow:    ds UI_COLS * UI_ROWS
wUiDirty:   ds UI_ROWS
wUiPage:    ds 1
wUiRow:     ds 1
wUiEnv:     ds 1
wUiPrev:    ds 1
wUiHold:    ds 1
wUiCur:     ds 2
wUiInv:     ds 1
wUiDesc:    ds 2
wUiAddr:    ds 2
wUiCnt:     ds 1
wUiStarted: ds 1
wUiDigits:  ds 1
wUiRows:    ds 1
wUiErr::    ds 1
wUiBaked::  ds 1                ; 1: the SRAM slot is the full bake of the patch as it stands (any edit clears it): A plays that
wUiActive:: ds 1                ; 1 once the UI has started: only then do the audition and the bake return to it
wUiFlushRow: ds 1
wUiFlushN:  ds 1

SECTION "UiStubs", ROM0
; Entered at the start (RunMode 11): the patch to its defaults, then the screen.
UiEntry:
    ld a, UI_BANK
    ld [BROMB], a
    jp UiStart

; Where the audition, the baked chord and a cancelled bake end: the UI if it is running, else (a test mode) idle.
ResumeOrIdle:
    ld a, [wUiActive]
    or a
    jp nz, UiResume
    jp IdleLoop

; The audition and the bake come back here (the stream's exit, a cancelled bake, a refused patch).
UiResume:
    ld a, UI_BANK
    ld [BROMB], a
    jp UiBack

; Entering the builder's bank (HL = the routine; set up in B) and leaving it for bank 1 (HL = the routine): the switch has to be
; made from ROM0, since the code that makes it would otherwise vanish from under itself.
ToBank15:
    ld a, B_BANK
    ld [BROMB], a
    jp hl

ToBank1:
    ld a, 1
    ld [BROMB], a
    jp hl

SECTION "UiCode", ROMX, BANK[UI_BANK]

UiFont:
    INCBIN "ui-font.bin"
UiPatch:
    INCBIN "ui-patch.bin"

; ---------------------------------------------------------------------------
; Start and return

UiStart:
    di
    ld sp, $E000
    ld a, 1
    ld [wUiActive], a
    ld hl, UiPatch
    ld de, wBPatch
    ld b, 37
.patch:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .patch
    ld a, 36                    ; C4 (the table's C1 is 0)
    ld [wBTonic], a
    ld a, 3
    ld [wBNotes], a
    xor a
    ld [wBOffs], a
    ld a, 4
    ld [wBOffs + 1], a
    ld a, 7
    ld [wBOffs + 2], a
    xor a
    ld [wUiPage], a
    ld [wUiRow], a
    ld [wUiEnv], a
    ld [wUiErr], a
    ld [wUiBaked], a
    ld [wUiPrev], a
    ld [wUiHold], a
    ldh a, [rLY]
.vb:
    ldh a, [rLY]
    cp 144
    jr nz, .vb
    xor a
    ldh [rLCDC], a              ; the LCD off for the font's 2 KB
    ld hl, UiFont
    ld de, $8000 + TILE_FONT * 16
    ld bc, 128 * 16
.font:
    ld a, [hl+]
    ld [de], a
    inc de
    dec bc
    ld a, b
    or c
    jr nz, .font
    ld a, $E4
    ldh [rBGP], a
    xor a
    ldh [rSCX], a
    ldh [rSCY], a
    ldh [rNR30], a
    ld a, $91
    ldh [rLCDC], a
    ; the shadow and the map start blank; every row is drawn and flagged
UiBack:
    xor a
    ldh [rNR30], a              ; the wave voice off until the next audition
    ld a, $20
    ldh [rNR32], a
    ld a, $FF
    ld [wUiPrev], a             ; a key still down from the audition or the bake is not a new press
    call UiDrawAll
.loop:
    call UiWaitVBlank
    call UiFlush
    call UiInput
    jr .loop

UiWaitVBlank:
.again:
    ldh a, [rLY]
    cp 144
    jr nz, .again
    ret

; ---------------------------------------------------------------------------
; Drawing into the shadow

; Writes the character A (ASCII) at wUiCur, the next cell after.
UiPutChar:
    cp 97
    jr c, .upper
    sub 32                      ; lower case shows as upper
.upper:
    sub 32
    jr c, .blank
    cp 64
    jr c, .tile
.blank:
    xor a
.tile:
    add TILE_FONT
    ld c, a
    ld a, [wUiInv]
    or a
    ld a, c
    jr z, .put
    add TILE_INV
.put:
    ld c, a
    ld hl, wUiCur
    ld a, [hl+]
    ld e, a
    ld d, [hl]
    ld a, c
    ld [de], a
    inc de
    ld hl, wUiCur
    ld a, e
    ld [hl+], a
    ld [hl], d
    ret

; HL = a zero-terminated string.
UiPutStr:
.next:
    ld a, [hl+]
    or a
    ret z
    push hl
    call UiPutChar
    pop hl
    jr .next

; Sets wUiCur to the shadow cell (column C, row B).
UiAt:
    ld l, b
    ld h, 0
    ld e, l
    ld d, h
    add hl, hl
    add hl, hl                  ; 4 a row
    add hl, de                  ; 5
    add hl, hl
    add hl, hl                  ; 20 a row
    ld e, c
    ld d, 0
    add hl, de
    ld de, wShadow
    add hl, de
    ld a, l
    ld [wUiCur], a
    ld a, h
    ld [wUiCur + 1], a
    ret

; Blanks screen row B (inverse paper when wUiInv) and flags it.
UiClearRow:
    push bc
    ld c, 0
    call UiAt
    ld b, UI_COLS
.cell:
    ld a, $20
    push bc
    call UiPutChar
    pop bc
    dec b
    jr nz, .cell
    pop bc
    ld e, b
    ld d, 0
    ld hl, wUiDirty
    add hl, de
    ld a, 1
    ld [hl], a
    ret

; HL = a value: prints it in decimal without leading zeros.
UiPutNum:
    xor a
    ld [wUiStarted], a
    ld de, UiPowers
    ld a, 5
    ld [wUiDigits], a
.power:
    ld a, [de]
    ld c, a
    inc de
    ld a, [de]
    ld b, a
    inc de
    push de
    ld d, 0                     ; the digit
.sub:
    ld a, l
    sub c
    ld e, a
    ld a, h
    sbc b
    jr c, .digit
    ld h, a
    ld l, e
    inc d
    jr .sub
.digit:
    ld a, d
    or a
    jr nz, .show
    ld a, [wUiStarted]
    or a
    jr nz, .show
    ld a, [wUiDigits]
    cp 1
    jr nz, .skip                ; the last digit always shows
.show:
    ld a, 1
    ld [wUiStarted], a
    ld a, d
    add $30
    push hl
    call UiPutChar
    pop hl
.skip:
    pop de
    ld a, [wUiDigits]
    dec a
    ld [wUiDigits], a
    jr nz, .power
    ret

UiPowers:
    dw 10000, 1000, 100, 10, 1

; ---------------------------------------------------------------------------
; Pages and rows

; HL = the current page's row table; A = its row count.
UiPageRows:
    ld a, [wUiPage]
    add a
    ld e, a
    add a
    add e                       ; 6 a page
    ld e, a
    ld d, 0
    ld hl, UiPageTab
    add hl, de
    ld a, [hl+]                 ; title
    ld e, a
    ld a, [hl+]
    ld d, a
    ld a, [hl+]                 ; rows
    ld c, a
    ld a, [hl+]
    ld b, a
    ld a, [hl]                  ; count
    ld [wUiRows], a
    ld h, b
    ld l, c
    ret                         ; DE = title, HL = rows

; HL = the descriptor of row A of the current page.
UiDescOf:
    push af
    call UiPageRows
    pop af
    ld e, a
    ld d, 0
    ld c, ROW_LEN
    ld b, 0
    or a
    ret z
.mul:
    add hl, bc
    dec e
    jr nz, .mul
    ret

; Draws everything: the header, the rows, the footer; flags every row.
UiDrawAll:
    xor a
    ld [wUiInv], a
    ld b, 0
.clear:
    push bc
    call UiClearRow
    pop bc
    inc b
    ld a, b
    cp UI_ROWS
    jr nz, .clear
    ld b, 0
    ld c, 1
    call UiAt
    call UiPageRows
    ld h, d
    ld l, e
    call UiPutStr
    ld b, 0
    ld c, 17
    call UiAt
    ld a, [wUiPage]
    add $31
    call UiPutChar
    ld a, $2F
    call UiPutChar
    ld a, $30 + PAGES
    call UiPutChar
    ld b, STATUS_ROW
    ld c, 1
    call UiAt
    ld hl, StrFooter
    call UiPutStr
    call UiDrawNote
.rows:
    xor a
.row:
    push af
    call UiDrawRow
    pop af
    inc a
    ld hl, wUiRows
    cp [hl]
    jr nz, .row
    ret

; The line above the footer: why a bake would not run, or that A plays the baked sound.
UiDrawNote:
    ld a, [wUiErr]
    or a
    ld hl, StrRefused
    jr nz, .show
    ld a, [wUiBaked]
    or a
    ret z
    ld hl, StrBakedNote
.show:
    push hl
    xor a
    ld [wUiInv], a
    ld b, STATUS_ROW - 1
    call UiClearRow
    ld b, STATUS_ROW - 1
    ld c, 1
    call UiAt
    pop hl
    jp UiPutStr

; Draws parameter row A of the current page (inverse when it is the cursor's).
UiDrawRow:
    ld [wUiCnt], a
    ld hl, wUiRow
    cp [hl]
    ld a, 0
    jr nz, .inv
    inc a
.inv:
    ld [wUiInv], a
    ld a, [wUiCnt]
    add FIRST_ROW
    ld b, a
    push bc
    call UiClearRow
    pop bc
    ld c, 1
    call UiAt
    ld a, [wUiCnt]
    call UiDescOf
    ld a, l
    ld [wUiDesc], a
    ld a, h
    ld [wUiDesc + 1], a
    ld a, [hl+]
    ld e, a
    ld a, [hl+]
    ld d, a
    ld h, d
    ld l, e
    call UiPutStr
    ld a, [wUiCnt]
    add FIRST_ROW
    ld b, a
    ld c, 11
    call UiAt
    call UiAddrOf               ; wUiAddr = the value's address
    ld hl, wUiDesc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    inc hl
    inc hl
    ld a, [hl]                  ; the format
    and $7F
    cp F_ENVSEL
    jr z, .envsel
    cp F_NOTE
    jr z, .note
    push af
    call UiReadValue            ; HL = the value (signed 16)
    pop af
    cp F_SIGNED
    jr z, .signed
    cp F_MS
    jr z, .ms
    jp UiPutNum
.signed:
    bit 7, h
    jr z, .plus
    ld a, l                     ; HL = 0 - value
    cpl
    ld l, a
    ld a, h
    cpl
    ld h, a
    inc hl
    ld a, $2D
    jr .sign
.plus:
    ld a, $2B
.sign:
    push hl
    call UiPutChar
    pop hl
    jp UiPutNum
.ms:
    srl h                       ; samples / 8 is milliseconds, near enough
    rr l
    srl h
    rr l
    srl h
    rr l
    push hl
    call UiPutNum
    pop hl
    ld hl, StrMs
    jp UiPutStr
.envsel:
    ld a, [wUiEnv]
    ld e, a
    add a
    add a
    add a                       ; 8 a name
    ld e, a
    ld d, 0
    ld hl, StrEnvNames
    add hl, de
    jp UiPutStr
.note:
    call UiReadValue            ; L = the note index
    ld a, l
    ld c, 0                     ; the octave
.oct:
    cp 12
    jr c, .named
    sub 12
    inc c
    jr .oct
.named:
    add a
    ld e, a
    ld d, 0
    ld hl, UiNoteNames
    add hl, de
    ld a, [hl+]
    push hl
    push bc
    call UiPutChar
    pop bc
    pop hl
    ld a, [hl]
    cp $20
    jr z, .digit
    push bc
    call UiPutChar
    pop bc
.digit:
    ld a, c
    add $31
    jp UiPutChar

; wUiAddr = the address of the current descriptor's value.
UiAddrOf:
    ld hl, wUiDesc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    inc hl
    inc hl
    ld a, [hl+]                 ; the format
    ld b, a
    ld a, [hl+]
    ld e, a
    ld a, [hl]
    ld d, a
    bit 7, b
    jr z, .store
    ld a, [wUiEnv]              ; an offset into the selected envelope
    add a
    ld l, a
    ld h, 0
    ld bc, UiEnvBase
    add hl, bc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    add hl, de
    ld d, h
    ld e, l
.store:
    ld a, e
    ld [wUiAddr], a
    ld a, d
    ld [wUiAddr + 1], a
    ret

; HL = the value at wUiAddr, by the descriptor's format (signed 16).
UiReadValue:
    ld hl, wUiDesc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    inc hl
    inc hl
    ld a, [hl]
    and $7F
    ld b, a
    ld a, [wUiAddr]
    ld l, a
    ld a, [wUiAddr + 1]
    ld h, a
    ld a, [hl+]
    ld e, a
    ld a, b
    cp F_NUM16
    jr z, .wide
    cp F_MS
    jr z, .wide
    cp F_SIGNED
    jr z, .signed
    ld h, 0
    ld l, e
    ret
.signed:
    ld l, e
    ld h, 0
    bit 7, e
    ret z
    ld h, $FF
    ret
.wide:
    ld a, [hl]
    ld h, a
    ld l, e
    ret

; ---------------------------------------------------------------------------
; Copying rows to VRAM

UiFlush:
    ld a, FLUSH_ROWS
    ld [wUiFlushN], a
    xor a
    ld [wUiFlushRow], a
.row:
    ld a, [wUiFlushRow]
    ld e, a
    ld d, 0
    ld hl, wUiDirty
    add hl, de
    ld a, [hl]
    or a
    jr z, .next
    xor a
    ld [hl], a
    ld h, 0                     ; dst = $9800 + row * 32
    ld l, e
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    ld a, h
    add $98
    ld h, a
    push hl
    ld h, 0                     ; src = wShadow + row * 20
    ld l, e
    add hl, hl
    add hl, hl
    ld d, h
    ld e, l
    add hl, hl
    add hl, hl
    add hl, de
    ld de, wShadow
    add hl, de
    pop de
    ld b, UI_COLS
.copy:
    ld a, [hl+]
    ld [de], a
    inc e
    dec b
    jr nz, .copy
    ld a, [wUiFlushN]
    dec a
    ld [wUiFlushN], a
    ret z
.next:
    ld a, [wUiFlushRow]
    inc a
    ld [wUiFlushRow], a
    cp UI_ROWS
    jr nz, .row
    ret

; ---------------------------------------------------------------------------
; Input

; A = the buttons held: bit 0 Right, 1 Left, 2 Up, 3 Down, 4 A, 5 B, 6 Select, 7 Start.
UiReadKeys:
    ld a, $20
    ldh [rP1], a
    ldh a, [rP1]
    ldh a, [rP1]
    ldh a, [rP1]
    cpl
    and $0F
    ld b, a
    ld a, $10
    ldh [rP1], a
    ldh a, [rP1]
    ldh a, [rP1]
    ldh a, [rP1]
    cpl
    and $0F
    swap a
    or b
    ld b, a
    ld a, $30
    ldh [rP1], a
    ld a, b
    ret

UiInput:
    call UiReadKeys
    ld c, a                     ; held
    ld a, [wUiPrev]
    cpl
    and c
    ld b, a                     ; newly pressed
    ld a, c
    ld [wUiPrev], a
    ld a, c
    and $0F
    jr z, .release
    ld a, [wUiHold]             ; a direction held: after 20 frames it repeats every 4th
    inc a
    ld [wUiHold], a
    cp 20
    jr c, .keys
    and 3
    jr nz, .keys
    ld a, c
    and $0F
    or b
    ld b, a
    jr .keys
.release:
    xor a
    ld [wUiHold], a
.keys:
    bit 3, b
    jp nz, UiDown
    bit 2, b
    jp nz, UiUp
    bit 0, b
    jp nz, UiRight
    bit 1, b
    jp nz, UiLeft
    bit 6, b
    jp nz, UiPage
    bit 4, b
    jr nz, .hear
    bit 7, b
    ret z
    ld hl, StrBaking            ; START: the full bake, then the baked chord plays
    call UiStatus
    ld b, 12
    ld hl, UiRun
    jp ToBank15
.hear:
    ld a, [wUiBaked]
    or a
    jr z, .preview
    ld hl, StrPlaying           ; nothing changed since the full bake: play it (no new bake)
    call UiStatus
    ld a, 12
    ld [wMode], a
    ld hl, PlayBaked
    jp ToBank1
.preview:
    ld hl, StrHearing
    call UiStatus
    ld b, 10
    ld hl, UiRun
    jp ToBank15

; The cursor moves: the row it leaves and the one it reaches are redrawn.
UiUp:
    ld a, [wUiRow]
    or a
    jr nz, .up
    ld a, [wUiRows]
.up:
    dec a
    jr UiMove
UiDown:
    ld a, [wUiRow]
    inc a
    ld hl, wUiRows
    cp [hl]
    jr c, UiMove
    xor a
UiMove:
    ld c, a
    ld a, [wUiRow]
    ld b, a
    ld a, c
    ld [wUiRow], a
    ld a, b
    call UiDrawRow
    ld a, [wUiRow]
    jp UiDrawRow

; Shows the string HL on the line above the footer, now: the bake and the stream take the screen from here.
UiStatus:
    push hl
    ld a, 1
    ld [wUiInv], a
    ld b, STATUS_ROW - 1
    call UiClearRow
    ld b, STATUS_ROW - 1
    ld c, 1
    call UiAt
    pop hl
    call UiPutStr
    xor a
    ld [wUiInv], a
    call UiWaitVBlank
    jp UiFlush

UiPage:
    ld a, [wUiPage]
    inc a
    cp PAGES
    jr c, .set
    xor a
.set:
    ld [wUiPage], a
    xor a
    ld [wUiRow], a
    jp UiDrawAll

UiLeft:
    ld de, -1
    jr UiChange
UiRight:
    ld de, 1
; DE = the direction (+1 or -1): the value of the cursor's row moves by its step (the coarse step with B held), clamped.
UiChange:
    push de
    ld a, [wUiRow]
    call UiDescOf
    ld a, l
    ld [wUiDesc], a
    ld a, h
    ld [wUiDesc + 1], a
    call UiAddrOf
    call UiReadValue
    push hl                     ; the value
    ld hl, wUiDesc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    ld de, 9                    ; the step is at +9, the coarse step at +11
    ld a, [wUiPrev]
    bit 5, a
    jr z, .fine
    ld de, 11
.fine:
    add hl, de
    ld a, [hl+]
    ld e, a
    ld d, [hl]                  ; DE = the step
    pop hl                      ; the value
    pop bc                      ; the direction
    bit 7, b
    jr z, .plus
    ld a, 0                     ; DE = -DE
    sub e
    ld e, a
    ld a, 0
    sbc d
    ld d, a
.plus:
    add hl, de                  ; the new value
    push hl
    ld hl, wUiDesc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    ld de, 5
    add hl, de
    ld a, [hl+]                 ; min
    ld e, a
    ld a, [hl+]
    ld d, a
    ld a, [hl+]                 ; max
    ld c, a
    ld a, [hl]
    ld b, a
    pop hl
    ld a, h                     ; clamp as signed numbers: flip each sign bit, compare unsigned, flip back
    xor $80
    ld h, a
    ld a, d
    xor $80
    ld d, a
    ld a, b
    xor $80
    ld b, a
    ld a, l
    sub e
    ld a, h
    sbc d
    jr nc, .aboveMin
    ld h, d
    ld l, e
    jr .flip
.aboveMin:
    ld a, c
    sub l
    ld a, b
    sbc h
    jr nc, .flip
    ld h, b
    ld l, c
.flip:
    ld a, h
    xor $80
    ld h, a
    push hl
    ld hl, wUiDesc
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    inc hl
    inc hl
    ld a, [hl]
    and $7F
    ld b, a
    ld a, [wUiAddr]
    ld e, a
    ld a, [wUiAddr + 1]
    ld d, a
    pop hl
    ld a, l
    ld [de], a
    ld a, b
    cp F_NUM16
    jr z, .wide
    cp F_MS
    jr nz, .done
.wide:
    inc de
    ld a, h
    ld [de], a
.done:
    ld a, [wUiBaked]            ; the patch is no longer the one the slot holds
    or a
    jr z, .still
    xor a
    ld [wUiBaked], a
    ld [wUiInv], a
    ld b, STATUS_ROW - 1
    call UiClearRow             ; the note under the rows goes
.still:
    ld a, [wUiPage]
    cp 1
    jp z, UiDrawAll             ; the envelope selector changes every row of its page
    ld a, [wUiRow]
    jp UiDrawRow

; ---------------------------------------------------------------------------
; Data

UiEnvBase:                      ; the four envelopes: V1 amp, V1 index, V2 amp, V2 index
    dw wBPatch + 5, wBPatch + 12, wBPatch + 23, wBPatch + 30

UiNoteNames:
    db "C ", "C#", "D ", "D#", "E ", "F ", "F#", "G ", "G#", "A ", "A#", "B "

StrEnvNames:
    db "V1 AMP", 0, 0
    db "V1 IDX", 0, 0
    db "V2 AMP", 0, 0
    db "V2 IDX", 0, 0

StrSound:   db "SOUND", 0
StrEnv:     db "ENVELOPE", 0
StrChord:   db "CHORD", 0
StrFooter:  db "A HEAR START BAKE", 0
StrRefused: db "PATCH REFUSED", 0
StrMs:      db " MS", 0
StrBaking:  db "BAKING  B CANCEL", 0
StrHearing: db "PREVIEW", 0
StrPlaying: db "PLAYING THE BAKE", 0
StrBakedNote: db "BAKED  A PLAYS IT", 0

MACRO ROW                       ; label, format, address, min, max, step, coarse
    dw \1
    db \2
    dw \3, \4, \5, \6, \7
ENDM

L_Voices:   db "VOICES", 0
L_V1Mult:   db "V1 MULT", 0
L_V1Div:    db "V1 DIV", 0
L_V1Index:  db "V1 INDEX", 0
L_V1Detune: db "V1 DETUNE", 0
L_V2Mult:   db "V2 MULT", 0
L_V2Div:    db "V2 DIV", 0
L_V2Index:  db "V2 INDEX", 0
L_V2Detune: db "V2 DETUNE", 0
L_Envelope: db "ENVELOPE", 0
L_Attack:   db "ATTACK", 0
L_Decay:    db "DECAY", 0
L_Sustain:  db "SUSTAIN", 0
L_Release:  db "RELEASE", 0
L_Root:     db "ROOT", 0
L_Notes:    db "NOTES", 0
L_Note1:    db "NOTE 1", 0
L_Note2:    db "NOTE 2", 0
L_Note3:    db "NOTE 3", 0

SoundRows:
    ROW L_Voices, F_NUM8, wBPatch, 1, 2, 1, 1
    ROW L_V1Mult, F_NUM8, wBPatch + 1, 1, 31, 1, 4
    ROW L_V1Div, F_NUM8, wBPatch + 2, 1, 15, 1, 4
    ROW L_V1Index, F_NUM8, wBPatch + 3, 0, 255, 1, 10
    ROW L_V1Detune, F_SIGNED, wBPatch + 4, -12, 12, 1, 6
    ROW L_V2Mult, F_NUM8, wBPatch + 19, 1, 31, 1, 4
    ROW L_V2Div, F_NUM8, wBPatch + 20, 1, 15, 1, 4
    ROW L_V2Index, F_NUM8, wBPatch + 21, 0, 255, 1, 10
    ROW L_V2Detune, F_SIGNED, wBPatch + 22, -12, 12, 1, 6

EnvRows:
    ROW L_Envelope, F_ENVSEL, wUiEnv, 0, 3, 1, 1
    ROW L_Attack, F_MS | F_ENVREL, 0, 16, 16000, 80, 800
    ROW L_Decay, F_MS | F_ENVREL, 2, 16, 16000, 80, 800
    ROW L_Sustain, F_NUM8 | F_ENVREL, 4, 0, 255, 5, 25
    ROW L_Release, F_MS | F_ENVREL, 5, 16, 16000, 80, 800

ChordRows:
    ROW L_Root, F_NOTE, wBTonic, 0, 84, 1, 12
    ROW L_Notes, F_NUM8, wBNotes, 1, 3, 1, 1
    ROW L_Note1, F_SIGNED, wBOffs, -24, 24, 1, 12
    ROW L_Note2, F_SIGNED, wBOffs + 1, -24, 24, 1, 12
    ROW L_Note3, F_SIGNED, wBOffs + 2, -24, 24, 1, 12

UiPageTab:                      ; title, rows, row count, pad
    dw StrSound, SoundRows
    db 9, 0
    dw StrEnv, EnvRows
    db 5, 0
    dw StrChord, ChordRows
    db 5, 0
