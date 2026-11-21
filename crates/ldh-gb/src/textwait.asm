; The built-in text waits, `await say`, `dialog` and `menu` (04 §7 ▸ Fonts
; in text, §9; patterns.md Errata 111), stepped as the interpreter steps
; them (ldh-interp say.rs, menu.rs), each step a call of TwStep from the
; site's code in the tick of its `await` and in each later tick its trail
; runs. ldh-gb embeds this, and defines TEXT_WAITS and the scratch block's
; addresses (text_waits.rs), in a program with a text wait.
;
; A step works on a copy of its site's state in the scratch block
; (wTwCur), its descriptor (TwDesc_<site>, ROM) at wTwDesc and, for a menu
; or a dialog's choice, the menu's at wTwMenu. A tick's writes keep to the
; share of B the interpreter's Share gives (say.rs ▸ Share): B less H less
; what the tick's group holds, read live from hPendingCharge, each entry
; charged its length + E and E more where it crosses a page; nothing bounds
; it in a tick the display-off flush lands (hTickOff, or hCutPending once a
; cut or a scene change has armed one). A write is wTextBuf queued by
; TextQueue, as K9's.
;
; Whether a write has landed (▼ before A answers it; a menu's last write
; before its keys) is counted in records: hPublished is every record
; queued so far, a tick's added as it is published (TextMarks), and the
; records drained are hPublished − hDrainCount; a write's mark is
; hPublished just after its tick's records, set when that tick publishes
; (TW_MARKP), so it has landed once that many are drained.

; The state, TEXT_WAIT_STATE bytes (ldh-ir lir::TEXT_WAIT_STATE).
DEF TW_FRESH EQU 0      ; the step is the first, in the tick of the `await`
DEF TW_MODE EQU 1       ; 0 a say, 1 a menu (a dialog's choice too)
DEF TW_PAGE EQU 2
DEF TW_LINE EQU 3
DEF TW_COL EQU 4
DEF TW_EVERY EQU 5      ; ticks a letter; 0 for `max`
DEF TW_COUNT EQU 6      ; ticks before the next letter
DEF TW_CLEARED EQU 7    ; the page's box rows blanked so far
DEF TW_WAITING EQU 8    ; the page is typed and waits for A; 2 once the last page's A is taken and ▼ is yet to be blanked
DEF TW_MARK EQU 9       ; 2 bytes: the records drained when its write has landed
DEF TW_MARKP EQU 11     ; the mark is set when this tick publishes
DEF TW_CURSOR EQU 12    ; $FF for none
DEF TW_PEND EQU 13      ; 0 nothing to draw, 1 the first drawing, 2 a cursor move
DEF TW_PIDX EQU 14
DEF TW_FROM EQU 15
DEF TW_TO EQU 16
DEF TW_LAST EQU 17      ; a write was made (menu.rs ▸ last is Some)
DEF TW_TAG EQU 18       ; the menu's result: 0 .Pick(TW_INDEX), 1 .Back
DEF TW_INDEX EQU 19
DEF TW_STATE EQU 20

; A say's descriptor.
DEF SD_FLAGS EQU 1      ; bit 0 its writes opt in to tearing, bit 1 its pages are found at run time
DEF SD_EVERY EQU 2
DEF SD_ROWS EQU 3
DEF SD_ROWP EQU 4       ; dw each box row's first cell
DEF SD_BLANK EQU 6      ; dw the blank row's literal
DEF SD_MORE EQU 8       ; dw ▼'s cell
DEF SD_MORELIT EQU 10   ; dw ▼'s literal
DEF SD_PAGES EQU 12
DEF SD_PAGEP EQU 13     ; dw each page: db lines, then dw cell, dw literal a line
DEF SD_CHOICE EQU 15    ; dw 0, or a dialog's choice: dw cell, dw literal, its menu
DEF SD_DYN EQU 17       ; a say wrapped at run time: dw its page block
DEF SD_BUF EQU 19       ; dw its glyph buffer
DEF SD_TEXTROWS EQU 21  ; dw each box row's first text cell (column 1)

; A page block, in work RAM (ldh-ir lir::DYN_HEAD, DynSay).
DEF DY_LEN EQU 0        ; the text's glyphs
DEF DY_RESUME EQU 1     ; where the next page starts
DEF DY_N EQU 2          ; the lines on the current page
DEF DY_LAST EQU 3       ; 1 when the current page is the last
DEF DY_LINES EQU 4      ; a start in the buffer and a length, a line

; A menu's descriptor.
DEF MD_FLAGS EQU 1      ; bit 0 tear, 1 wrap, 2 across, 3 ▶ drawn, 4 drawn by its say
DEF MD_N EQU 2
DEF MD_START EQU 3      ; $FF for none
DEF MD_CELLS EQU 4      ; dw each item's cursor cell
DEF MD_ENABLED EQU 6    ; dw each item's enabled byte
DEF MD_MARK EQU 8       ; dw ▶'s literal
DEF MD_SPACE EQU 10     ; dw a blank glyph's literal
DEF MD_NW EQU 12
DEF MD_WRITES EQU 13    ; dw the first drawing: dw cell, dw literal a write

DEF PAD_A EQU 0
DEF PAD_B EQU 1
DEF PAD_RIGHT EQU 4
DEF PAD_LEFT EQU 5
DEF PAD_UP EQU 6
DEF PAD_DOWN EQU 7

SECTION "textwait.asm:@LINE@:hram", HRAM
hPublished:: dw         ; records queued so far, each tick's as it publishes
; wTwMarked, nonzero once a state is left with TW_MARKP set until
; TextMarks sets the marks, is WRAM's, which ldh-lower places (ldh-ir
; lir::Kernel::TextWait; patterns.md Errata 402): it is read once a
; publish.

SECTION "textwait.asm:@LINE@:steps", ROM0
; HL = a site's descriptor, BC = its state. Sets the state for its first
; step. DE kept.
TwStart:
	push de
	call TwEnter
	ld hl, wTwCur
	ld b, TW_STATE
	xor a
.zero
	ld [hl+], a
	dec b
	jr nz, .zero
	inc a
	ld [wTwCur + TW_FRESH], a
	ld a, [wTwDesc]
	ld l, a
	ld a, [wTwDesc + 1]
	ld h, a
	ld a, [hl]
	ld [wTwCur + TW_MODE], a
	and a
	jr nz, .menu
	ld a, SD_EVERY
	call TwD
	ld a, [hl]
	ld [wTwCur + TW_EVERY], a
	jr .out
.menu
	call TwMenuDesc
	call MenuInit
.out
	call TwLeave
	pop de
	ret

; HL = a site's descriptor, BC = its state: one step. Out: A = 1 when the
; wait ended in it, else 0. DE kept.
TwStep:
	push de
	call TwEnter
	ld a, [wTwCur + TW_MODE]
	and a
	jr nz, .menu
	call SayStep
	jr .out
.menu
	call TwMenuDesc
	call MenuStep
.out
	push af
	xor a
	ld [wTwCur + TW_FRESH], a
	call TwLeave
	pop af
	pop de
	ret

; Keeps HL and BC as the descriptor and state pointers, and copies the
; state in.
TwEnter:
	ld a, l
	ld [wTwDesc], a
	ld a, h
	ld [wTwDesc + 1], a
	ld a, c
	ld [wTwState], a
	ld a, b
	ld [wTwState + 1], a
	ld h, b
	ld l, c
	ld bc, wTwCur
	ld e, TW_STATE
.copy
	ld a, [hl+]
	ld [bc], a
	inc bc
	dec e
	jr nz, .copy
	ret

; Copies the state back, and tells TextMarks when it leaves a mark to set:
; this copy is the only write that sets a state's TW_MARKP, so TextMarks
; skips its loop over the sites while wTwMarked is clear.
TwLeave:
	ld a, [wTwState]
	ld c, a
	ld a, [wTwState + 1]
	ld b, a
	ld hl, wTwCur
	ld e, TW_STATE
.copy
	ld a, [hl+]
	ld [bc], a
	inc bc
	dec e
	jr nz, .copy
	ld a, [wTwCur + TW_MARKP]
	and a
	ret z
	ld [wTwMarked], a
	ret

; wTwMenu: a menu's descriptor, or a dialog's choice's (past its row's
; cell and literal). A, BC, HL die.
TwMenuDesc:
	ld a, [wTwDesc]
	ld l, a
	ld a, [wTwDesc + 1]
	ld h, a
	ld a, [hl]
	and a
	jr nz, .put
	ld a, SD_CHOICE
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld bc, 4
	add hl, bc
.put
	ld a, l
	ld [wTwMenu], a
	ld a, h
	ld [wTwMenu + 1], a
	ret

; A = an offset: HL = the say's (or menu's) descriptor + A. BC, DE kept.
TwD:
	ld hl, wTwDesc
	jr TwAt
; A = an offset: HL = the menu's descriptor + A. BC, DE kept.
TwM:
	ld hl, wTwMenu
TwAt:
	add [hl]
	inc hl
	ld h, [hl]
	ld l, a
	ret nc
	inc h
	ret

; A = a pointer table's offset in the menu's descriptor, L = an index:
; HL = the word the table's entry holds. BC, DE kept.
TwMWord:
	push de
	ld e, l
	call TwM
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the table
	ld d, 0
	sla e
	rl d
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	pop de
	ret

; The current descriptor's flags: the menu's in a menu.
TwFlags:
	ld a, [wTwCur + TW_MODE]
	and a
	ld a, SD_FLAGS
	jr nz, .menu
	call TwD
	ld a, [hl]
	ret
.menu
	ld a, MD_FLAGS
	call TwM
	ld a, [hl]
	ret

; nz when nothing bounds the tick's writes: the display-off flush lands
; this tick (04 §7 ▸ Scene start; ldh-interp memory.rs ▸ flushed). A dies.
TwFree:
	ldh a, [hTickOff]
	and a
	ret nz
	ldh a, [hCutPending]
	and a
	ret

; nz when nothing is queued in the tick's group yet, or nothing bounds
; it (say.rs ▸ Share::whole). A dies.
TwWhole:
	call TwFree
	ret nz
	ldh a, [hHdrDone]
	xor 1
	ret

; A = the share left: B − H − the tick's group's entries, at least 0.
TwLeft:
	ldh a, [hHdrDone]
	and a
	jr z, .empty
	ldh a, [hPendingCharge + 1]
	and a
	jr nz, .none
	push hl
	ld hl, hPendingCharge
	ld a, DRAIN_B
	sub [hl]
	pop hl
	ret nc
.none
	xor a
	ret
.empty
	ld a, DRAIN_B - GROUP_CHARGE
	ret

; BC = a cell, A = n glyphs: A = the most of them one write from BC may
; hold now (say.rs ▸ Share::fits). BC, DE, HL kept.
TwFits:
	push hl
	push de
	ld e, a                 ; E = n
	call TwFree
	jr nz, .all
	call TwLeft
	ld d, a                 ; D = left
	sub DRAIN_E
	jr nc, .k
	xor a
.k
	cp e
	jr c, .try              ; k = min(left − E, n)
	ld a, e
.try
	and a
	jr z, .out
	ld e, a                 ; E = k
	ld a, c                 ; a split at the page adds an E
	add e
	jr nc, .one
	jr z, .one              ; exactly to the page's end: one entry
	ld a, e
	add 2 * DRAIN_E
	jr .cmp
.one
	ld a, e
	add DRAIN_E
.cmp
	cp d
	jr z, .fit
	jr c, .fit
	dec e
	ld a, e
	jr .try
.fit
	ld a, e
	jr .out
.all
	ld a, e
.out
	pop de
	pop hl
	ret

; BC = a cell, HL = glyphs, A = how many (1 to 128): one write, through
; the queue, its group opted in to tearing when the site's are.
; A, BC, HL die; DE kept.
TwWrite:
	push de
	ld e, a
	push hl
	call TwFlags
	bit 0, a
	jr z, .kept
	push bc
	call TearOptIn
	pop bc
.kept
	pop hl
	push bc
	ld bc, wTextBuf
.copy
	ld a, [hl+]
	ld [bc], a
	inc bc
	dec e
	jr nz, .copy
	ld a, c
	ldh [hTextPtr], a
	ld a, b
	ldh [hTextPtr + 1], a
	pop bc
	call TextQueue
	pop de
	ret

; The write just made is marked: its mark is set when the tick publishes.
TwMark:
	ld a, 1
	ld [wTwCur + TW_MARKP], a
	ret

; Carry when the marked write has landed. A, BC, HL die.
TwLanded:
	ld a, [wTwCur + TW_MARKP]
	and a
	ret nz                  ; still in this tick's group (no carry)
	ldh a, [hDrainCount]
	ld c, a
	ldh a, [hPublished]
	sub c
	ld c, a
	ldh a, [hPublished + 1]
	sbc 0
	ld b, a                 ; BC = the records drained so far
	ld hl, wTwCur + TW_MARK
	ld a, c
	sub [hl]
	inc hl
	ld a, b
	sbc [hl]
	rla                     ; carry = drained short of the mark
	ccf
	ret

; ---- say (ldh-interp say.rs ▸ SayRun::step) ----

; Out: A = 1 when the say ended.
SayStep:
	ld a, [wTwCur + TW_FRESH]
	and a
	jr z, .later
	call SayStartPage
	jp .share
.later
	ld a, [wTwCur + TW_WAITING]
	and a
	jr z, .typing
	cp 2
	jr z, .ending           ; the last page's A is taken (say.rs ▸ ending)
	ldh a, [hPressed]
	bit PAD_A, a
	jp z, .wait
	call TwLanded
	jp nc, .wait
	call SayLastPage
	jr nz, .turn
	ld a, 2
	ld [wTwCur + TW_WAITING], a
.ending
	call SayBlankMore
	jp nc, .wait
	jp .done
.turn
	ld hl, wTwCur + TW_PAGE
	inc [hl]
	call SayStartPage
	jp .share
.typing
	ldh a, [hPressed]
	bit PAD_A, a
	jp z, .share
	xor a
	ld [wTwCur + TW_EVERY], a
.share
	call SayClear
	jp nc, .wait
IF DEF(TEXT_VAR)
	call TwFlags            ; bit 2: in a variable font (textvar.asm)
	bit 2, a
	jp nz, VarStep
ENDC
	call SayType
	call SayPage
	ld b, a
	ld a, [wTwCur + TW_LINE]
	cp b
	jp c, .wait
	call SayLastPage
	jp nz, .more
	ld a, SD_CHOICE
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	or h
	jp z, .more
	ld a, [hl+]             ; the choice's row
	ld c, a
	ld a, [hl+]
	ld b, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, [hl+]
	ld e, a                 ; E = its glyphs, HL = them
	push hl
	call TwFits
	pop hl
	cp e
	jp nc, .row
	call TwWhole            ; a row no share holds goes in alone
	jp z, .wait
.row
	ld a, e
	call TwWrite
	ld a, 1
	ld [wTwCur + TW_MODE], a
	call TwMenuDesc
	call MenuInit
	ld a, 1
	ld [wTwCur + TW_LAST], a
	call TwMark
	jp .wait
.more
	call SayMoreFits
	jp z, .wait
	ld a, SD_MORELIT
	call SayLit
	ld a, 1
	call TwWrite
	call TwMark
	ld a, 1
	ld [wTwCur + TW_WAITING], a
.wait
	xor a
	ret
.done
	ld a, 1
	ret

; ▼ blanked once the last page's A is taken (say.rs ▸ blank_more): one
; cell written blank, or ▼'s owned tile cleared in a variable font, if the
; tick's share holds it. Carry when it was written. A, BC, HL die.
SayBlankMore:
IF DEF(TEXT_VAR)
	call TwFlags
	bit 2, a
	jp nz, VarBlank
ENDC
	call SayMoreFits
	ret z                   ; no carry: wait
	ld a, SD_BLANK
	call SayLit
	ld a, 1
	call TwWrite
	scf
	ret

; BC = ▼'s cell; A, z: whether one glyph fits there now. HL dies.
SayMoreFits:
	ld a, SD_MORE
	call TwD
	ld a, [hl+]
	ld c, a
	ld b, [hl]
	ld a, 1
	call TwFits
	and a
	ret

; A = a descriptor's literal (SD_BLANK, SD_MORELIT): HL = its glyphs. A dies.
SayLit:
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	inc hl
	ret

; A page starts: its box to blank and its first letter due.
SayStartPage:
	xor a
	ld [wTwCur + TW_CLEARED], a
	ld [wTwCur + TW_LINE], a
	ld [wTwCur + TW_COL], a
	ld [wTwCur + TW_WAITING], a
	ld [wTwCur + TW_COUNT], a
IF DEF(TEXT_VAR)
	call TwFlags
	bit 2, a
	jp nz, VtPage
ENDC
IF DEF(TEXT_WRAP)
	call TwFlags
	bit 1, a
	ret z
	jp SayWrapPage
ELSE
	ret
ENDC

; z when the page is the last.
SayLastPage:
IF DEF(TEXT_WRAP)
	call TwFlags
	bit 1, a
	jr z, .fixed
	call TwBlock
	inc hl
	inc hl
	inc hl
	ld a, [hl]              ; DY_LAST
	xor 1
	ret
.fixed
ENDC
	ld a, SD_PAGES
	call TwD
	ld a, [wTwCur + TW_PAGE]
	inc a
	cp [hl]
	ret

; HL = the page's first line, A = its lines (a say wrapped at run time:
; A alone).
SayPage:
IF DEF(TEXT_WRAP)
	call TwFlags
	bit 1, a
	jr z, .fixed
	call TwBlock
	inc hl
	inc hl
	ld a, [hl]              ; DY_N
	ret
.fixed
ENDC
	ld a, SD_PAGEP
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, [wTwCur + TW_PAGE]
	add a
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, [hl+]
	ret

; The page's box rows still to blank, whole rows while the share holds
; them. Carry when all are.
SayClear:
	ld a, SD_ROWS
	call TwD
	ld b, [hl]
	ld a, [wTwCur + TW_CLEARED]
	cp b
	jr nc, .all
	add a
	ld c, a
	ld a, SD_ROWP
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld b, 0
	add hl, bc
	ld a, [hl+]
	ld c, a
	ld b, [hl]              ; BC = the row's first cell
	ld a, 20
	call TwFits
	cp 20
	jr c, .short
	ld a, SD_BLANK
	call SayLit
	ld a, 20
	call TwWrite
	ld hl, wTwCur + TW_CLEARED
	inc [hl]
	jr SayClear
.short
	and a                   ; no carry: wait
	ret
.all
	scf
	ret

; A = a line's index on the page: BC = its first cell, HL = its glyphs, E =
; how many. A and D die.
SayLine:
	ld d, a
IF DEF(TEXT_WRAP)
	call TwFlags
	bit 1, a
	jr nz, .wrapped
ENDC
	call SayPage
	ld a, d
	add a
	add a
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, [hl+]
	ld e, a
	ret
IF DEF(TEXT_WRAP)
.wrapped
	ld a, SD_TEXTROWS
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, d
	add a
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld c, a
	ld b, [hl]              ; BC = the row's first text cell
	call TwBlock
	ld a, d
	add a
	add DY_LINES
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, [hl+]
	ld d, a                 ; D = the line's start in the buffer
	ld e, [hl]              ; E = its glyphs
	ld a, SD_BUF
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld a, d
	add l
	ld l, a
	adc h
	sub l
	ld h, a                 ; HL = the line's glyphs
	ret
ENDC

; This step's letters: at `max` the rest of the page, each line's rest in
; one write, as far as the share goes; else the next letter once its
; countdown has run out.
SayType:
	call SayPage
	ld b, a
	ld a, [wTwCur + TW_LINE]
	cp b
	ret nc
	call SayLine            ; BC = the line's first cell, HL = its glyphs, E = how many
	ld a, [wTwCur + TW_COL]
	cp e
	jr c, .letters
	ld hl, wTwCur + TW_LINE ; the line is typed: the next
	inc [hl]
	xor a
	ld [wTwCur + TW_COL], a
	jr SayType
.letters
	ld d, a                 ; D = the column
	add l
	ld l, a
	adc h
	sub l
	ld h, a
	ld a, l
	ld [wTwSrc], a
	ld a, h
	ld [wTwSrc + 1], a
	ld a, c
	add d
	ld c, a
	adc b
	sub c
	ld b, a                 ; BC = the next letter's cell
	ld a, e
	sub d
	ld e, a                 ; E = the line's glyphs left
	ld a, [wTwCur + TW_EVERY]
	and a
	jr nz, .paced
	ld a, e
	call TwFits
	jr .got
.paced
	ld a, [wTwCur + TW_COUNT]
	and a
	jr z, .due
	dec a
	ld [wTwCur + TW_COUNT], a
	ret
.due
	ld a, 1
	call TwFits
.got
	and a
	ret z
	ld d, a                 ; D = the glyphs to write
	ld a, [wTwCur + TW_EVERY]
	and a
	jr z, .write
	dec a
	ld [wTwCur + TW_COUNT], a
.write
	ld a, [wTwSrc]
	ld l, a
	ld a, [wTwSrc + 1]
	ld h, a
	ld a, d
	push de
	call TwWrite
	pop de
	ld a, [wTwCur + TW_COL]
	add d
	ld [wTwCur + TW_COL], a
	ld a, d
	cp e
	jr c, .same
	ld hl, wTwCur + TW_LINE
	inc [hl]
	xor a
	ld [wTwCur + TW_COL], a
.same
	ld a, [wTwCur + TW_EVERY]
	and a
	ret nz
	jp SayType

IF DEF(TEXT_WRAP)
; ---- a say wrapped at its await (ldh-tables wrap.rs ▸ next_line, over the
; game font: 8 px a glyph, 18 glyphs a box row) ----

DEF WRAP_GLYPHS EQU 18  ; a box row's glyphs: 144 px
DEF CL_SPACE EQU 6      ; the break classes are PAIR_CLASSES' indexes, then a space

; The breaker's variables, twelve bytes after the scratch block's fixed ones.
DEF TWW_N EQU wTwWrap       ; the text's glyphs
DEF TWW_S EQU wTwWrap + 1   ; where the line being found starts
DEF TWW_G EQU wTwWrap + 2   ; dw the glyph buffer
DEF TWW_E EQU wTwWrap + 4   ; where that line ends
DEF TWW_R EQU wTwWrap + 5   ; where the next starts
DEF TWW_STOP EQU wTwWrap + 6 ; the buffer's low byte at the line's start
DEF TWW_END EQU wTwWrap + 7  ; and at the text's end
DEF TWW_SLOT EQU wTwWrap + 8 ; dw the page block's next line slot
DEF TWW_LEFT EQU wTwWrap + 10 ; the lines the page may still take
DEF TWW_ROWS EQU wTwWrap + 11 ; the lines a page holds

; HL = a wrapped say's page block. A dies; BC, DE kept.
TwBlock:
	ld a, SD_DYN
	call TwD
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ret

; A = the lines a page holds: the box's rows, at least one. HL dies; BC, DE
; kept.
TwRows:
	ld a, SD_ROWS
	call TwD
	ld a, [hl]
	and a
	ret nz
	inc a
	ret

; The line that starts at TWW_S in the text of TWW_N glyphs at TWW_G: where
; it ends in TWW_E and where the next starts in TWW_R (the next_line of
; ldh-tables' wrap.rs). The rest of the text if it fits; else the last
; break opportunity that fits, which is a pair of touching glyphs the pair
; table lets break (it ends before the second) or the start of a run of
; spaces that is not after an opening glyph nor before a closing or dash
; one (it ends before the run and the next starts after it); else, a word
; wider than the box, the last glyph that fits. The glyphs' classes are
; looked up in GlyphClass and PairBreak, each on a page of its own, so a
; lookup is a load of the glyph, of the low byte and of the entry; the
; scan goes back from the last glyph that fits, so a text with a space near
; the edge stops after a few. A, BC, DE, HL die.
TwNextLine:
	ld a, [TWW_N]
	ld b, a
	ld a, [TWW_S]
	ld c, a
	ld a, b
	sub c                   ; the glyphs left
	cp WRAP_GLYPHS + 1
	jr nc, .long
	ld a, b                 ; they all fit: the rest is the line
	ld [TWW_E], a
	ld [TWW_R], a
	ret
.long
	ld a, c
	add WRAP_GLYPHS         ; no break before it: the line ends after the last glyph that fits
	ld [TWW_E], a
	ld [TWW_R], a
	ld b, a                 ; B = the last glyph that fits
	ld hl, TWW_G
	ld a, [hl+]
	ld e, a
	ld d, [hl]              ; DE = the buffer
	ld a, e
	add c
	ld [TWW_STOP], a        ; the low byte at the start, where the scan stops
	ld a, e
	add b
	ld e, a
	ld a, d
	adc 0
	ld d, a                 ; DE = the last glyph that fits
	ld a, [de]
	ld l, a
	ld h, HIGH(GlyphClass)
	ld c, [hl]              ; C = its class
.scan                       ; DE at a glyph, C its class: may the line end before it?
	dec de
	ld a, [de]
	ld l, a
	ld h, HIGH(GlyphClass)
	ld b, [hl]              ; B = the class of the glyph before
	ld a, c
	cp CL_SPACE
	jr z, .gap
	ld a, b
	cp CL_SPACE
	jr z, .next             ; touching glyphs only: a space before is a run's end
	add a
	add a
	add a
	add c                   ; the pair table's row of 8, and its column
	ld l, a
	ld h, HIGH(PairBreak)
	ld a, [hl]
	and a
	jr z, .next
	ld a, e                 ; touching glyphs that may break: the next starts at the second
	inc a
	ld hl, TWW_G
	sub [hl]
	ld [TWW_E], a
	ld [TWW_R], a
	ret
.gap                        ; a space after the glyph at DE: a run starts here unless a space is just before
	ld a, b
	cp CL_SPACE
	jr z, .next
	push de
	inc de
	ld hl, TWW_END
.run
	inc de                  ; the next glyph after the run, or the text's end
	ld a, e
	cp [hl]
	jr z, .take
	ld a, [de]
	ld l, a
	ld h, HIGH(GlyphClass)
	ld a, [hl]
	ld hl, TWW_END
	cp CL_SPACE
	jr z, .run
	ld c, a                 ; C = the class after the run
	ld a, b
	cp 1
	jr z, .refuse           ; after an opening glyph
	ld a, c
	and a
	jr z, .refuse           ; before a closing one
	cp 3
	jr z, .refuse           ; before a dash
.take
	ld a, e
	ld hl, TWW_G
	sub [hl]
	ld [TWW_R], a           ; the next starts at the glyph after the run
	pop de
	ld a, e
	inc a
	sub [hl]
	ld [TWW_E], a           ; this line ends before the run
	ret
.refuse
	pop de
.next
	ld c, b                 ; the glyph before is the next to ask about
	ld a, [TWW_STOP]
	cp e
	jr nz, .scan            ; the start is not reached: another candidate
	ret

; The page that starts at the block's DY_RESUME: its lines, as many as the box
; has rows while text is left, each a start and a length in the block, then
; where the next page starts and whether this is the last. A page that ends
; the text with its rows full is not the last when a choice follows: the
; choice takes a page of its own, as in say.rs. A, BC, DE, HL die.
SayWrapPage:
	ld a, SD_BUF
	call TwD
	ld a, [hl+]
	ld [TWW_G], a
	ld a, [hl]
	ld [TWW_G + 1], a
	call TwBlock
	ld a, [hl+]             ; DY_LEN
	ld [TWW_N], a
	ld a, [hl]              ; DY_RESUME
	ld [TWW_S], a
	inc hl
	inc hl
	inc hl                  ; DY_LINES
	ld a, l
	ld [TWW_SLOT], a
	ld a, h
	ld [TWW_SLOT + 1], a
	ld a, [TWW_G]
	ld hl, TWW_N
	add [hl]
	ld [TWW_END], a         ; the buffer's low byte at the text's end
	call TwRows
	ld [TWW_LEFT], a
	ld [TWW_ROWS], a
.line
	ld a, [TWW_N]
	ld b, a
	ld a, [TWW_S]
	cp b
	jr nc, .done            ; the text is used up
	ld a, [TWW_LEFT]
	and a
	jr z, .done             ; the page is full
	call TwNextLine
	ld hl, TWW_SLOT
	ld a, [hl+]
	ld e, a
	ld d, [hl]              ; DE = this line's slot
	ld a, [TWW_S]
	ld [de], a              ; its start
	inc de
	ld b, a
	ld a, [TWW_E]
	sub b
	ld [de], a              ; its length
	inc de
	ld a, d
	ld [hl-], a
	ld [hl], e              ; the next slot
	ld a, [TWW_R]
	ld [TWW_S], a           ; the next line starts where this one let go
	ld hl, TWW_LEFT
	dec [hl]
	jr .line
.done
	ld a, [TWW_LEFT]
	ld b, a
	ld a, [TWW_ROWS]
	sub b
	ld c, a                 ; C = the page's lines
	call TwBlock
	inc hl
	ld a, [TWW_S]
	ld [hl+], a             ; DY_RESUME
	ld [hl], c              ; DY_N
	ld e, 0                 ; E = whether this is the last page
	ld a, [TWW_N]
	ld b, a
	ld a, [TWW_S]
	cp b
	jr c, .store            ; text is left
	inc e
	ld a, SD_CHOICE
	call TwD
	ld a, [hl+]
	or [hl]
	jr z, .store            ; no choice
	ld a, [TWW_ROWS]
	cp c
	jr nz, .store
	dec e                   ; the full page's choice goes on a page of its own
.store
	call TwBlock
	inc hl
	inc hl
	inc hl
	ld [hl], e              ; DY_LAST
	ret
ENDC

; ---- menu (ldh-interp menu.rs ▸ MenuRun::step) ----

; The cursor on its first enabled item, nothing pending.
MenuInit:
	ld a, MD_START
	call TwM
	ld a, [hl]
	ld [wTwCur + TW_CURSOR], a
	xor a
	ld [wTwCur + TW_PEND], a
	ret

; Out: A = 1 when the menu ended, its result in TW_TAG and TW_INDEX.
MenuStep:
	ld a, [wTwCur + TW_FRESH]
	and a
	jr z, .later
	ld a, MD_FLAGS
	call TwM
	bit 4, [hl]
	jr z, .first
	ld a, 1                 ; its say queued its row in this tick's group
	ld [wTwCur + TW_LAST], a
	call TwMark
	jp .wait
.first
	ld a, 1
	ld [wTwCur + TW_PEND], a
	xor a
	ld [wTwCur + TW_PIDX], a
	call MenuDraw
	jp .wait
.later
	ld a, [wTwCur + TW_PEND]
	and a
	jr z, .keys
	call MenuDraw
	jp .wait
.keys
	ld a, [wTwCur + TW_LAST]
	and a
	jr z, .read
	call TwLanded
	jp nc, .wait
.read
	ldh a, [hPressed]
	bit PAD_A, a
	jr z, .noA
	ld a, [wTwCur + TW_CURSOR]
	cp $FF
	jr z, .noA
	ld [wTwCur + TW_INDEX], a
	xor a
	ld [wTwCur + TW_TAG], a
	jp .done
.noA
	ldh a, [hPressed]
	bit PAD_B, a
	jr z, .noB
	ld a, 1
	ld [wTwCur + TW_TAG], a
	jp .done
.noB
	ld a, MD_FLAGS
	call TwM
	ld b, (1 << PAD_DOWN)
	ld c, (1 << PAD_UP)
	bit 2, [hl]
	jr z, .axis
	ld b, (1 << PAD_RIGHT)
	ld c, (1 << PAD_LEFT)
.axis
	ldh a, [hPressed]
	and b
	ld a, 1
	jr nz, .move
	ldh a, [hPressed]
	and c
	jp z, .wait
	xor a
.move
	call MenuMoved
	cp $FF
	jp z, .wait
	ld b, a
	ld a, [wTwCur + TW_CURSOR]
	cp $FF
	jp z, .wait
	cp b
	jp z, .wait
	ld [wTwCur + TW_FROM], a
	ld a, b
	ld [wTwCur + TW_TO], a
	ld [wTwCur + TW_CURSOR], a
	ld a, MD_FLAGS
	call TwM
	bit 3, [hl]
	jp z, .wait
	ld a, 2
	ld [wTwCur + TW_PEND], a
	xor a
	ld [wTwCur + TW_PIDX], a
	call MenuDraw
.wait
	xor a
	ret
.done
	ld a, 1
	ret

; A = 1 forward, 0 back: A = the nearest enabled item that way from the
; cursor, past an end only with `wrap`, or $FF.
MenuMoved:
	ld e, a
	ld a, [wTwCur + TW_CURSOR]
	cp $FF
	ret z
	ld d, a                 ; D = from
	ld a, MD_N
	call TwM
	ld c, [hl]              ; C = n
	ld b, 1                 ; B = k
.next
	ld a, b
	cp c
	jr nc, .none
	ld a, e
	and a
	jr z, .back
	ld a, d
	add b
	cp c
	jr c, .check
	call .wrap
	jr z, .none
	ld a, d
	add b
	sub c
	jr .check
.back
	ld a, d
	sub b
	jr nc, .check
	call .wrap
	jr z, .none
	ld a, d
	sub b
	add c
.check
	push af
	push bc
	ld c, a
	ld a, MD_ENABLED
	call TwM
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ld b, 0
	add hl, bc
	ld a, [hl]
	pop bc
	and a
	jr nz, .found
	pop af
	inc b
	jr .next
.found
	pop af
	ret
.none
	ld a, $FF
	ret
; nz with `wrap`. A, HL die.
.wrap
	push hl
	ld a, MD_FLAGS
	call TwM
	ld a, [hl]
	and 2
	pop hl
	ret

; The pending writes the tick's share holds, in order (menu.rs ▸ draw).
MenuDraw:
	call MenuPending
	ret z
	ld e, a
	push hl
	call TwFits
	pop hl
	cp e
	jr nc, .in
	call TwWhole            ; one no share holds goes in alone
	ret z
.in
	ld a, e
	call TwWrite
	ld a, 1
	ld [wTwCur + TW_LAST], a
	call TwMark
	ld hl, wTwCur + TW_PIDX
	inc [hl]
	jr MenuDraw

; The next pending write: BC = its cell, HL = its glyphs, A = how many,
; nz; z when none is left (and nothing is pending).
MenuPending:
	ld a, [wTwCur + TW_PEND]
	and a
	ret z
	cp 1
	jr nz, .move
	ld a, MD_NW
	call TwM
	ld a, [wTwCur + TW_PIDX]
	cp [hl]
	jr nc, .end
	ld c, a
	ld b, 0
	sla c
	rl b
	sla c
	rl b
	ld a, MD_WRITES
	call TwM
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	add hl, bc
	ld a, [hl+]
	ld c, a
	ld a, [hl+]
	ld b, a
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	jr .glyphs
.move
	ld a, [wTwCur + TW_PIDX]
	cp 2
	jr nc, .end
	and a
	ld a, [wTwCur + TW_FROM]
	ld e, MD_SPACE
	jr z, .cell
	ld a, [wTwCur + TW_TO]
	ld e, MD_MARK
.cell
	ld l, a
	ld a, MD_CELLS
	call TwMWord
	ld b, h
	ld c, l
	ld a, e
	call TwM
	ld a, [hl+]
	ld h, [hl]
	ld l, a
.glyphs
	ld a, [hl+]
	and a
	ret nz
	; an empty write (a menu item of no glyphs never is one: each holds
	; its cursor cell), so fall through as none left
.end
	xor a
	ld [wTwCur + TW_PEND], a
	ret
