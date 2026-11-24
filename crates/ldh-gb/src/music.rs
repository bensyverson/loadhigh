//! The music on the ROM (04 §7a ▸ Music, Revision 1369; 06 ▸ VBlank
//! handler step 6; project/2026-11-21-song-path.md ▸ Decisions 3), in a
//! program that declares a `song` alone; any other emits none of it.
//!
//! Three hands keep the state (`lir::Kernel::Music`'s words):
//!
//! - **The statements** (main code, mid-tick) write the language's state:
//!   `wMusicSong` (the song's number, from 1; 0 for none), `wMusicState`
//!   ([`STOPPED`], [`PLAYING`], [`PAUSED`]) and `wMusicReq`, set when the
//!   driver must start the current song from its beginning (another song,
//!   or `rewind`). `MusicPlay` continues the current song, `MusicPause`
//!   and `MusicRewind` do nothing without one, `MusicStop` ends it.
//! - **`MusicPublish`** (main code, as the tick ends, before its `wTicks`
//!   write) hands that to the driver: the mute mask (the scene's
//!   `wVoices`, and pulse two while an inline tone sounds, `wEffTone`),
//!   then a start where asked (`MusicStart`: `hUGE_init` with the song's
//!   descriptor, its bank mapped), then the state the driver holds,
//!   `wMusSong` and `wMusState`, which the layout traces: a driver that
//!   was never started shows no song, so a skipped start diverges at its
//!   tick. A start stops the driver's tick (`wMusRun`) until the frame is
//!   taken, so neither a lag frame's VBlank nor the display-off timer
//!   ticks a song before its frame, nor while `hUGE_init` runs.
//! - **The frame** (`MusicTake`, where a published frame is taken: VBlank
//!   step 2's, `FlushPublished`, or a VBlank after a tick's end in a
//!   program with no write queue) silences the voices of a song that
//!   ended or was replaced (`wMusKill`) and lets the driver tick if the
//!   song plays; then `MusicTick`, at every VBlank and every timer step
//!   with the display off, writes the mask and runs `hUGE_dosound`, the
//!   song's bank mapped around it. The runtime writes the mask byte
//!   itself, never through `hUGE_mute_channel`, which would cut the note.
//!
//! A silenced voice is restarted at level 0, as std.sound's stop does
//! (sound.rs), but only one the mask leaves to the song: the scene's and a
//! running effect's voices are theirs.

use ldh_ir::lir::{Program, RomLayout};

use crate::asm::Asm;
use crate::hugedriver::{DOSOUND, INIT, MUTE_MASK};

/// `wMusicState`'s and `wMusState`'s values, ldh-ir `MusicState::ALL`'s
/// order.
pub const STOPPED: u8 = 0;
pub const PLAYING: u8 = 1;
pub const PAUSED: u8 = 2;

/// Std.sound's `Voice.pulse2` bit in a mask.
const PULSE2: u8 = 1 << 1;

/// Each voice's envelope (or the wave's level) register, and its start
/// register: what a silenced voice gets, as sound.rs's stop (the wave is
/// only turned down, so its start register goes unwritten).
const SILENCE: [(u16, u16); 4] = [
    (0xFF12, 0xFF14),
    (0xFF17, 0xFF19),
    (0xFF1C, 0xFF1E),
    (0xFF21, 0xFF23),
];

/// Whether the program declares a song, so the driver and this are linked.
pub(crate) fn any(p: &Program) -> bool {
    !p.songs.is_empty()
}

/// `DEF MUSIC`, which the runtime's step 6, the timer and the handoff test.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op("DEF MUSIC EQU 1");
    }
}

/// A word the lowering placed, by name, if it did.
fn word(p: &Program, name: &str) -> Option<String> {
    p.memory.symbol(name).map(|s| crate::asm::hex(s.address))
}

/// The statements' routines, the handoff, the take and the tick, and the
/// songs' table: each song's bank and descriptor.
pub(crate) fn code(a: &mut Asm, p: &Program, file: &str) {
    if !any(p) {
        return;
    }
    a.section(file, 1, "music", "ROM0");
    statements(a);
    publish(a, p);
    start(a, p);
    take(a);
    tick(a, p);
    taken(a);
    silence(a);
    a.label("MusicSongs");
    for s in &p.songs {
        let d = s.descriptor();
        a.op(format!("db BANK({d})"));
        a.op(format!("dw {d}"));
    }
}

/// `MusicPlay` (A = the song's number), `MusicPause`, `MusicRewind` and
/// `MusicStop`. Each keeps every register but A and F.
fn statements(a: &mut Asm) {
    a.label("MusicPlay");
    // Song 0 is no song (a zero handle): nothing changes, as in the
    // interpreter.
    a.op("and a");
    a.op("ret z");
    a.op("push hl");
    a.op("ld hl, wMusicSong");
    a.op("cp [hl]");
    a.op("ld [hl], a");
    a.op(format!("ld a, {PLAYING}"));
    a.op("ld [wMusicState], a");
    // The current song continues, playing or paused; another starts.
    let same = a.fresh();
    a.op(format!("jr z, {same}"));
    a.op("ld a, 1");
    a.op("ld [wMusicReq], a");
    a.label(&same);
    a.op("pop hl");
    a.op("ret");

    a.label("MusicPause");
    a.op("ld a, [wMusicSong]");
    a.op("and a");
    a.op("ret z");
    a.op(format!("ld a, {PAUSED}"));
    a.op("ld [wMusicState], a");
    a.op("ret");

    a.label("MusicRewind");
    a.op("ld a, [wMusicSong]");
    a.op("and a");
    a.op("ret z");
    a.op("ld a, 1");
    a.op("ld [wMusicReq], a");
    a.op("ret");

    a.label("MusicStop");
    a.op("xor a");
    a.op("ld [wMusicSong], a");
    a.op("ld [wMusicState], a");
    a.op("ld [wMusicReq], a");
    a.op("ret");
}

/// `MusicPublish`, main code's handoff after the effect player has run
/// (sound.rs ▸ SoundPublish) and before the tick's `wTicks` write.
fn publish(a: &mut Asm, p: &Program) {
    a.label("MusicPublish");
    match word(p, "wVoices") {
        Some(v) => a.op(format!("ld a, [{v}]")),
        None => a.op("xor a"),
    }
    if let Some(tone) = word(p, "wEffTone") {
        // An inline tone holds pulse two while it sounds (04 §7a ▸
        // Effects): its number stays set from its strike to its stop.
        let idle = a.fresh();
        a.op("ld b, a");
        a.op(format!("ld a, [{tone}]"));
        a.op("and a");
        a.op("ld a, b");
        a.op(format!("jr z, {idle}"));
        a.op(format!("or {PULSE2}"));
        a.label(&idle);
    }
    a.op("ld [wMusMask], a");
    let state = a.fresh();
    a.op("ld a, [wMusicReq]");
    a.op("and a");
    a.op(format!("jr z, {state}"));
    a.op("xor a");
    a.op("ld [wMusicReq], a");
    a.op("call MusicStart");
    a.label(&state);
    a.op("ld a, [wMusicState]");
    a.op("ld [wMusState], a");
    a.op(format!("cp {STOPPED}"));
    a.op("ret nz");
    // Stopped: a song the driver held ends, its voices silenced as the
    // frame is taken.
    a.op("ld a, [wMusSong]");
    a.op("and a");
    a.op("ret z");
    a.op("xor a");
    a.op("ld [wMusSong], a");
    a.op("inc a");
    a.op("ld [wMusKill], a");
    a.op("ret");
}

/// `MusicStart`: the driver starts `wMusicSong` from its beginning. The
/// tick stops first, so no interrupt runs the driver while `hUGE_init`
/// does; a song the driver held is silenced at the take. The song's bank
/// is switched in around the call as main code switches one, `hCurBank`
/// first (banks.asm), so an interrupt between restores the right bank.
fn start(a: &mut Asm, p: &Program) {
    a.label("MusicStart");
    a.op("xor a");
    a.op("ld [wMusRun], a");
    let fresh = a.fresh();
    a.op("ld a, [wMusSong]");
    a.op("and a");
    a.op(format!("jr z, {fresh}"));
    a.op("ld a, 1");
    a.op("ld [wMusKill], a");
    a.label(&fresh);
    a.op("ld a, [wMusicSong]");
    a.op("ld [wMusSong], a");
    // HL = MusicSongs + 3 × (n − 1): the song's bank, then its descriptor.
    // In 16 bits, since 3 × (n − 1) passes 255 from the 87th song.
    a.op("dec a");
    a.op("ld c, a");
    a.op("ld b, 0");
    a.op("ld h, b");
    a.op("ld l, c");
    a.op("add hl, hl");
    a.op("add hl, bc");
    a.op("ld bc, MusicSongs");
    a.op("add hl, bc");
    a.op("ld a, [hl+]");
    a.op("ld [wMusBank], a");
    a.op("ld e, [hl]");
    a.op("inc hl");
    a.op("ld d, [hl]");
    let banked = a.bank.banked();
    let mapper = p.cartridge.layout != RomLayout::Plain32k;
    if banked {
        a.op("ldh a, [hCurBank]");
        a.op("push af");
        a.op("ld a, [wMusBank]");
        a.op("ldh [hCurBank], a");
        a.op("ld [$2000], a");
    } else if mapper {
        a.op("ld a, [wMusBank]");
        a.op("ld [$2000], a");
    }
    a.op("ld h, d");
    a.op("ld l, e");
    a.op(format!("call {INIT}"));
    if banked {
        a.op("pop af");
        a.op("ldh [hCurBank], a");
        a.op("ld [$2000], a");
    } else if mapper {
        // Bank 1, which a game that switches no bank keeps mapped.
        a.op("ld a, 1");
        a.op("ld [$2000], a");
    }
    a.op("ret");
}

/// `MusicTake`, where a published frame is taken: a song that ended or
/// was replaced is silenced, and the driver ticks from now on if the song
/// plays. A dies.
fn take(a: &mut Asm) {
    a.label("MusicTake");
    let run = a.fresh();
    a.op("ld a, [wMusKill]");
    a.op("and a");
    a.op(format!("jr z, {run}"));
    a.op("xor a");
    a.op("ld [wMusKill], a");
    a.op("call MusicSilence");
    a.label(&run);
    let set = a.fresh();
    a.op("ld a, [wMusState]");
    a.op(format!("cp {PLAYING}"));
    a.op("ld a, 0");
    a.op(format!("jr nz, {set}"));
    a.op("inc a");
    a.label(&set);
    a.op("ld [wMusRun], a");
    a.op("ret");
}

/// `MusicTick`: the mask, then one `hUGE_dosound`, while the song plays,
/// its bank mapped around the call and the interrupted code's restored
/// from `hCurBank` (06 ▸ Interrupts ▸ Bank-switch protocol). Every
/// register is kept, as an interrupt handler needs. `MusicFrame` is the
/// take and the tick together, for VBlank step 6 beside a taken frame.
fn tick(a: &mut Asm, p: &Program) {
    a.label("MusicFrame");
    a.op("push af");
    a.op("call MusicTake");
    a.op("pop af");
    a.label("MusicTick");
    a.op("push af");
    let idle = a.fresh();
    a.op("ld a, [wMusRun]");
    a.op("and a");
    a.op(format!("jr z, {idle}"));
    a.op("push bc");
    a.op("push de");
    a.op("push hl");
    a.op("ld a, [wMusMask]");
    a.op(format!("ld [{MUTE_MASK}], a"));
    let banked = a.bank.banked();
    let mapper = p.cartridge.layout != RomLayout::Plain32k;
    if banked || mapper {
        a.op("ld a, [wMusBank]");
        a.op("ld [$2000], a");
    }
    a.op(format!("call {DOSOUND}"));
    if banked {
        a.op("ldh a, [hCurBank]");
        a.op("ld [$2000], a");
    } else if mapper {
        a.op("ld a, 1");
        a.op("ld [$2000], a");
    }
    a.op("pop hl");
    a.op("pop de");
    a.op("pop bc");
    a.label(&idle);
    a.op("pop af");
    a.op("ret");
}

/// `MusicTaken`, VBlank step 6 in a program with no write queue: the take
/// where a tick has ended since the last (runtime.asm ▸ MainLoop sets
/// `wMusTake` after its `wTicks` write), then the tick. A dies.
fn taken(a: &mut Asm) {
    a.label("MusicTaken");
    a.op("ld a, [wMusTake]");
    a.op("and a");
    a.op("jr z, MusicTick");
    a.op("xor a");
    a.op("ld [wMusTake], a");
    a.op("jr MusicFrame");
}

/// `MusicSilence`: each voice the mask leaves to the song restarted at
/// level 0 (the wave at volume 0). A dies; B is kept.
fn silence(a: &mut Asm) {
    a.label("MusicSilence");
    a.op("push bc");
    a.op("ld a, [wMusMask]");
    a.op("ld b, a");
    for (v, &(level, start)) in SILENCE.iter().enumerate() {
        let next = a.fresh();
        a.op(format!("bit {v}, b"));
        a.op(format!("jr nz, {next}"));
        if v == 2 {
            a.op("xor a");
            a.op(format!("ldh [${level:04X}], a"));
        } else {
            a.op("ld a, $08");
            a.op(format!("ldh [${level:04X}], a"));
            a.op("ld a, $80");
            a.op(format!("ldh [${start:04X}], a"));
        }
        a.label(&next);
    }
    a.op("pop bc");
    a.op("ret");
}
