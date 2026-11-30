; Both streams make progress on the ROM (04 §7 ▸ Sprite parts; ▸ Tile data
; under `seamless`; patterns.md Errata 460 and 480), the interpreter's
; starve.rs. ldh-gb embeds this, and defines STREAM_STARVE, in a program with
; a parted sprite (PARTS) or a streamed tileset (TSTREAM), after both
; streams' files. Each stream counts the ticks in a row it queued nothing
; while something waited: hPartsStarved (parts.asm) and hTilesStarved
; (tile_scopes.asm), each at most STREAM_STARVE.

SECTION "starve.asm:@LINE@:due", ROM0

; A tick's start, after QTickBegin (runtime.asm; with a seamless change,
; SeamTick's moves, so the tick whose group opens with the map draw leaves
; it to the next). Where a count is at STREAM_STARVE, and with the display
; on: what earlier ticks left queued drains, then each stream that has
; counted at all queues its share of an empty tick, the tileset's tiles
; ahead of a part unit, and they drain alone, before the tick runs. Every
; register dies.
StreamDue::
IF DEF(TSTREAM) && DEF(PARTS)
	ldh a, [hPartsStarved]
	cp STREAM_STARVE
	jr nc, .due
ENDC
IF DEF(TSTREAM)
	ldh a, [hTilesStarved]
ELSE
	ldh a, [hPartsStarved]
ENDC
	cp STREAM_STARVE
	ret c
.due
	ldh a, [hTickOff]
	and a
	ret nz
	call StreamDrain
IF DEF(TSTREAM) && DEF(PARTS)
	; both shares are one group, which one drain must hold
	ASSERT GROUP_CHARGE + STREAM_LIMIT * (16 + DRAIN_E) + PART_CHARGE <= DRAIN_B
	ldh a, [hTilesStarved]
	and a
	call nz, TilesStep      ; counts from 0 again, as it queues
	ldh a, [hPartsStarved]
	and a
	call nz, PartsStream    ; likewise
ELIF DEF(TSTREAM)
	call TilesStep
ELSE
	call PartsStream
ENDC
	; its records join the published ones, which the drain has emptied, as
	; FlushPending moves them; no VBlank takes a frame. The backlog and the
	; charge are the group's, at most DRAIN_B, each high byte 0.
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
StreamDrain:
	ldh a, [hDrainCount]
	and a
	ret z
	call QBlock
	jr StreamDrain
