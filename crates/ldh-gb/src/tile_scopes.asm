; Background tiles scoped to scenes (04 §7 ▸ Tile data under `seamless`;
; 06 ▸ Memory layout ▸ VRAM, Revision 1929; ldh-ir tile_slots.rs), the
; interpreter's change.rs `stream_left` as the cartridge keeps it. ldh-gb
; embeds this, and defines TSCOPES (and TSTREAM, in a program with a
; seamless goto), in a program whose tilesets total more than the
; background holds; tile_scopes.rs writes the tables:
;
;   SetDescs      each tileset's descriptor: dw its art, db its first
;                 background id, db its tiles, db its bank, db the step
;                 from one tile of art to the next (16; 0 for a tileset
;                 with no art, whose one blank tile TileBlank is every tile)
;   SceneSetLists dw each scene's list: db the count, then its sets
;
; No tileset is loaded at power-on.
; - A scene start through a cut (SceneTiles, called by ScenePicture with
;   the display off) loads every tileset the scene holds, straight into
;   video memory.
; - A seamless start (TilesSeam, from SeamStart) lists the tilesets the
;   new scene holds and the old one, still `wScene`, does not: the stream
;   set. What was left of an earlier one is dropped.
; - Last in phase 6, before the parted sprites' (TilesStep), while the
;   change is loading, the room the tick's other writes leave,
;   ⌊(B − w) ÷ (16 + E)⌋ (ldh-target's stream_share), at most
;   STREAM_LIMIT (ldh-target's stream_limit: the drain's room is not the
;   tick's cycles), goes to the set's tiles in order, each a 16-byte entry
;   of the visible lane through QAppendEntry, a tile of an animated base
;   holding the frame the base shows (TileShown). The change has landed
;   only once none is left to queue (seamless.asm ▸ SeamTick).
; - A tick of the stream that queues no tile counts one (hTilesStarved),
;   except while the map draw still lands; at STREAM_STARVE the next tick
;   starts with a frame of its own, in which TilesStep runs on an empty
;   queue (starve.asm ▸ StreamDue).

DEF TD_SRC EQU 0
DEF TD_ID EQU 2
DEF TD_TILES EQU 3
DEF TD_BANK EQU 4
DEF TD_STEP EQU 5
DEF TD_SIZE EQU 6

DEF TS_N EQU 0          ; the stream set's sets
DEF TS_POS EQU 1        ; the one being streamed
DEF TS_LEFT EQU 2       ; its tiles left to queue, 0 before its first
DEF TS_ID EQU 3         ; the id of its next tile
DEF TS_STEP EQU 4
DEF TS_BANK EQU 5       ; the bank its art is in
DEF TS_ROOM EQU 6       ; the tiles the tick has room for
DEF TS_SAVE EQU 7       ; the bank mapped before it
DEF TS_SRC EQU 8        ; dw: its next tile's art
DEF TS_LIST EQU 10      ; the stream set, a byte a set

MACRO TS_MAP            ; map the bank in \1 (a register), keeping the old
IF DEF(TSCOPES_BANKED)
	ldh a, [hCurBank]
	ld [wTiles + TS_SAVE], a
	ld a, \1
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
ENDM

MACRO TS_UNMAP
IF DEF(TSCOPES_BANKED)
	ld a, [wTiles + TS_SAVE]
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
ENDM

SECTION "tile_scopes.asm:@LINE@:scopes", ROM0

; HL = the descriptor of set A. BC and A die.
TileDesc:
	ld c, a
	ld b, 0
	ld h, b
	ld l, a
	add hl, hl
	add hl, bc
	add hl, hl              ; 6A
	ld bc, SetDescs
	add hl, bc
	ret

; HL = scene A's list. BC and A die.
SceneSetList:
	add a
	ld c, a
	ld b, 0
	ld hl, SceneSetLists
	add hl, bc
	ld a, [hl+]
	ld h, [hl]
	ld l, a
	ret

; DE = the address of background tile A's data: ids 0 to 127 at $9000, 128
; to 255 at $8800 (ldh-ir vram.rs). A dies.
TileDest:
	ld e, a
	swap a
	and $0F
	bit 7, e
	jr nz, .high
	add $90
	jr .done
.high
	add $80
.done
	ld d, a
	ld a, e
	swap a
	and $F0
	ld e, a
	ret

; The 16 bytes at HL to DE; HL is kept. A and DE die.
TileCopy16:
	push hl
REPT 16
	ld a, [hl+]
	ld [de], a
	inc de
ENDR
	pop hl
	ret

; The scene's tilesets loaded, with the display off (ScenePicture).
; Every register dies.
SceneTiles::
	ld a, [wScene]
	call SceneSetList
	ld a, [hl+]
	and a
	ret z
	ld b, a
.set
	push bc
	push hl
	ld a, [hl]
	call TileDesc
	call TileSetLoad
	pop hl
	inc hl
	pop bc
	dec b
	jr nz, .set
	ret

; The tileset described at HL loaded: tile by tile into its ids. The
; display is off. Every register dies.
TileSetLoad:
	ld a, [hl+]
	ld [wTiles + TS_SRC], a
	ld a, [hl+]
	ld [wTiles + TS_SRC + 1], a
	ld a, [hl+]
	ld [wTiles + TS_ID], a
	ld a, [hl+]
	ld [wTiles + TS_LEFT], a
	ld a, [hl+]
	ld b, a
	ld a, [hl]
	ld [wTiles + TS_STEP], a
	TS_MAP b
.tile
	ld a, [wTiles + TS_ID]
	call TileDest
	ld a, [wTiles + TS_SRC]
	ld l, a
	ld a, [wTiles + TS_SRC + 1]
	ld h, a
	call TileCopy16
	call TileAdvance
	ld hl, wTiles + TS_LEFT
	dec [hl]
	jr nz, .tile
	TS_UNMAP
	ret

; The next tile: its art a step on, its id one on. HL = the new art.
; A dies.
TileAdvance:
	ld a, [wTiles + TS_STEP]
	add l
	ld l, a
	jr nc, .kept
	inc h
.kept
	ld a, l
	ld [wTiles + TS_SRC], a
	ld a, h
	ld [wTiles + TS_SRC + 1], a
	ld a, [wTiles + TS_ID]
	inc a
	ld [wTiles + TS_ID], a
	ret

IF DEF(TSTREAM)

SECTION "tile_scopes.asm:@LINE@:starved", HRAM
hTilesStarved:: db      ; ticks of the stream in a row that queued no tile, at most STREAM_STARVE

SECTION "tile_scopes.asm:@LINE@:stream", ROM0

; A seamless start from wScene into scene C: the new scene's tilesets that
; the old one does not hold, listed for the stream. BC kept.
TilesSeam::
	push bc
	xor a
	ld [wTiles + TS_N], a
	ld [wTiles + TS_POS], a
	ld [wTiles + TS_LEFT], a
	ldh [hTilesStarved], a
	ld a, [wScene]
	call SceneSetList
	ld a, l
	ld [wTiles + TS_SRC], a
	ld a, h
	ld [wTiles + TS_SRC + 1], a     ; the old scene's list
	pop bc
	push bc
	ld a, c
	call SceneSetList               ; the new scene's
	ld a, [hl+]
	and a
	jr z, .done
	ld b, a
.new
	ld a, [hl+]
	ld c, a                         ; C = a set of the new scene
	push hl
	push bc
	ld a, [wTiles + TS_SRC]
	ld l, a
	ld a, [wTiles + TS_SRC + 1]
	ld h, a
	ld a, [hl+]
	and a
	jr z, .absent
	ld b, a
.old
	ld a, [hl+]
	cp c
	jr z, .held
	dec b
	jr nz, .old
.absent
	ld a, [wTiles + TS_N]
	ld e, a
	ld d, 0
	ld hl, wTiles + TS_LIST
	add hl, de
	ld [hl], c
	ld hl, wTiles + TS_N
	inc [hl]
.held
	pop bc
	pop hl
	dec b
	jr nz, .new
.done
	pop bc
	ret

; Last in phase 6: the stream set's tiles in the room the tick's other
; writes leave, while the change is loading and not in the tick that
; queued the map draw (change.rs ▸ before_drain). Every register dies.
TilesStep::
	ld a, [wSeam + SEAM_STAGE]
	cp ST_LOADING
	ret nz
	ld a, [wSeam + SEAM_DRAW]
	and a
	ret nz
	ld a, [wTiles + TS_POS]
	ld b, a
	ld a, [wTiles + TS_N]
	cp b
	ret z                           ; nothing left to stream
	ldh a, [hBacklog]               ; the room, as PartsStep takes it
	ld l, a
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
	jr nz, .full
	ld a, DRAIN_B
	sub l
	jr nc, .room
.full
	xor a
.room
	ld b, 0
.div
	cp 16 + DRAIN_E
	jr c, .divided
	sub 16 + DRAIN_E
	inc b
	jr .div
.divided
	ld a, b
	cp STREAM_LIMIT
	jr c, .limited
	ld a, STREAM_LIMIT       ; the drain's room may hold more, but a
.limited                     ; note-start tick has room for four (04 §7)
	ld [wTiles + TS_ROOM], a
	and a
	jr nz, .queues
	; none goes: counted, except while the map draw still lands, which is
	; `loading`'s progress
	ld a, [wSeam + SEAM_MARK]
	cp 2
	jr z, .starved
	ldh a, [hDrainCount]
	ld b, a
	ld a, [wSeam + SEAM_AFTER]
	cp b
	ret c                   ; the draw's records still wait
.starved
	ldh a, [hTilesStarved]
	cp STREAM_STARVE
	ret nc
	inc a
	ldh [hTilesStarved], a
	ret
.queues
	xor a
	ldh [hTilesStarved], a
.tile
	ld a, [wTiles + TS_ROOM]
	and a
	ret z
	ld a, [wTiles + TS_POS]
	ld b, a
	ld a, [wTiles + TS_N]
	cp b
	ret z
	ld a, [wTiles + TS_LEFT]
	and a
	call z, TilesBegin
	ld a, [wTiles + TS_ID]
	call TileDest
	ld a, [wTiles + TS_SRC]
	ld l, a
	ld a, [wTiles + TS_SRC + 1]
	ld h, a
	ld a, [wTiles + TS_BANK]
	ld b, a
IF DEF(ANIMTILES)
	call TileShown
ENDC
	TS_MAP b
	ld b, 16
	call QAppendEntry
	TS_UNMAP
	ld a, [wTiles + TS_SRC]
	ld l, a
	ld a, [wTiles + TS_SRC + 1]
	ld h, a
	call TileAdvance
	ld hl, wTiles + TS_ROOM
	dec [hl]
	ld hl, wTiles + TS_LEFT
	dec [hl]
	jr nz, .tile
	ld hl, wTiles + TS_POS          ; the set is whole: the next
	inc [hl]
	jr .tile

; The front set of the stream's state loaded from its descriptor. Every
; register dies.
TilesBegin:
	ld a, [wTiles + TS_POS]
	ld e, a
	ld d, 0
	ld hl, wTiles + TS_LIST
	add hl, de
	ld a, [hl]
	call TileDesc
	ld a, [hl+]
	ld [wTiles + TS_SRC], a
	ld a, [hl+]
	ld [wTiles + TS_SRC + 1], a
	ld a, [hl+]
	ld [wTiles + TS_ID], a
	ld a, [hl+]
	ld [wTiles + TS_LEFT], a
	ld a, [hl+]
	ld [wTiles + TS_BANK], a
	ld a, [hl]
	ld [wTiles + TS_STEP], a
	ret

IF DEF(ANIMTILES)

; A streamed tile shows what the screen shows: in a base the ticking
; scene animates (animtiles.asm), the frame the base shows, not its own
; art, which would undo a step already queued; the charge is the same
; 16 bytes. In: DE = the tile's address, HL = its art, B = that art's
; bank. Out: HL and B the frame's quarter or the tile's own. DE kept;
; A, C and the step's working bytes (wAnimI, wAnimN, wAnimNF, wAnimBn),
; free after the step, die.
TileShown:
	ld a, [wAnimScene]
	and a
	ret z
	push bc
	push hl
	dec a
	ld l, a
	ld h, 0
	add hl, hl
	ld bc, AnimScenes
	add hl, bc
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the scene's set
	or h
	jr z, .own
	ld a, [hl+]
	ld [wAnimN], a
	xor a
	ld [wAnimI], a
.decl
	inc hl
	inc hl                  ; past every and first
	ld a, [hl+]
	ld [wAnimNF], a
	ld a, [hl+]
	ld [wAnimBn], a
.base
	ld a, e
	sub a, [hl]
	ld c, a
	inc hl
	ld a, d
	sbc a, [hl]
	inc hl                  ; HL = the base's bytes
	jr nz, .other           ; DE below the base, or a page past it
	ld a, c
	cp [hl]
	jr c, .found            ; C = the tile's offset in the base
.other
	ld a, [wAnimNF]
	add a
	add 2                   ; its bytes, its bank and its frames
	add l
	ld l, a
	jr nc, .kept
	inc h
.kept
	ld a, [wAnimBn]
	dec a
	ld [wAnimBn], a
	jr nz, .base
	ld a, [wAnimI]
	inc a
	ld [wAnimI], a
	ld b, a
	ld a, [wAnimN]
	cp b
	jr nz, .decl
.own
	pop hl
	pop bc
	ret
.found
	inc hl
	ld b, [hl]              ; the frames' bank
	inc hl                  ; HL = the frames' sources
	push hl
	ld a, [wAnimI]
	add LOW(wAnimShow)
	ld l, a
	ld a, 0
	adc HIGH(wAnimShow)
	ld h, a
	ld a, [hl]              ; the frame the base shows
	pop hl
	add a
	add l
	ld l, a
	jr nc, .at
	inc h
.at
	ld a, [hl+]
	ld h, [hl]
	add c
	ld l, a
	jr nc, .quarter
	inc h
.quarter
	pop af                  ; the tile's own art and bank, dropped
	pop af
	ret

ENDC

ENDC
