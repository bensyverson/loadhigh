; S3(d): a one-row top HUD split at LYC = 7 (06 ▸ Window and sprites at a
; split, 05 ▸ HUD) under load: the queue full to B every tick, hUGEDriver
; playing gbcli's template song from a ROMX bank, and a bank switch in every
; main-loop iteration (the idle loop spins on BankSpin instead of halting).
; Built as the project spikes/s3/music, with this ROM's directory as a
; second --src (s3cd.py).
;
; The scene: the window at WY = 0, WX = 7 over map $9C00, whose row 0 is the
; HUD (tile 11) and row 1 a marker (tile 9) a late split would show; objects
; off above the split (LCDC shadow without OBJ), a third object at screen
; y 0..15 that must show only from line 8. Each tick queues one group
; charged exactly B = 176: 7 entries of 16 bytes (rows 2..8, columns 0..15)
; and one of 19 (row 9, columns 0..18) of tile 6 + (t & 1), so a lost or
; late write shows. s3cd.py's model mirrors this; change both together.

DEF CART_MBC5 EQU 1
DEF STAT_SCHED EQU 1
DEF MUSIC EQU 1
DEF TEST_TICK_POST EQU 1
DEF IDLE_BANKSWITCH EQU 1
DEF HUD_TILE EQU 11
DEF LATE_TILE EQU 9
DEF HUD_OBJ_X EQU 80

DEF DRAIN_B EQU 176          ; this test fills exactly the S3(a) B (finding S3(c)(d))
INCLUDE "b_common.inc"

SECTION "bank 2 signature", ROMX[$4000], BANK[2]
	db 2
SECTION "bank 3 signature", ROMX[$4000], BANK[3]
	db 3

SECTION "test wram", WRAM0
wSpinBank:: db
wBankErr:: dw           ; reads of $4000 that found another bank
wSpins:: dw             ; bank switches made

SECTION "test", ROM0

TestInit:
	ld a, 1
	ld [wCurBank], a
	ld [$2000], a
	ld a, 2
	ld [wSpinBank], a
	call MusicInit
	ld hl, $9C00
	ld a, HUD_TILE
	ld c, 32
	call FillDirect
	ld a, LATE_TILE
	ld c, 32
	call FillDirect
	ld hl, wSched
	ld a, 7                 ; LYC = 8N - 1, N = 1
	ld [hl+], a
	ld a, 167               ; WX = 167 hides the window
	ld [hl+], a
	ld a, LOW(SplitHud)
	ld [hl+], a
	ld a, HIGH(SplitHud)
	ld [hl+], a
	ld a, SCHED_END
	ld [hl], a
TestCutBody:
	ret

TestTick:
	call BankSpin
	ld a, [wTicks]
	and 1
	add 6
	call SetBuf
	xor a
	call QAppendGroup
	ld b, 2
.row
	push bc
	ld c, 0
	call CellAddr
	ld hl, wBuf
	ld c, 16
	call QAppendCopy
	pop bc
	inc b
	ld a, b
	cp 9
	jr nz, .row
	ld c, 0
	call CellAddr
	ld hl, wBuf
	ld c, 19
	jp QAppendCopy

TestTickPost:
	ld a, (LCDC_BASE & ~LCDC_OBJ_ON) | LCDC_WIN_ON | LCDC_WIN_9C00
	ld [wShLCDC], a
	ld a, 7
	ld [wShWX], a
	ld [wShLYC], a
	xor a
	ld [wShWY], a
	ld hl, wShadowOAM + 8   ; object 2: screen (HUD_OBJ_X, 0)
	ld a, 0 + OAM_Y_OFS
	ld [hl+], a
	ld a, HUD_OBJ_X + OAM_X_OFS
	ld [hl+], a
	ld a, OBJ_TILE
	ld [hl+], a
	xor a
	ld [hl], a
	ret

; One bank switch by 06's protocol: wCurBank first, then the MBC register,
; then a read of the bank's signature byte.
BankSpin::
	ld a, [wSpinBank]
	xor 1                   ; 2 <-> 3
	ld [wSpinBank], a
IF !DEF(MUT_BANK_ORDER)
	ld [wCurBank], a
	ld [$2000], a
ELSE
	ld [$2000], a           ; mutation: the MBC register first
	ld [wCurBank], a
ENDC
	ld b, a
	ld hl, wSpins
	call Inc16
	ld a, [$4000]
	cp b
	ret z
	ld hl, wBankErr
	jp Inc16
