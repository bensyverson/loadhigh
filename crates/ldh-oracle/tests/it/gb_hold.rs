//! Step 4.6a (project/2026-11-27-typed-backend-design.md ▸ Step 4.6;
//! leaf apJsSU): with `Switches::hold_de`, a second pointer held in `DE`
//! within a call-free region, its bytes read and written through `[de]`
//! and its prologues A1s from `DE`. The text-level cases are in ldh's
//! tests/it/track_hold.rs; here records copied between two `inout`
//! parameters, and two pointers alternating across `if`/`else` and in a
//! loop, agree with the interpreter with it on.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};
use ldh_gb::TrackSwitches as Switches;

const ON: Switches = Switches {
    hold_de: true,
    ..Switches::DEFAULT
};

/// Seven `Voice`s and seven `Inst`s of 41 bytes each, so each array
/// crosses a page inside some element's 40-byte envelope; `strike` copies
/// one's envelope into the other's, as std.sequencer's does, then reads
/// and writes both in turn. `Small`s stay on their page.
const HOLD: &str = r"game GbHold { target: dmg, edition: 1 }
record Env { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4, w: i16 = 300, tail: u8[34] }
record Voice { env: Env, note: u8 = 0 }
record Inst { env: Env, tone: u8 = 7 }
record Small { x: u8 = 5, y: u8 = 6, z: u8 = 7 }
var voices: Voice[7]
var insts: Inst[7]
var smalls: Small[3]
var others: Small[3]
var t: u8 = 0
var sum: u8 = 0
proc strike(inout v: Voice, inout i: Inst, k: u8) {
  v.env = i.env
  v.note = i.tone +% k
  if (k & 1) == 0 {
    v.env.tail[33] = i.env.b
    v.env.tail[32] = i.env.c
  } else {
    v.env.tail[31] = i.env.d +% v.note
    i.tone = v.env.a +% k
  }
  for j in 0..3 {
    v.env.a = v.env.a +% i.env.b
    i.env.c = i.env.c +% v.env.d
  }
  i.env.tail[k & 31] = v.env.tail[33] +% k
  i.env.w = i.env.w +% v.env.w
}
proc swap(inout p: Small, inout q: Small) {
  p.x = q.y
  p.y = q.z
  p.z = q.x +% p.x
  q.x = p.y
}
scene S {
  every frame {
    strike(&voices[t % 7], &insts[(t + 3) % 7], t)
    swap(&smalls[t % 3], &others[(t + 1) % 3])
    sum = sum +% voices[t % 7].env.tail[33] +% insts[t % 7].env.c +% smalls[t % 3].z
    t += 1
  }
  loop { yield }
}
start S
";

/// The scripts' and routines' code of `source`'s assembly under `sw`.
fn code_of(name: &str, source: &str, sw: Switches) -> String {
    let asm = ldh_gb::track_with(sw, || lowered(name, source).expect("emits").1);
    let at = asm.find("\nS0_B0:").expect("the first script");
    asm[at..].to_owned()
}

/// With the switch on, the copy goes through `[de]` and the code is
/// shorter; with it off, nothing touches `DE` there.
#[test]
fn the_copy_between_two_records_goes_through_de() {
    let off = code_of(
        "gbhold",
        HOLD,
        Switches {
            hold_de: false,
            ..ON
        },
    );
    assert!(
        !off.contains("\tld [de], a\n") && !off.contains("\tld a, [de]\n"),
        "{off}"
    );
    let on = code_of("gbhold", HOLD, ON);
    assert!(
        on.contains("\tld [de], a\n") || on.contains("\tld a, [de]\n"),
        "{on}"
    );
    assert!(on.contains("\tpush de\n\tld d, h\n\tld e, l\n"), "{on}");
    assert!(on.len() < off.len(), "{on}");
}

/// The module's smoke: the switch on, the copies and the alternating
/// pointers agree with the interpreter over records that cross a page and
/// records that do not.
#[test]
fn holding_a_pointer_in_de_agrees_with_the_interpreter() {
    ldh_gb::track_with(ON, || must_agree("gbhold", HOLD, &ticks(40)));
}

/// The switch off, the same program agrees (its off side).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_hold_off_agrees_with_the_interpreter() {
    let off = Switches {
        hold_de: false,
        ..ON
    };
    ldh_gb::track_with(off, || must_agree("gbhold-off", HOLD, &ticks(40)));
}

/// What the tracker's record places rest on with a pointer in `DE`
/// (track.rs's doc): no pointer holds a temporary's address, since K2
/// refuses to take one, so a byte through `D` as the base never aliases
/// one (ldh-gb calls.rs ▸ `addr`).
#[test]
fn k2_refuses_the_address_of_a_temporary() {
    use ldh_ir::lir::{Op, Operand};
    let parses = vec![ldh_syntax::check("gbhold", HOLD)];
    let checked = ldh_check::check(&parses);
    let mut lir = ldh_lower::lower(&checked).expect("lowers");
    ldh_gb::emit(&lir).expect("the program as lowered emits");
    lir.scripts[0].blocks[0].ops.insert(
        0,
        Op::Addr {
            dst: 0xC0F0,
            of: Operand::Tmp {
                index: 0,
                ty: ldh_tables::Scalar::U8,
            },
        },
    );
    let err = ldh_gb::emit(&lir).expect_err("K2 of a temporary");
    assert!(format!("{err:?}").contains("the address of"), "{err:?}");
}
