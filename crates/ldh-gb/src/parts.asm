; Sprite parts on the ROM (04 §7 ▸ Sprite parts; patterns.md Errata 175
; to 178; leaf 1gx7cK), the interpreter's parts.rs as the cartridge runs
; it. ldh-gb embeds this, and defines PARTS, PARTS_N and the PD_ offsets,
; in a program with a parted sprite whose composed art the build holds;
; parts.rs writes a ROM0 index of each sprite (PartsDesc_<n>, its
; descriptor's address and the store's bank, listed in PartsDescs) and the
; descriptor with its tables and its store in the store's own section.
;
; A sprite's look belongs to the sprite (04: two actors showing it show
; one look), so each has one program word, `wLook_<sprite>`: a byte a
; part for its variant, a byte a part for the tiles it has left to
; stream, and a reload byte. The store is the sprite's distinct 8x16
; units, 32 bytes each, and an index by slot: a row of { dw its entries,
; db the mask of the parts that draw there }, then the entries, mixed
; radix in the parts' order, one or two bytes each (all ones: blank).
; Each routine maps a sprite's store bank from the ROM0 index
; (PartsDescOf) around its reads, and puts the caller's back, except a
; cut's or a seamless scene start, whose SceneStart maps the new scene's
; at once.
;
; - An assignment that changes a variant (PartsSet): with the display
;   off, every slot is loaded at once under the look (a scene's first
;   tick, a cut's body); in a tick that arms a cut (`hCutPending`) the
;   sprite is marked to be loaded whole when the display is next off
;   (PartsReload, from MainLoop), as the interpreter loads it at once in a
;   display-off flush; else, in a scene that holds the sprite, the part's
;   tiles left are set to its whole count, two a slot it draws in
;   (question 484 (a)), restarting one already waiting; in any other scene
;   only the byte is set.
; - Last in phase 6 (PartsStep), where the tick's other writes leave room
;   for PART_CHARGE under B (ldh-target's part_share), the next waiting
;   unit is queued, by sprite, then part: the part's slots in order, a
;   slot's whole 8x16 unit (32 bytes) in one entry of the visible lane,
;   UnitCheck, which names the store's bank, destination and source; the
;   VBlank drain copies the art from ROM (04 §7 ▸ Sprite parts, Revision
;   1964), so the tick pays to name a unit, not to carry it. One a tick
;   (PARTS_LIMIT, ldh-target's parts_limit: finding one costs more than a
;   free tick has left over), and none in a tick that strikes or stops a
;   note: that tick's own work leaves no room.
; - A tick that queues none while a part waits counts one (hPartsStarved).
;   At PARTS_STARVE in a row the next tick starts with a frame of its own
;   (PartsDue): what earlier ticks left queued drains, then one unit is
;   queued alone and drained, each drain one a VBlank runs on request, as
;   a full queue's. Nothing else is in that drain, so no group is applied
;   in part and the queue does not grow (Revision 2000).
; - A cut's scene start (PartsCut) drops every waiting tile and marks
;   every sprite to be loaded whole; a seamless one (PartsSeamless) drops
;   the tiles of sprites the new scene does not hold, and queues every
;   slot of a sprite it holds and the old scene did not, under the look:
;   the first part's tiles, since it draws in every slot (question 853
;   (b)).

DEF PT_DESC EQU 0       ; dw the sprite's descriptor
DEF PT_ROOM EQU 2       ; 1 while the stream's unit is not yet queued
DEF PT_PART EQU 3       ; the part being streamed
DEF PT_K EQU 4          ; its next tile (even: a unit is two)
DEF PT_SPRITE EQU 6     ; the sprite being streamed
DEF PT_BIT EQU 7        ; 1 << PT_PART
DEF PT_MASK EQU 8       ; the slot's mask, shifted
DEF PT_I EQU 9          ; the parts left to fold
DEF PT_BUSY EQU 10      ; 1 exactly when some part has tiles left, as the starved count and the interpreter read it

; The caller's bank, for PARTS_RESTORE. AF dies.
MACRO PARTS_SAVE
IF DEF(PARTS_BANKED)
	ldh a, [hCurBank]
	push af
ENDC
ENDM

; The bank PARTS_SAVE kept is mapped again.
MACRO PARTS_RESTORE
IF DEF(PARTS_BANKED)
	pop af
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
ENDM

; HL += A. A dies.
MACRO ADD_HL_A
	add l
	ld l, a
	adc h
	sub l
	ld h, a
ENDM

SECTION "parts.asm:@LINE@:starved", HRAM
hPartsStarved:: db      ; ticks in a row that queued no unit while one waited, at most PARTS_STARVE

IF DEF(PARTS_BANKED)
SECTION "parts.asm:@LINE@:unit bank", HRAM
hUnitSave:: db          ; the bank mapped before a unit's, for the drain's end
hUnitBank:: db          ; the store's bank a unit left mapped; 0, none yet
ENDC

SECTION "parts.asm:@LINE@:parts", ROM0

; sprite.part = A, the sprite B, the part C. DE kept.
PartsSet::
	push de
	call PartsSetBody
	pop de
	ret

PartsSetBody:
	ld d, a                 ; the value; PartsSet keeps DE
	PARTS_SAVE
	call PartsDescOf        ; maps the store's bank
	ld a, c
	call PartsWordAt        ; HL = the part's byte
	ld a, d
	cp [hl]
	jr nz, .changed
	PARTS_RESTORE
	ret                     ; the variant kept: no unit changed
.changed
	ld [hl], a
	ldh a, [rLCDC]
	bit 7, a
	jr nz, .on
	call PartsLoad          ; the display off: every slot now
	PARTS_RESTORE
	ret
.on
	ldh a, [hCutPending]
	and a
	jr nz, .reload
	ld a, PD_HELD
	call PartsDescWord
	ld a, [wScene]
	ADD_HL_A
	ld a, [hl]
	and a
	jr nz, .held
	PARTS_RESTORE
	ret                     ; a scene that does not hold it: the look alone
.held
	ld a, PD_TILES
	call PartsDescWord
	ld a, c
	ADD_HL_A
	ld b, [hl]              ; B = the part's tiles
	call PartsCount
	add c
	call PartsWordAt        ; HL = its tiles left
	ld [hl], b
	ld a, b
	and a
	call nz, PartsWaits     ; a part that draws in no slot leaves none waiting
	PARTS_RESTORE
	ret
.reload
	call PartsCount
	add a
	call PartsWordAt
	ld [hl], 1
	PARTS_RESTORE
	ret

; A = 1 when sprite B has tiles left to stream, else 0. DE kept.
PartsPending::
	PARTS_SAVE
	call PartsDescOf        ; maps the store's bank
	call PartsCount
	ld c, a
	call PartsWordAt        ; HL = its tiles left, a byte a part
.part
	ld a, [hl+]
	and a
	jr nz, .yes
	dec c
	jr nz, .part
	PARTS_RESTORE
	xor a
	ret
.yes
	PARTS_RESTORE
	ld a, 1
	ret

; With the display off: each sprite marked to be loaded whole is.
PartsReload::
	PARTS_SAVE
	ld b, 0
.sprite
	push bc
	call PartsDescOf        ; maps the store's bank
	call PartsCount
	add a
	call PartsWordAt
	ld a, [hl]
	and a
	jr z, .next
	ld [hl], 0
	call PartsLoad
.next
	pop bc
	inc b
	ld a, b
	cp PARTS_N
	jr c, .sprite
	PARTS_RESTORE
	ret

; A cut's scene start: no tile left waiting, every sprite to be loaded
; whole when the display is off. BC and DE kept; the caller's bank is
; not put back, since SceneStart maps the new scene's at once.
PartsCut::
	push bc
	ld b, 0
.sprite
	call PartsDescOf        ; maps the store's bank
	call PartsCount
	ld c, a
	call PartsWordAt        ; HL = its tiles left
	xor a
.zero
	ld [hl+], a
	dec c
	jr nz, .zero
	ld [hl], 1              ; the reload byte
	inc b
	ld a, b
	cp PARTS_N
	jr c, .sprite
	xor a
	ld [wPartsTmp + PT_BUSY], a
	pop bc
	ret

; A seamless scene start from wScene into scene C: the waiting tiles of
; each sprite the new scene does not hold are dropped, and each one it
; holds and the old did not has its first part's whole count queued, so
; every slot streams under the look (question 853 (b)). BC and DE kept;
; the caller's bank is not put back, since SceneStart maps the new
; scene's at once.
PartsSeamless::
	push bc
	ld a, [wPartsTmp + PT_BUSY]
	ld [wPartsTmp + PT_ROOM], a ; whether anything waited
	xor a
	ld [wPartsTmp + PT_BUSY], a ; set again by each sprite left with a tile waiting
	ld b, a
.sprite
	call PartsDescOf        ; maps the store's bank
	ld a, PD_HELD
	call PartsDescWord
	push hl
	ld a, c
	ADD_HL_A
	ld a, [hl]
	pop hl
	and a
	jr nz, .held
	push bc
	call PartsCount
	ld c, a
	call PartsWordAt
	xor a
.zero
	ld [hl+], a
	dec c
	jr nz, .zero
	pop bc
	jr .next
.held
	ld a, [wScene]
	ADD_HL_A
	ld a, [hl]
	and a
	jr z, .new
	; the old scene held it: what of it waits, waits on, which is asked
	; only when something did
	ld a, [wPartsTmp + PT_ROOM]
	and a
	jr z, .next
	push bc
	call PartsPending       ; C dies
	pop bc
	and a
	call nz, PartsWaits
	jr .next
.new
	ld a, PD_TILES
	call PartsDescWord
	ld a, [hl]              ; the first part's whole count
	push af
	call PartsCount
	call PartsWordAt        ; HL = the first part's tiles left
	pop af
	ld [hl], a
	and a
	call nz, PartsWaits
.next
	inc b
	ld a, b
	cp PARTS_N
	jr c, .sprite
	pop bc
	ret

; Some part has tiles left. A dies; the flags are kept.
PartsWaits:
	ld a, 1
	ld [wPartsTmp + PT_BUSY], a
	ret

; Last in phase 6: the next waiting unit (a slot's two tiles), where the
; room the tick's other writes leave under B holds one. A tick that strikes
; or stops a note queues none: its own work leaves no room for the scan
; that finds it (04 §7 ▸ Sprite parts). A tick that queues none while a
; part waits counts one. Every register dies.
PartsStep::
	ASSERT PARTS_LIMIT == 1 ; one unit a tick: a compare, no division
	ASSERT PART_CHARGE <= DRAIN_B
	ld a, [wPartsTmp + PT_BUSY]
	and a
	jr z, .count            ; no part has a tile left (A = 0): the count starts over
IF DEF(PARTS_SOUND)
	; std.sound's `pending`, a mark a voice: .idle 0, .tune 1, .strike 2,
	; .stop 3. A new wave shape marks its voice .stop.
	ld hl, PARTS_SND_PENDING
	ld b, 4
.sound
	ld a, [hl+]
	cp 2
	jr nc, .starved
	dec b
	jr nz, .sound
ENDC
	ldh a, [hBacklog]       ; the backlog, the tick's charges, and its
	ld l, a                 ; header's H unless they hold it already
	ldh a, [hBacklog + 1]
	ld h, a
	ldh a, [hPendingCharge]
	ld e, a
	ldh a, [hPendingCharge + 1]
	ld d, a
	add hl, de
	ldh a, [hHdrDone]
	and a
	jr nz, .charged
	ld de, GROUP_CHARGE
	add hl, de
.charged
	ld a, h
	and a
	jr nz, .starved
	ld a, DRAIN_B - PART_CHARGE
	cp l
	jr nc, PartsStream      ; the charges leave a unit's room
.starved
	ldh a, [hPartsStarved]
	cp PARTS_STARVE
	ret nc
	inc a
.count
	ldh [hPartsStarved], a
	ret

; Queues the next waiting unit, of the first part with a tile left by sprite
; and then part, and leaves PT_BUSY set when a tile waits after it: the scan
; goes on only until it knows. Every register dies.
PartsStream:
	PARTS_SAVE
	xor a
	ldh [hPartsStarved], a
	ld [wPartsTmp + PT_BUSY], a
	inc a
	ld [wPartsTmp + PT_ROOM], a
	dec a
.sprite
	ld [wPartsTmp + PT_SPRITE], a
	ld b, a
	call PartsDescOf        ; maps the store's bank
	xor a
.part
	ld [wPartsTmp + PT_PART], a
	ld c, a
	call PartsCount
	add c
	call PartsWordAt        ; HL = the part's tiles left
	ld a, [hl]
	and a
	jr z, .nextPart
	ld a, [wPartsTmp + PT_ROOM]
	and a
	jr z, .waits            ; the unit is queued: this part waits on
	xor a
	ld [wPartsTmp + PT_ROOM], a
	ld b, [hl]              ; B = the tiles left before the unit
	dec [hl]
	dec [hl]                ; a unit is two, and the count even
	call nz, PartsWaits
	ld a, PD_TILES
	call PartsDescWord      ; BC kept
	ld a, [wPartsTmp + PT_PART]
	ADD_HL_A
	ld a, [hl]
	sub b
	ld [wPartsTmp + PT_K], a ; the first not yet queued: its whole less what was left
	ld a, [wPartsTmp + PT_PART]
	ld b, a
	inc b
	ld a, 1
.bit
	dec b
	jr z, .bitDone
	add a
	jr .bit
.bitDone
	ld [wPartsTmp + PT_BIT], a
	call PartsUnit
	ld a, [wPartsTmp + PT_BUSY]
	and a
	jr nz, .out             ; its own part waits on
.nextPart
	call PartsCount
	ld b, a
	ld a, [wPartsTmp + PT_PART]
	inc a
	cp b
	jp c, .part             ; past jr's reach once PartsDescOf is banked
	ld a, [wPartsTmp + PT_SPRITE]
	inc a
	cp PARTS_N
	jp c, .sprite
.out
	PARTS_RESTORE
	ret
.waits
	call PartsWaits
	jr .out

; A tick's start, after QTickBegin (runtime.asm; with a seamless change,
; SeamTick's moves, so the tick whose group opens with the map draw leaves
; it to the next): the interpreter's parts::force. After PARTS_STARVE ticks
; in a row queued no unit, and with the display on: what earlier ticks left
; queued drains, then one unit is queued alone and drained before the tick
; runs. Every register dies.
PartsDue::
	ldh a, [hPartsStarved]
	cp PARTS_STARVE
	ret c
	ldh a, [hTickOff]
	and a
	ret nz
	call PartsDrain
	call PartsStream
	; its records join the published ones, which the drain has emptied, as
	; FlushPending moves them; no VBlank takes a frame. The backlog and the
	; charge hold the header's and the unit's, each high byte 0.
	ldh a, [hPendingCount]
	ldh [hDrainCount], a
	ldh a, [hPendingCharge]
	ldh [hBacklog], a
	xor a
	ldh [hPendingCount], a
	ldh [hPendingCharge], a
	ldh [hHdrDone], a
	; and its drain

; Waits while a record is queued: each VBlank asked runs one budgeted
; drain and counts it (QBlock; `display.blocked`).
PartsDrain:
	ldh a, [hDrainCount]
	and a
	ret z
	call QBlock
	jr PartsDrain

; Unit PT_K ÷ 2 of the part being streamed, queued: pair PT_K ÷ 2 of the
; slots that hold the part, under the look now, as a record the drain
; fills from the store (04 §7 ▸ Sprite parts). The store's bank is
; mapped. Every register dies.
PartsUnit:
	ld a, [wPartsTmp + PT_K]
	srl a
	call PartsSlotOf        ; A = the slot
	push af
	call PartsSrc           ; HL = its unit
	pop af
	push hl
	call PartsDest          ; DE = its top tile
	pop hl
IF DEF(PARTS_BANKED)
	ldh a, [hCurBank]       ; the bank the drain reads the unit in
ELSE
	ld a, 0                 ; one ROM0 store: no bank to name
ENDC
	jp QAppendUnit          ; A = the bank, DE = the destination, HL = the source

; A = the store's bank, DE = the destination, HL = the source: one unit
; record of the visible lane, charged PART_CHARGE, its data in ROM
; (queue.asm's unit layout). Every register dies.
QAppendUnit:
	push hl
	push de
	push af
	ld a, REC_UNIT
	call QReserve           ; HL = the tail
	ld a, LOW(UnitCheck)
	ld [hl+], a
	ld a, HIGH(UnitCheck)
	ld [hl+], a
	ld a, PART_CHARGE
	ld [hl+], a             ; the charge
	call AddCharge
	pop af
	ld [hl+], a             ; the bank the drain maps
	pop de
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a             ; the destination
	pop de                  ; the source
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl], a              ; the source
	inc hl
	ld a, l
	ldh [hQTail], a
	ld a, h
	ldh [hQTail + 1], a
	ld hl, hPendingCount
	inc [hl]
	ret

; A part unit: charge it (PART_CHARGE, which covers this handler as well as
; the copy), map the store's bank (once a drain, while the units share
; one), and copy its PART_UNIT bytes from ROM into video memory; DrainExit
; puts back the bank the drain found, as the audio tick does (06 ▸
; Interrupts ▸ Bank-switch protocol). The destination is 32-byte aligned,
; so a unit ends at or before its page's end and `inc e` alone walks it;
; the copy is a loop of one byte, 21 bytes smaller in ROM0 than four
; unrolled groups of eight and 4 M-cycles a byte slower, which ROM0's
; scarcity pays for (04 §7 ▸ Sprite parts).
; Dispatched with SP at the record's charge, as every entry is.
UnitCheck:
	pop bc                  ; C = the charge, B = the bank
	ld a, e
	sub c
	jp c, StopEntry
	ld e, a
IF DEF(PARTS_BANKED)
	ldh a, [hUnitBank]
	cp b
	jr z, .mapped           ; this drain mapped it already
	and a
	jr nz, .switch          ; another unit's bank is mapped; the first's is saved
	ldh a, [hCurBank]
	ldh [hUnitSave], a
.switch
	ld a, b
	ldh [hUnitBank], a
	ldh [hCurBank], a
	ld [rROMB0], a
.mapped
ENDC
	pop hl                  ; the destination
	pop bc                  ; the source, its high byte in B
	push de                 ; the records left (D) and the budget left (E)
	ld d, h
	ld e, l                 ; DE = the destination
	ld h, b
	ld l, c                 ; HL = the source
	ld c, PART_UNIT
.copy
	ld a, [hl+]
	ld [de], a
	inc e
	dec c
	jr nz, .copy
	pop de
	dec d
	jr z, .done
	ret
.done
	jp DrainDone

; Every slot of the sprite at PT_DESC loaded under its look, straight
; into video memory: the display is off, and its store's bank is mapped.
; Every register dies.
PartsLoad:
	ld a, PD_SLOTS
	call PartsDescByte
	and a
	jr z, .done
	xor a
.slot
	ld [wPartsTmp + PT_K], a
	call PartsSrc           ; HL = its unit
	push hl
	ld a, [wPartsTmp + PT_K]
	call PartsDest          ; DE = its top tile
	pop hl
	ld b, 32
.copy
	ld a, [hl+]
	ld [de], a
	inc de
	dec b
	jr nz, .copy
	ld a, PD_SLOTS
	call PartsDescByte
	ld b, a
	ld a, [wPartsTmp + PT_K]
	inc a
	cp b
	jr c, .slot
.done
	ret

; A = the slot of pair A of part PT_BIT: the A-th slot, from 0, whose
; mask holds it. The store's bank is mapped. BC and HL die.
PartsSlotOf:
	ld b, a
	ld a, PD_INDEX
	call PartsDescWord
	inc hl
	inc hl                  ; slot 0's mask
	ld c, 0
.slot
	ld a, [wPartsTmp + PT_BIT]
	and [hl]
	jr z, .next
	ld a, b
	and a
	jr z, .found
	dec b
.next
	inc hl
	inc hl
	inc hl
	inc c
	jr .slot
.found
	ld a, c
	ret

; HL = the bytes of slot A's unit under the look now, its top tile (the
; bottom 16 on), or PartsBlank where the look leaves it blank: the entry
; at the slot's entries plus the look's mixed-radix number over the
; parts its mask holds (ldh-ir PartsArt::entry). The store's bank is
; mapped. Every register dies.
PartsSrc:
	ld c, a
	ld b, 0
	ld h, b
	ld l, c
	add hl, hl
	add hl, bc
	ld b, h
	ld c, l                 ; BC = 3 * slot
	ld a, PD_INDEX
	call PartsDescWord
	add hl, bc              ; HL = the slot's row
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = its entries
	ld a, [hl]
	ld [wPartsTmp + PT_MASK], a
	push de
	call PartsCount
	ld [wPartsTmp + PT_I], a
	ld a, PD_WORD
	call PartsDescWord
	ld d, h
	ld e, l                 ; DE = the look
	ld a, PD_VARIANTS
	call PartsDescWord      ; HL = each part's variants
	ld bc, 0                ; BC = the number so far
.part
	ld a, [wPartsTmp + PT_MASK]
	srl a
	ld [wPartsTmp + PT_MASK], a
	jr nc, .skip
	push hl
	ld a, [hl]
	ld hl, 0
	and a
	jr z, .times
.mul
	add hl, bc
	dec a
	jr nz, .mul
.times
	ld a, [de]
	ADD_HL_A
	ld b, h
	ld c, l                 ; BC = BC * variants + the variant
	pop hl
.skip
	inc hl
	inc de
	ld a, [wPartsTmp + PT_I]
	dec a
	ld [wPartsTmp + PT_I], a
	jr nz, .part
	ld a, PD_WIDE
	call PartsDescByte
	pop hl                  ; HL = the entries
	add hl, bc
	dec a
	jr z, .narrow
	add hl, bc              ; two bytes an entry
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	and h
	inc a
	jr z, .blank
	jr .unit
.narrow
	ld l, [hl]
	ld h, 0
	ld a, l
	inc a
	jr z, .blank
.unit
REPT 5
	add hl, hl              ; 32 bytes a unit
ENDR
	ld b, h
	ld c, l
	ld a, PD_UNITS
	call PartsDescWord
	add hl, bc
	ret
.blank
	ld hl, PartsBlank
	ret

; DE = slot A's top tile in video memory, two tiles a slot from the
; sprite's first. BC and HL die.
PartsDest:
	ld l, a
	ld h, 0
REPT 5
	add hl, hl
ENDR
	ld b, h
	ld c, l
	ld a, PD_TILE
	call PartsDescByte
	ld l, a
	ld h, 0
REPT 4
	add hl, hl
ENDR
	add hl, bc
	ld bc, $8000
	add hl, bc
	ld d, h
	ld e, l
	ret

; HL = sprite B's descriptor into PT_DESC, from the ROM0 index (3 bytes a
; sprite: the descriptor's address and the store's bank), and the bank
; mapped. BC and DE kept. The index arithmetic keeps only the last add's
; carry, so a sprite past the 85th (an index of $FF and up) would read
; early: PARTS_N's 255 is not the real bound, since the backend refuses
; more than 63 actor kinds.
PartsDescOf:
	ld a, b
	add a
	add b                   ; 3 * b
	add LOW(PartsDescs)
	ld l, a
	adc HIGH(PartsDescs)
	sub l
	ld h, a
	ld a, [hl+]
	ld [wPartsTmp + PT_DESC], a
	ld a, [hl+]
	ld [wPartsTmp + PT_DESC + 1], a
IF DEF(PARTS_BANKED)
	ld a, [hl]              ; the store's bank
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
	ret

; HL = the descriptor's byte A. BC and DE kept.
PartsDescAt:
	ld hl, wPartsTmp + PT_DESC
	add [hl]
	inc hl
	ld h, [hl]
	ld l, a
	ret nc
	inc h
	ret

; A = the sprite's parts, then as PartsDescByte.
PartsCount:
	ASSERT PD_PARTS == 0
	xor a

; A = the descriptor's byte at offset A. BC, DE and HL kept.
PartsDescByte:
	push hl
	call PartsDescAt
	ld a, [hl]
	pop hl
	ret

; HL = the descriptor's word at offset A. BC and DE kept.
PartsDescWord:
	call PartsDescAt
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ret

; HL = byte A of the sprite's word. BC and DE kept.
PartsWordAt:
	push af
	ld a, PD_WORD
	call PartsDescWord
	pop af
	ADD_HL_A
	ret

; A blank slot's unit.
PartsBlank:
	ds 32, 0
