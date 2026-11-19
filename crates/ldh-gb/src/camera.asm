; `camera` (04 §7 ▸ Camera; leaf hvUY9C): ldh-gb embeds this in a program
; whose LIR keeps a camera, having defined CAMERA, rSCX and rSCY. wCamera
; holds x, then y, each a `px` (3 bytes, low byte first: a fraction byte,
; then the whole pixels' two); wCamMax the showing scene's bound, x then
; y, each a u16 of whole pixels, which the scene's start stores. The
; frame publishes the whole pixels' low bytes as SCX and SCY (queue.asm ▸
; Publish, runtime.asm's VBlank step 2), and phase 6 takes the whole
; pixels off each sprite's position (sprites.asm ▸ ObjActor).

; One axis held between 0 and its bound, as the interpreter's view.rs ▸
; clamp_camera holds it: a negative value (bit 23) is 0, one past the
; bound is the bound with no fraction. \1 = the axis's bytes, \2 = its
; bound's. A and B die.
MACRO CAMERA_AXIS
	ld a, [\1 + 2]
	bit 7, a
	jr nz, .zero\@
	ld b, a
	ld a, [\2 + 1]
	cp b
	jr c, .hold\@           ; the bound's high byte is below the value's
	jr nz, .done\@
	ld a, [\1 + 1]
	ld b, a
	ld a, [\2]
	cp b
	jr c, .hold\@
	jr nz, .done\@
	ld a, [\1]              ; whole pixels at the bound: held if a fraction is over
	and a
	jr z, .done\@
.hold\@
	xor a
	ld [\1], a
	ld a, [\2]
	ld [\1 + 1], a
	ld a, [\2 + 1]
	ld [\1 + 2], a
	jr .done\@
.zero\@
	xor a
	ld [\1], a
	ld [\1 + 1], a
	ld [\1 + 2], a
.done\@
ENDM

SECTION "camera.asm:@LINE@:hram", HRAM
hCamScx:: db            ; the published frame's SCX
hCamScy:: db            ; and SCY

SECTION "camera.asm:@LINE@:clamp", ROM0
; After each write to `camera`. A and B die; C, DE and HL are kept.
CameraClamp:
	CAMERA_AXIS wCamera, wCamMax
	CAMERA_AXIS wCamera + 3, wCamMax + 2
	ret

; Step 2's register shadows (06 ▸ Interrupts), from a published frame:
; SCX and SCY. A lag frame leaves them as they were, so the picture
; holds. A dies.
CameraScroll:
	ldh a, [hCamScx]
	ldh [rSCX], a
	ldh a, [hCamScy]
	ldh [rSCY], a
	ret
