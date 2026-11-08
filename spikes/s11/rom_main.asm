; S11's tiny ROM: load gbcli's converted hero tiles, then draw every frame of the
; sheet side by side from the metasprite table ldh emitted (meta.asm, LdhMeta),
; not from gbcli's HeroFrames. Frame f lands at x = 16 + 24 f, y = 40.
; Table: db frames; per frame: db n, then n of (dy, dx, tile, attributes).

include "hardware.inc"
include "images.inc"

SECTION "Header", ROM0[$0100]
	nop
	jp Start
	ds $0150 - @, 0

SECTION "Start", ROM0

Start:
	di
	ld sp, $E000
.vblank
	ldh a, [rLY]
	cp LY_VBLANK
	jr c, .vblank
	xor a
	ldh [rLCDC], a

	; The sheet's tiles to $8000: gbcli numbers them from HeroTiles' first.
	ld hl, TILEBLOCK0
	ld de, HeroTiles
	ld bc, HeroTilesEnd - HeroTiles
.tiles
	ld a, [de]
	ld [hli], a
	inc de
	dec bc
	ld a, b
	or c
	jr nz, .tiles

	; OAM is free while the LCD is off: clear it, then draw the table.
	ld hl, $FE00
	ld b, 160
	xor a
.clear
	ld [hli], a
	dec b
	jr nz, .clear

	ld hl, $FE00
	ld de, LdhMeta
	ld a, [de]
	inc de
	ldh [hFrames], a
	ld a, 16 + OAM_X_OFS
	ldh [hOrigin], a
.frame
	ld a, [de]
	inc de
	ldh [hCount], a
.object
	ld a, [de]
	inc de
	add 40 + OAM_Y_OFS
	ld [hli], a
	ld a, [de]
	inc de
	ld b, a
	ldh a, [hOrigin]
	add b
	ld [hli], a
	ld a, [de]
	inc de
	ld [hli], a
	ld a, [de]
	inc de
	ld [hli], a
	ldh a, [hCount]
	dec a
	ldh [hCount], a
	jr nz, .object
	ldh a, [hOrigin]
	add 24
	ldh [hOrigin], a
	ldh a, [hFrames]
	dec a
	ldh [hFrames], a
	jr nz, .frame

	ld a, HERO_OBP
	ldh [rOBP0], a
	ld a, LCDC_ON | LCDC_OBJ_ON | LCDC_OBJ_16
	ldh [rLCDC], a
.done
	jr .done

SECTION "S11 HRAM", HRAM
hFrames: db
hOrigin: db
hCount: db
