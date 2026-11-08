; S3(d)(e) music: hUGEDriver (src/hUGEDriver.asm, unmodified from gbcli's
; `gbcli new` template) playing assets/music/theme.song, the template's only
; song, which `gbcli build` converts to song_theme in a ROMX bank. Its densest
; pattern is P0 (order 0), and the song loops over P0 and P4.
; The tick itself is the hardware layer's AudioTick (06 step 6 and the
; bank-switch protocol); this file only starts the song.

include "hardware.inc"

; hUGEDriver writes wave RAM by hardware.inc 4's name for it (as gbcli's
; template music.asm does).
DEF _AUD3WAVERAM EQU AUD3WAVERAM
EXPORT _AUD3WAVERAM

SECTION "music glue", ROM0

; Sound on, the song started. Call with the LCD off, interrupts off.
MusicInit::
	ld a, AUDENA_ON
	ldh [rNR52], a
	ld a, $FF
	ldh [rNR51], a
	ld a, $77
	ldh [rNR50], a
	ld a, BANK(song_theme)
	ld [$2000], a
	ld hl, song_theme
	call hUGE_init
	ld a, [wCurBank]
	ld [$2000], a
	ret
