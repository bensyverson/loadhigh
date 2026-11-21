; 06 ▸ Interrupts step 2's register shadows, as one block: what a
; published frame sets in the LCD's registers, held by main code and
; written by ShadowsPublish when step 2 takes the frame (runtime.asm's
; VBlank), or by main code's stand-in with the LCD off (queue.asm ▸
; FlushPublished). A lag frame leaves the registers as they were, so the
; picture holds. ldh-gb embeds it, and defines SHADOWS, only in a program
; with a shadowed register, and each register is behind its own IF DEF:
; SCX and SCY with a camera, from hCamScx and hCamScy, which queue.asm ▸
; Publish latches from wCamera (camera.asm); and BGP and OBP0 with a
; fade, from hPal, which the fade step writes at a tick's start (fade.asm);
; and BGP with `bg.pal`, from wBgPal, or with a fade too from wBgp, its
; shades through hPal's, composed as the tick publishes (bg_pal.asm).
; OBP1 is not shadowed: nothing on the ROM writes it.

SECTION "shadows.asm:@LINE@:publish", ROM0
; A dies.
ShadowsPublish:
IF DEF(CAMERA) && !DEF(RASTER)  ; with bands RasterShow writes line 0's scroll
	ldh a, [hCamScx]
	ldh [rSCX], a
	ldh a, [hCamScy]
	ldh [rSCY], a
ENDC
IF DEF(FADE)
	ldh a, [hPal]
IF !DEF(BGPAL)
	ldh [rBGP], a
ENDC
IF DEF(SPRITES)
	ldh [rOBP0], a
ENDC
ENDC
IF DEF(BGPAL)
IF DEF(FADE)
	ld a, [wBgp]
ELSE
	ld a, [wBgPal]
ENDC
	ldh [rBGP], a
ENDC
	ret
