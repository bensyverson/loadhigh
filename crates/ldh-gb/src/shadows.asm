; 06 ▸ Interrupts step 2's register shadows, as one block: what a
; published frame sets in the LCD's registers, held by main code and
; written by ShadowsPublish when step 2 takes the frame (runtime.asm's
; VBlank), or by main code's stand-in with the LCD off (queue.asm ▸
; FlushPublished). A lag frame leaves the registers as they were, so the
; picture holds. ldh-gb embeds it, and defines SHADOWS, only in a program
; with a shadowed register, and each register is behind its own IF DEF:
; SCX and SCY with a camera, from hCamScx and hCamScy, which queue.asm ▸
; Publish latches from wCamera (camera.asm). The palettes (BGP, OBP0,
; OBP1) a fade shifts join here (project/2026-11-19-cut-on-the-rom.md).

SECTION "shadows.asm:@LINE@:publish", ROM0
; A dies.
ShadowsPublish:
IF DEF(CAMERA)
	ldh a, [hCamScx]
	ldh [rSCX], a
	ldh a, [hCamScy]
	ldh [rSCY], a
ENDC
	ret
