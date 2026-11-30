; `goto X seamless [fade N]` on the ROM (04 §7 ▸ Tile data under
; `seamless`, and the seamless fade; project/design/patterns.md Errata 136 to
; 139), the interpreter's change.rs as main code runs it. ldh-gb embeds
; this, and defines SEAMLESS, in a program with a seamless goto; its state
; is the lowering's program words wSeam and wLoading (`loading` as a
; script reads it), so a goto in a banked script reaches it.
;
; The interpreter moves the change on in phase 6, before and after the
; tick's drain; here the drain is the VBlank's after the tick publishes,
; so both moves for tick t − 1 are made at tick t's start (SeamTick), from
; the drain's result: nothing in between reads the state. The scene start
; is phase 5's (lifecycle.rs ▸ phase5): with no implicit cut, `loading`
; set, and the new scene's map draw queued at the next tick's start as
; the first records of that tick's group, which is flagged exempt from
; tearing (queue.asm ▸ DrainVisible). Whether that group has landed is
; counted in records, as the text waits count (textwait.asm): when it
; publishes, every record queued before it and its own are the published
; ones not yet drained, so it has landed once no more are left than the
; records published after it (SEAM_AFTER). The palettes step through
; fade.asm: the fade out from the goto, and the fade in from the tick
; whose start finds the scene landed, so each frame shows the shift the
; interpreter traces for its tick.

DEF SEAM_STAGE EQU 0    ; ST_NONE … ST_IN
DEF SEAM_N EQU 1        ; the fade's N, 0 for none
DEF SEAM_DONE EQU 2     ; fade-out or fade-in ticks run
DEF SEAM_FRESH EQU 3    ; the faded goto's own tick: its phase 5 counts none
DEF SEAM_TO EQU 4       ; the scene + 1 a fade out ends in
DEF SEAM_GO EQU 5       ; the scene start pending in wNextScene is seamless
DEF SEAM_DRAW EQU 6     ; 1 started this tick, 2 drawn this tick
DEF SEAM_MARK EQU 7     ; the draw's group: 0 unpublished, 1 counted, 2 landed
DEF SEAM_AFTER EQU 8    ; records published after it

DEF ST_NONE EQU 0
DEF ST_OUT EQU 1        ; Stage::Out, SEAM_DONE of N ticks run
DEF ST_LOADING EQU 2    ; Stage::Loading { landed: false }
DEF ST_LANDED EQU 3     ; Stage::Loading { landed: true }
DEF ST_IN EQU 4         ; Stage::In, SEAM_DONE below N (at N the change is over)

SECTION "seamless.asm:@LINE@:change", ROM0

; Before any `goto`: Z when it may change the scene, NZ when it changes
; nothing (an earlier goto this tick, or a seamless change not yet whole:
; Change::blocks). A dies.
SeamMay:
	ld a, [wNextScene]
	and a
	ret nz
	ld a, [wSeam + SEAM_STAGE]
	and a
	ret

IF DEF(FADE)                    ; called only by a faded goto, which defines it
; A faded seamless goto: A = its scene + 1, B = N. The fade out starts
; with the next tick's frame. A dies.
SeamOut:
	ld [wSeam + SEAM_TO], a
	ld a, b
	ld [wSeam + SEAM_N], a
	ld a, ST_OUT
	ld [wSeam + SEAM_STAGE], a
	ld [wSeam + SEAM_FRESH], a
	xor a
	ld [wSeam + SEAM_DONE], a
	ld a, FADE_OUT
	ldh [hFadeWay], a
	ld a, b
	ldh [hFadeN], a
	xor a
	ldh [hFadeN + 1], a
	ldh [hFadeSum], a
	ldh [hFadeSum + 1], a
	ldh [hFadeLevel], a
	ret
ENDC

; Phase 5, before a pending goto applies (change.rs ▸ phase5): a fade-out
; tick is counted, but not the goto's own, and the N-th starts the scene.
; A and HL die.
SeamPhase5:
	ld a, [wSeam + SEAM_STAGE]
	cp ST_OUT
	ret nz
	ld hl, wSeam + SEAM_FRESH
	ld a, [hl]
	and a
	jr z, .count
	xor a
	ld [hl], a
	ret
.count
	ld hl, wSeam + SEAM_DONE
	ld a, [wSeam + SEAM_N]
	cp [hl]
	ret z                   ; the fade out is over and the scene started
	inc [hl]
	cp [hl]
	ret nz
	ld a, [wSeam + SEAM_TO]
	ld [wNextScene], a
	ld a, 1
	ld [wSeam + SEAM_GO], a
	ret

; Phase 5's scene start, before SceneStart: Z for the implicit cut, NZ
; for a seamless start (change.rs ▸ started, cut). `loading` is set or
; cleared before the start, which reads it (the voices' stops, the
; palette's reset). A dies; BC kept.
SeamStart:
	ld a, [wSeam + SEAM_GO]
	and a
	jr z, .cut
	xor a
	ld [wSeam + SEAM_GO], a
	ld [wSeam + SEAM_MARK], a
	inc a
	ld [wSeam + SEAM_DRAW], a
	ld [wLoading], a
	ld a, [wSeam + SEAM_STAGE]
	cp ST_OUT
	jr z, .seamless         ; a fade out ending: Out until the next tick
	xor a
	ld [wSeam + SEAM_N], a  ; an unfaded change: no fade in
	ld a, ST_LOADING
	ld [wSeam + SEAM_STAGE], a
.seamless
IF DEF(TSTREAM)
	call TilesSeam          ; the new scene's tilesets the old does not hold (tile_scopes.asm)
ENDC
	or 1                    ; NZ
	ret
.cut
	ld [wSeam + SEAM_STAGE], a
	ld [wSeam + SEAM_DRAW], a
	ld [wSeam + SEAM_MARK], a
	ld [wLoading], a
	ret

; A tick's start, after QTickBegin and before FadeStep. In the tick after
; a seamless start, its map draw opens the tick's group, flagged exempt;
; in any other, tick t − 1's moves (change.rs ▸ before_drain, then
; after_drain, the drain having run), then `loading`. Every register dies.
SeamTick:
	ld a, [wSeam + SEAM_DRAW]
	cp 1
	jr nz, .moves
	inc a
	ld [wSeam + SEAM_DRAW], a
	ldh a, [hTickFlags]
	or GROUP_EXEMPT
	ldh [hTickFlags], a
	jp SeamDraw
.moves
IF DEF(STREAM_STARVE)
	call StreamDue          ; first, so the moves see what its drains landed (starve.asm)
ENDC
	ld hl, wSeam + SEAM_DONE
	ld a, [wSeam + SEAM_STAGE]
	cp ST_OUT
	jr nz, .landed
	ld a, [wSeam + SEAM_N]
	cp [hl]
	jr nz, .after
	ld a, ST_LOADING
	jr .stage
.landed
	cp ST_LANDED
	jr nz, .in
	ld [hl], 1
	ld a, ST_IN
	jr .counted
.in
	cp ST_IN
	jr nz, .after
	inc [hl]
.counted
	ld [wSeam + SEAM_STAGE], a
	ld a, [wSeam + SEAM_N]
	cp [hl]
	jr nz, .after
	xor a                   ; the fade in's N-th tick: the change is whole
.stage
	ld [wSeam + SEAM_STAGE], a
.after
	ld a, [wSeam + SEAM_STAGE]
	cp ST_LOADING
	jr nz, .loading
	; the map draw's group: marked as soon as it has landed, since a tileset
	; stream may outlast the byte that counts the records published after it
	ld a, [wSeam + SEAM_MARK]
	cp 2
	jr z, .drawn
	dec a
	jr nz, .loading         ; unpublished
	ld a, [wSeam + SEAM_AFTER]
	ld b, a
	ldh a, [hDrainCount]
	cp b
	jr z, .mark_drawn
	jr nc, .loading
.mark_drawn
	ld a, 2
	ld [wSeam + SEAM_MARK], a
.drawn
IF DEF(TSTREAM)
	ld a, [wTiles + TS_POS]
	ld b, a
	ld a, [wTiles + TS_N]
	cp b
	jr nz, .loading         ; tiles still to queue: not landed (tile_scopes.asm)
ENDC
IF DEF(FADE)                    ; no faded change, no fade: SEAM_N is 0
	ld a, [wSeam + SEAM_N]
	and a
	jr z, .over             ; an unfaded change is over once it lands
	ld l, a
	ld h, 0
	call FadeIn             ; the fade in's first step is this tick's frame
	ld a, ST_LANDED
	jr .put
ENDC
.over
	xor a
.put
	ld [wSeam + SEAM_STAGE], a
.loading
	ld a, [wSeam + SEAM_STAGE]
	cp ST_LOADING
	jr z, .yes
	cp ST_OUT
	jr nz, .no
	ld a, [wSeam + SEAM_N]
	ld hl, wSeam + SEAM_DONE
	cp [hl]
	jr z, .yes
.no
	xor a
	ld [wLoading], a
	ret
.yes
	ld a, 1
	ld [wLoading], a
	ret

; Publish, before the tick's counts are cleared: the draw's group is
; counted from the tick that queued it (none queued: it has landed), and
; each later tick's records are added after it while it is counted.
; A and HL die.
SeamPublish:
	ld a, [wSeam + SEAM_DRAW]
	cp 2
	jr nz, .later
	xor a
	ld [wSeam + SEAM_DRAW], a
	ld [wSeam + SEAM_AFTER], a
	ldh a, [hPendingCount]
	and a
	ld a, 2
	jr z, .mark
	dec a
.mark
	ld [wSeam + SEAM_MARK], a
	ret
.later
	ld a, [wSeam + SEAM_MARK]
	cp 1
	ret nz
	ld hl, wSeam + SEAM_AFTER
	ldh a, [hPendingCount]
	add [hl]
	ld [hl], a
	ret

; One entry of a seamless start's map draw: the record's header, its
; copier and its tail, with the data area left for the caller to convert
; into (SeamRow, SeamRow16). The cells are written straight into the ring:
; the wTextBuf round trip this replaced cost 160 M a row of 20, which put
; the map draw's tick over a frame (project/2026-11-28-seam-draw.md). The
; record's layout is QAppendEntry's (and textvar.asm's VtTile); a change
; to it changes this too. In: B = the data's length in bytes, C = the base
; tile, DE = the destination, HL = the row. Out: HL = the row, DE = the
; data area, BC = the length and the base tile. Every such register dies.
SeamEntry:
	push hl                 ; the row
	push bc                 ; the length, the base tile
	ld a, b
	inc a
	and $FE
	ld c, a                 ; C = padlen
	add REC_ENTRY
	call QReserve           ; HL = the tail; B, C, D and E kept
	ld a, LOW(EntryCheck)
	ld [hl+], a
	ld a, HIGH(EntryCheck)
	ld [hl+], a
	ld a, b
	add DRAIN_E
	ld [hl+], a             ; the charge
	call AddCharge
	ld a, c
	ld [hl+], a             ; the padlen
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a             ; the destination
	push hl                 ; where the data goes
	; the copier: (CopyEven0 or CopyOdd0) - 5 * (length / 2)
	ld a, b
	srl a
	ld e, a
	ld d, 0
	ld h, d
	ld l, e
	add hl, hl
	add hl, hl
	add hl, de
	ld de, CopyEven0
	bit 0, b
	jr z, .even
	ld de, CopyOdd0
.even
	ld a, e
	sub l
	ld e, a
	ld a, d
	sbc h
	ld d, a
	pop hl                  ; the data area
	ld a, e
	ld [hl+], a
	ld a, d
	ld [hl+], a
	ld d, h
	ld e, l                 ; DE = the data
	; the record's end: the data plus its padlen (an odd row's last byte
	; is padding the drain pops and the copier never stores)
	ld a, e
	add c
	ld e, a
	ld a, d
	adc 0
	ld d, a
	ld a, e
	ldh [hQTail], a
	ld a, d
	ldh [hQTail + 1], a
	ld d, h
	ld e, l                 ; DE = the data
	pop bc                  ; the length, the base tile
	pop hl                  ; the row
	ret

; One row of a `cell 8` map's draw, queued: B cells from HL, each tile
; kind plus C (the map's first tile), as one entry to DE in the hardware
; map. Every register dies.
SeamRow:
	call SeamEntry
.cell
	ld a, [hl+]
	add c
	ld [de], a
	inc de
	dec b
	jr nz, .cell
	ld hl, hPendingCount
	inc [hl]
	ret

; A `cell 16` map's tile row, queued: B cells from HL, each two tiles,
; kind k showing C + 4k and C + 4k + 1 (MapPictureRow16's). Every
; register dies.
SeamRow16:
	sla b                   ; the entry is two bytes a cell
	call SeamEntry
	srl b                   ; back to the cells
.cell
	ld a, [hl+]
	add a
	add a
	add c
	ld [de], a
	inc de
	inc a
	ld [de], a
	inc de
	dec b
	jr nz, .cell
	ld hl, hPendingCount
	inc [hl]
	ret
