; Background tile animation (04 §7 ▸ Background tile animation; 06 ▸
; Memory layout ▸ Tile animation), the cartridge's twin of ldh-interp's
; animtiles.rs, on the schedule ldh-ir's animtiles.rs gives both. Phase 6
; runs AnimTilesStep after the scene's own writes and before the camera
; streamer: the ticking scene's declarations either write every base's
; frame 0 (the scene's first tick) or step, each step one entry of a
; base's tile data in the visible lane (queue.asm ▸ QAppendEntry).
;
; The scene whose declarations tick is wAnimScene, its number plus one
; (0: none). A scene start (animtiles.rs ▸ scene_start, at the top of its
; SceneStart) leaves its number plus one in wAnimPend and sets wAnimFresh;
; runtime.asm clears wAnimFresh as each tick begins, so a start made in
; phase 5 is still set at that tick's phase 6, which is then the old
; scene's last, and one made by a cut's body, between ticks, is not:
; the pending scene takes over at the first tick that is not fresh, and
; its frame 0 is written then (wAnimRun 0).
;
; One scene's set, in ROM (animtiles.rs ▸ data):
;   db n                    ; declarations
;   per declaration: db every, first, frames, bases
;     per base: dw dest ; db bytes, bank ; frames x dw source
; wAnimLeft and wAnimShow hold each declaration's ticks to its next step
; and the frame it shows. ldh-gb defines ANIM_BANKED where the sources are
; in switchable banks, mapped around each entry's copy.

SECTION "animtiles.asm:@LINE@:animtiles", ROM0

; Phase 6. Every register dies.
AnimTilesStep::
	ld a, [wAnimFresh]
	and a
	jr nz, .have            ; a start in this tick's phase 5: the old scene's tick
	ld a, [wAnimPend]
	and a
	jr z, .have
	ld [wAnimScene], a      ; the pending scene takes over
	xor a
	ld [wAnimPend], a
	ld [wAnimRun], a        ; its frame 0 is still to write
.have
	ld a, [wAnimScene]
	and a
	ret z
	dec a
	ld l, a
	ld h, 0
	add hl, hl
	ld de, AnimScenes
	add hl, de
	ld a, [hl+]
	ld h, [hl]
	ld l, a                 ; HL = the scene's set
	or h
	ret z                   ; it runs no declaration
	ld a, [hl+]
	ld [wAnimN], a
	xor a
	ld [wAnimI], a
	ld a, [wAnimRun]
	ld [wAnimMode], a       ; 0: write frame 0, 1: step
	ld a, 1
	ld [wAnimRun], a
.decl
	ld a, [hl+]
	ld [wAnimEvery], a
	ld a, [hl+]
	ld [wAnimFirst], a
	ld a, [hl+]
	ld [wAnimNF], a
	ld a, [hl+]
	ld [wAnimBn], a         ; the declaration's bases
	ld a, [wAnimI]
	ld e, a
	ld d, 0
	ld a, [wAnimMode]
	and a
	jr nz, .step
	push hl                 ; frame 0, every base: the count restarted
	ld hl, wAnimLeft
	add hl, de
	ld a, [wAnimFirst]
	ld [hl], a
	ld hl, wAnimShow
	add hl, de
	xor a
	ld [hl], a
	ld [wAnimNow], a
	pop hl
	ld a, $FF
	ld [wAnimPrev], a       ; no frame before: every base writes
	jr .bases
.step
	push hl
	ld hl, wAnimLeft
	add hl, de
	dec [hl]
	jr nz, .skip
	ld a, [wAnimEvery]
	ld [hl], a
	ld hl, wAnimShow
	add hl, de
	ld a, [hl]
	ld [wAnimPrev], a
	inc a
	ld b, a
	ld a, [wAnimNF]
	cp b
	ld a, b
	jr nz, .shows
	xor a
.shows
	ld [hl], a
	ld [wAnimNow], a
	pop hl
.bases
	call AnimBase
	ld a, [wAnimBn]
	dec a
	ld [wAnimBn], a
	jr nz, .bases
	jr .next
.skip
	pop hl                  ; the declaration does not step: past its bases
	ld a, [wAnimNF]
	add a
	add 4                   ; a base's record: 4 bytes and 2 a frame
	ld c, a
	ld a, [wAnimBn]
	ld b, a
.past
	ld a, l
	add c
	ld l, a
	jr nc, .nocarry
	inc h
.nocarry
	dec b
	jr nz, .past
.next
	ld a, [wAnimI]
	inc a
	ld [wAnimI], a
	ld b, a
	ld a, [wAnimN]
	cp b
	jp nz, .decl
	ret

; One base: HL = its record, wAnimNow the frame to show and wAnimPrev the
; frame before ($FF: none). Queues the base's tile data when the frame is
; another one's pixels than the frame before. Out: HL past the record.
AnimBase:
	ld a, [hl+]
	ld e, a
	ld a, [hl+]
	ld d, a                 ; DE = the base's tile data
	ld a, [hl+]
	ld [wAnimBytes], a
	ld a, [hl+]
	ld [wAnimBank], a
	ld a, l
	ld [wAnimFrames], a
	ld a, h
	ld [wAnimFrames + 1], a ; the frames' sources
	ld a, [wAnimNF]
	add a
	add l
	ld l, a
	ld a, 0
	adc h
	ld h, a
	ld a, l
	ld [wAnimEnd], a
	ld a, h
	ld [wAnimEnd + 1], a    ; past the record
	ld a, [wAnimNow]
	call AnimFrame          ; BC = the frame's source
	ld a, [wAnimPrev]
	cp $FF
	jr z, .write
	push bc
	call AnimFrame          ; BC = the frame before's source
	ld h, b
	ld l, c
	pop bc
	ld a, b
	cp h
	jr nz, .write
	ld a, c
	cp l
	jr z, .done             ; the same pixels: nothing written
.write
	ld h, b
	ld l, c                 ; HL = the source
IF DEF(ANIM_BANKED)
	ldh a, [hCurBank]
	push af
	ld a, [wAnimBank]
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
	ld a, [wAnimBytes]
	ld b, a
	call QAppendEntry
IF DEF(ANIM_BANKED)
	pop af
	ldh [hCurBank], a
	ld [rROMB0], a
ENDC
.done
	ld a, [wAnimEnd]
	ld l, a
	ld a, [wAnimEnd + 1]
	ld h, a
	ret

; A = a frame: BC = its source, from the frames at wAnimFrames. A, BC and
; HL change.
AnimFrame:
	add a                   ; a source is two bytes
	ld hl, wAnimFrames
	ld c, [hl]
	inc hl
	ld b, [hl]
	add c
	ld c, a
	ld a, 0
	adc b
	ld b, a
	ld h, b
	ld l, c
	ld a, [hl+]
	ld c, [hl]
	ld b, c
	ld c, a
	ret
