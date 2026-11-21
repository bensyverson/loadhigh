; A `say` in a message box declared in a variable font (ldh-interp
; vartype.rs ▸ Typer, say.rs ▸ var_step; 05 ▸ Variable fonts), stepped by
; textwait.asm's SayStep once the page's rows are blanked to the blank
; tile. ldh-gb embeds this, and defines TEXT_VAR, wVarType and VT_OWNED
; (text_waits.rs), in a program with such a say.
;
; Each letter's glyph (its width and its 8 rows, masked to the width) is
; ORed into the line's tiles in wVarType's buffer at the pen, replacing
; exactly its own columns (gbcli's layout rule 4), and the pen moves on by
; the width. Each tick the letters go in order while their charges fit the
; tick's share (B − H less the tick's group, TwLeft; unbounded in a tick
; the display-off flush lands, TwFree): a tile new to the tick 16 + E, the
; line's newly reached map cells a byte each, E more for the first. Then
; each line's touched tiles are queued as 16-byte entries of tile data at
; $8000 + 16 × tile, and after them its newly reached cells as one map
; write (Revision 1156), so a cell never shows an owned tile before the
; tick that draws it. Line i of the page owns tiles VT_OWNED + 20i on; ▼
; is typed at `max` at column 19's left edge of the last row once the
; page's letters are, and then the page waits for A as a fixed say's does.
;
; The buffer holds the line being typed of the state whose pointer
; VB_OWNER keeps; a step of another say redraws it from that line's
; letters typed so far, so two says typing at once agree with the
; interpreter, which gives each its own tiles.

; The state's bytes past a say's (a say in a variable font has no menu).
DEF VT_PEN EQU 12       ; the pen, in pixels from the box row's left edge
DEF VT_MAPPED EQU 13    ; the line's tiles whose map cells point at them: those before this
DEF VT_MORE EQU 14      ; 1 while ▼ is typed, the page's letters done

; The descriptor's bytes past a say's (text_waits.rs ▸ var_say).
DEF VD_FONT EQU 17      ; dw the font's glyphs: db width, 8 rows a glyph
DEF VD_MORE EQU 19      ; db ▼'s glyph

DEF VT_TEXT_PX EQU 8    ; a page line's pen: column 1's left edge
DEF VT_MORE_PX EQU 152  ; ▼'s: column 19's
DEF VT_TILES EQU 21     ; the buffer's tiles (a line needs 20)

; wVarType (ldh-ir lir::VAR_TYPE_BYTES).
DEF VB_BUF EQU wVarType         ; 8 rows a tile, tile-major, 1bpp
DEF VB_OWNER EQU wVarType + 168 ; dw the state whose line the buffer holds
DEF VB_LEFT EQU wVarType + 170  ; the share left this step
DEF VB_FREE EQU wVarType + 171  ; nonzero when nothing bounds the step
DEF VB_SEG EQU wVarType + 172   ; 1 once the line queues in this step
DEF VB_TILES EQU wVarType + 173 ; 1 once it touched a tile in this step
DEF VB_LO EQU wVarType + 174    ; the tiles touched, first
DEF VB_HI EQU wVarType + 175    ; and last
DEF VB_MFROM EQU wVarType + 176 ; the map cells newly reached, from
DEF VB_MTO EQU wVarType + 177   ; and to (exclusive)
DEF VB_CELL EQU wVarType + 178  ; dw the line's row's first cell
DEF VB_LET EQU wVarType + 180   ; dw its letters
DEF VB_N EQU wVarType + 182     ; how many
DEF VB_OWN EQU wVarType + 183   ; the tile its column 0 owns
DEF VB_W EQU wVarType + 184     ; the letter's width
DEF VB_ROWS EQU wVarType + 185  ; dw its rows
DEF VB_T0 EQU wVarType + 187    ; the tiles it touches, first
DEF VB_T1 EQU wVarType + 188    ; and last
; wVarType + 189 and + 190 are spare.
DEF VB_RPEN EQU wVarType + 191  ; the pen as the buffer is redrawn
DEF VB_NL EQU wVarType + 192    ; the lines the step types

SECTION "textvar.asm:@LINE@:typer", ROM0

; One step of the say, its rows blanked (say.rs ▸ var_step): the page's
; letters, then ▼, after which the page waits for A. Out: A = 0.
VarStep:
	call VtOwn
	ld a, [wTwCur + VT_MORE]
	and a
	jr nz, .more
	call VtType
	call VtDone
	jr nz, .wait
	ld a, 1
	ld [wTwCur + VT_MORE], a
	xor a
	ld [wTwCur + TW_LINE], a
	ld a, VT_MORE_PX
	call VtBegin
.more
	call VtType
	call VtDone
	jr nz, .wait
	call TwMark
	ld a, 1
	ld [wTwCur + TW_WAITING], a
.wait
	xor a
	ret

; A page starts: the typer at its first line's first letter.
VtPage:
	xor a
	ld [wTwCur + VT_MORE], a
	ld a, VT_TEXT_PX
	; fall through
; A = the pen: a line begins (vartype.rs ▸ begin_line), its buffer blank
; and this state's.
VtBegin:
	ld [wTwCur + VT_PEN], a
	srl a
	srl a
	srl a
	ld [wTwCur + VT_MAPPED], a
	xor a
	ld [wTwCur + TW_COL], a
VtClear:
	ld hl, VB_BUF
	ld b, VT_TILES
	xor a
.zero
	REPT 8
	ld [hl+], a
	ENDR
	dec b
	jr nz, .zero
	ld a, [wTwState]
	ld [VB_OWNER], a
	ld a, [wTwState + 1]
	ld [VB_OWNER + 1], a
	ret

; The buffer made this state's line as typed so far, if it holds another's.
VtOwn:
	ld a, [VB_OWNER]
	ld b, a
	ld a, [wTwState]
	cp b
	jr nz, .redo
	ld a, [VB_OWNER + 1]
	ld b, a
	ld a, [wTwState + 1]
	cp b
	ret z
.redo
	call VtClear
	call VtLines
	ld b, a
	ld a, [wTwCur + TW_LINE]
	cp b
	ret nc
	call VtLine
	ld a, [wTwCur + VT_MORE]
	and a
	ld a, VT_TEXT_PX
	jr z, .pen
	ld a, VT_MORE_PX
.pen
	ld [VB_RPEN], a
	ld c, 0
.letter
	ld a, [wTwCur + TW_COL]
	cp c
	ret z
	push bc
	ld a, c
	call VtGlyph
	ld a, [VB_RPEN]
	call VtDraw
	ld a, [VB_W]
	ld b, a
	ld a, [VB_RPEN]
	add b
	ld [VB_RPEN], a
	pop bc
	inc c
	jr .letter

; A = the lines the typer types: the page's, or ▼'s one. BC, DE kept.
VtLines:
	ld a, [wTwCur + VT_MORE]
	and a
	ld a, 1
	ret nz
	push hl
	call SayPage
	pop hl
	ret

; A = a line's index: its row's first cell, letters, count and first owned
; tile into VB_CELL, VB_LET, VB_N and VB_OWN. BC, DE, HL kept.
VtLine:
	push bc
	push de
	push hl
	ld d, a
	ld a, [wTwCur + VT_MORE]
	and a
	jr nz, .more
	ld a, d
	push de
	call SayLine            ; BC = the cell, HL = the letters, E = how many
	ld a, e
	pop de
	jr .put
.more
	ld a, SD_ROWS
	call TwD
	ld a, [hl]
	dec a
	ld d, a                 ; D = the last row
	add a
	ld c, a
	ld b, 0
	ld a, SD_ROWP
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	add hl, bc
	ld a, [hl+]
	ld c, a
	ld b, [hl]
	ld a, VD_MORE
	call TwD                ; HL = ▼'s one letter
	ld a, 1
.put
	ld [VB_N], a
	ld a, c
	ld [VB_CELL], a
	ld a, b
	ld [VB_CELL + 1], a
	ld a, l
	ld [VB_LET], a
	ld a, h
	ld [VB_LET + 1], a
	ld a, d                 ; VB_OWN = VT_OWNED + 20 × the line
	add a
	add a
	ld e, a
	add a
	add a
	add e
	add VT_OWNED
	ld [VB_OWN], a
	pop hl
	pop de
	pop bc
	ret

; z when every letter is typed (vartype.rs ▸ done): the line's from its
; next one on, and every later line's.
VtDone:
	call VtLines
	ld b, a
	ld a, [wTwCur + TW_LINE]
	cp b
	jr nc, .yes
	ld c, a
	call VtLine
	ld a, [VB_N]
	ld d, a
	ld a, [wTwCur + TW_COL]
	cp d
	jr c, .no
.later
	inc c
	ld a, c
	cp b
	jr nc, .yes
	call VtLine
	ld a, [VB_N]
	and a
	jr z, .later
.no
	or 1
	ret
.yes
	xor a
	ret

; A = a letter's index in the line (VB_LET): its width and rows into VB_W
; and VB_ROWS.
VtGlyph:
	ld e, a
	ld d, 0
	ld a, [VB_LET]
	ld l, a
	ld a, [VB_LET + 1]
	ld h, a
	add hl, de
	ld e, [hl]
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, hl
	add hl, hl
	add hl, de
	ld d, h
	ld e, l                 ; DE = 9 × the glyph
	ld a, VD_FONT
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	add hl, de
	ld a, [hl+]
	ld [VB_W], a
	ld a, l
	ld [VB_ROWS], a
	ld a, h
	ld [VB_ROWS + 1], a
	ret

; A = the pen: the letter (VB_W, VB_ROWS) drawn into the buffer there
; (vartype.rs ▸ draw). A line's buffer starts blank and its pen only moves
; right, so the columns from the pen on are blank: replacing the glyph's
; own columns is ORing its rows in, and a blank row draws nothing.
;
; Each of the pen's 8 offsets in its tile has its own drawer (VtDrawAt),
; entered once a letter, its turn and masks fixed: no loop turns a row.
; The tile after the pen's is blank too, so a row's spill is stored, not
; ORed, and a glyph that stays in its tile skips it.
VtDraw:
	ld b, a
	ld a, [VB_W]
	and a
	ret z
	ld a, b
	and 7
	add a
	add LOW(VtDrawAt)
	ld l, a
	adc HIGH(VtDrawAt)
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	push hl                 ; the drawer, which the ret below enters
	ld a, b
	and $F8
	add LOW(VB_BUF)
	ld l, a
	adc HIGH(VB_BUF)
	sub l
	ld h, a                 ; HL = the pen's tile's first row
	ld a, [VB_ROWS]
	ld e, a
	ld a, [VB_ROWS + 1]
	ld d, a                 ; DE = the glyph's rows
	ld b, 8
	ret

VtDrawAt:
	dw VtDraw0, VtDraw1, VtDraw2, VtDraw3
	dw VtDraw4, VtDraw5, VtDraw6, VtDraw7

; A turned right by \1 (0 to 7), the shortest way.
MACRO VT_TURN
	IF (\1) == 4
		swap a
	ELIF (\1) < 4
		REPT \1
			rrca
		ENDR
	ELSE
		REPT 8 - (\1)
			rlca
		ENDR
	ENDC
ENDM

; The drawer for a pen \1 (1 to 7) pixels into its tile. In: HL = the
; tile's first row, DE = the glyph's rows, B = 8.
MACRO VT_DRAWER
VtDraw\1:
.left\@
	ld a, [de]
	inc de
	VT_TURN \1
	and $FF >> (\1)
	or [hl]
	ld [hl+], a
	dec b
	jr nz, .left\@
	ld a, [VB_W]
	cp 9 - (\1)
	ret c                   ; it stays in its tile
	ld a, e
	sub 8
	ld e, a
	jr nc, .back\@
	dec d
.back\@
	ld b, 8                 ; HL = the next tile's first row
.right\@
	ld a, [de]
	inc de
	VT_TURN \1
	and LOW(~($FF >> (\1)))
	ld [hl+], a
	dec b
	jr nz, .right\@
	ret
ENDM

; At a tile's left edge the whole tile is blank: the rows are stored.
VtDraw0:
	ld a, [de]
	inc de
	ld [hl+], a
	dec b
	jr nz, VtDraw0
	ret
	VT_DRAWER 1
	VT_DRAWER 2
	VT_DRAWER 3
	VT_DRAWER 4
	VT_DRAWER 5
	VT_DRAWER 6
	VT_DRAWER 7

; A = what the letter (VB_W at the pen) adds to the step's charge (vartype.rs
; ▸ cost); its tiles into VB_T0 and VB_T1.
VtCost:
	ld a, [VB_W]
	and a
	ret z
	ld b, a
	ld a, [wTwCur + VT_PEN]
	ld c, a
	srl a
	srl a
	srl a
	ld [VB_T0], a
	ld a, c
	add b
	dec a
	srl a
	srl a
	srl a
	ld [VB_T1], a
	ld a, [VB_TILES]        ; the first tile the step has not touched
	and a
	ld a, [VB_T0]
	jr z, .first
	ld a, [VB_HI]
	inc a
	ld b, a
	ld a, [VB_T0]
	cp b
	jr nc, .first
	ld a, b
.first
	ld b, a
	ld a, [VB_T1]
	inc a
	sub b
	ld c, 0
	jr z, .map
	jr c, .map
	ld b, a
	xor a
.tile
	add 16 + DRAIN_E
	dec b
	jr nz, .tile
	ld c, a
.map
	ld a, [wTwCur + VT_MAPPED]
	ld b, a
	ld a, [VB_T1]
	cp b
	jr c, .out              ; no cell newly reached
	inc a
	sub b
	add c
	ld c, a
	ld a, [VB_SEG]          ; E more where the cells start the line's write
	and a
	jr z, .open
	ld a, [VB_MFROM]
	ld b, a
	ld a, [VB_MTO]
	cp b
	jr nz, .out
.open
	ld a, c
	add DRAIN_E
	ld c, a
.out
	ld a, c
	ret

; This step's letters (vartype.rs ▸ Typer::step): once the countdown has
; run out, the next one, or at `max` (and for ▼) as many as the share
; holds; each line's writes queued as it ends or as the step does.
VtType:
	ld a, [wTwCur + VT_MORE]
	and a
	jr nz, .go
	ld a, [wTwCur + TW_EVERY]
	and a
	jr z, .go
	ld a, [wTwCur + TW_COUNT]
	and a
	jr z, .go
	dec a
	ld [wTwCur + TW_COUNT], a
	ret
.go
	xor a
	ld [VB_SEG], a
	ld [VB_TILES], a
	call TwFree
	ld [VB_FREE], a
	call TwLeft
	ld [VB_LEFT], a
	call VtLines
	ld [VB_NL], a
.line
	ld a, [VB_NL]
	ld b, a
	ld a, [wTwCur + TW_LINE]
	cp b
	jp nc, VtFlush
	call VtLine             ; once a line, not a letter
.loop
	ld a, [VB_N]
	ld b, a
	ld a, [wTwCur + TW_COL]
	cp b
	jr c, .letter
	call VtFlush            ; the line is typed: its writes, then the next
	xor a
	ld [VB_SEG], a
	ld [VB_TILES], a
	ld hl, wTwCur + TW_LINE
	inc [hl]
	ld a, VT_TEXT_PX
	call VtBegin
	jp .line
.letter
	call VtGlyph
	call VtCost
	ld b, a
	ld a, [VB_FREE]
	and a
	jr nz, .fits
	ld a, [VB_LEFT]
	cp b
	jp c, VtFlush           ; it waits for a tick with room
	sub b
	ld [VB_LEFT], a
.fits
	ld a, [VB_W]
	and a
	jr z, .typed
	ld a, [wTwCur + VT_PEN]
	call VtDraw
	ld a, [VB_SEG]
	and a
	jr nz, .seg
	inc a
	ld [VB_SEG], a
	ld a, [wTwCur + VT_MAPPED]
	ld [VB_MFROM], a
	ld [VB_MTO], a
.seg
	ld a, [VB_TILES]
	and a
	jr nz, .hi
	inc a
	ld [VB_TILES], a
	ld a, [VB_T0]
	ld [VB_LO], a
.hi
	ld a, [VB_T1]
	ld [VB_HI], a
	ld b, a
	ld a, [wTwCur + VT_MAPPED]
	ld c, a
	ld a, b
	cp c
	jr c, .pen
	inc a
	ld [wTwCur + VT_MAPPED], a
	ld [VB_MTO], a
.pen
	ld a, [VB_W]
	ld b, a
	ld a, [wTwCur + VT_PEN]
	add b
	ld [wTwCur + VT_PEN], a
.typed
	ld hl, wTwCur + TW_COL
	inc [hl]
	ld a, [wTwCur + VT_MORE]
	and a
	jp nz, .loop
	ld a, [wTwCur + TW_EVERY]
	and a
	jp z, .loop
	dec a
	ld [wTwCur + TW_COUNT], a
	; fall through: one letter a step
; The step's writes of the line (vartype.rs ▸ flush): each tile it
; touched, as the letters left it, then its newly reached map cells.
VtFlush:
	ld a, [VB_SEG]
	and a
	ret z
	ld a, [VB_TILES]
	and a
	jr z, .map
	ld a, [VB_LO]
	ld c, a
.tile
	push bc
	call VtTile
	pop bc
	ld a, [VB_HI]
	cp c
	jr z, .map
	inc c
	jr .tile
.map
	ld a, [VB_MFROM]
	ld c, a
	ld a, [VB_MTO]
	sub c
	ret z
	ld b, a
	ld a, [VB_OWN]
	add c
	ld hl, wTextBuf
.cell
	ld [hl+], a
	inc a
	dec b
	jr nz, .cell
	ld a, l
	ldh [hTextPtr], a
	ld a, h
	ldh [hTextPtr + 1], a
	ld a, [VB_CELL]
	add c
	ld c, a
	ld a, [VB_CELL + 1]
	adc 0
	ld b, a
	jr VtQueue

; C = a tile of the line: its 16 bytes of tile data queued, ink in both
; bit planes (shade 3, as the interpreter draws ink): the record
; QAppendEntry makes for 16 bytes (a tile's never cross a page, so
; TextQueue's is one entry), written from the buffer without wTextBuf.
; BC kept.
VtTile:
	call TwFlags
	bit 0, a
	call nz, TearOptIn
	ld a, REC_ENTRY + 16
	call QReserve           ; HL = the tail; BC, DE kept
	ld a, LOW(EntryCheck)
	ld [hl+], a
	ld a, HIGH(EntryCheck)
	ld [hl+], a
	ld a, 16 + DRAIN_E
	ld [hl+], a             ; the charge
	call AddCharge
	ld a, 16
	ld [hl+], a             ; padlen
	ld a, [VB_OWN]
	add c
	swap a
	ld d, a
	and $F0
	ld [hl+], a
	ld a, d
	and $0F
	or $80
	ld [hl+], a             ; the destination, $8000 + 16 × the tile
	ld a, LOW(CopyEven0 - 5 * 8)
	ld [hl+], a
	ld a, HIGH(CopyEven0 - 5 * 8)
	ld [hl+], a             ; the copier, for 16 bytes
	ld a, c
	add a
	add a
	add a
	add LOW(VB_BUF)
	ld e, a
	adc HIGH(VB_BUF)
	sub e
	ld d, a                 ; DE = the tile's rows
	REPT 8
	ld a, [de]
	inc de
	ld [hl+], a
	ld [hl+], a
	ENDR
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	ret

; BC = where wTextBuf's bytes go: queued, the group opted in to tearing
; when the site's writes are.
VtQueue:
	push bc
	call TwFlags
	pop bc
	bit 0, a
	jp z, TextQueue
	push bc
	call TearOptIn
	pop bc
	jp TextQueue
