; 06 ▸ Interrupts step 2's register shadows, as one block: what a
; published frame sets in the LCD's registers, held by main code and
; written by ShadowsPublish when step 2 takes the frame (runtime.asm's
; VBlank), or by main code's stand-in with the LCD off (queue.asm ▸
; FlushPublished). A lag frame leaves the registers as they were, so the
; picture holds. ldh-gb embeds it, and defines SHADOWS, only in a program
; with a shadowed register, and each register is behind its own IF DEF:
; SCX and SCY with a camera, from hCamScx and hCamScy, which queue.asm ▸
; Publish latches from wCamera (camera.asm); and BGP and OBP0 with a
; fade, from hPal, which the fade step writes at a tick's start (fade.asm).
; OBP1 is not shadowed: nothing on the ROM writes it.

SECTION "shadows.asm:@LINE@:publish", ROM0
; A dies.
ShadowsPublish:
IF DEF(RASTER)
	call RasterTake         ; the frame's band pages and camera scroll (raster.asm)
ENDC
IF DEF(CAMERA)
	ldh a, [hCamScx]
	ldh [rSCX], a
	ldh a, [hCamScy]
	ldh [rSCY], a
ENDC
IF DEF(FADE)
	ldh a, [hPal]
	ldh [rBGP], a
IF DEF(SPRITES)
	ldh [rOBP0], a
ENDC
ENDC
	ret
