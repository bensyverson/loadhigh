//! Review rv165's probes: saved data (ldh-ir sav.rs, ldh-gb saves.asm)
//! and union values (ldh-lower unions.rs, matches.rs) on the ROM against
//! the interpreter.

use std::path::Path;

use gbcli_protocol::{Op, SavArgs};
use ldh_interp::{Control, Interp, RunOptions, TraceShape};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// `source` built and run on the ROM and on the interpreter for `input`;
/// each side's battery after (the ROM's as gbcli's `.sav`).
pub(crate) fn batteries(name: &str, source: &str, input: &str) -> Option<(Vec<u8>, Vec<u8>)> {
    let bin = gbcli()?;
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("lowering: {e}"));
    let lir = crate::built_roms::optimized(lir);
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("emitting: {e}"));
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv165", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(input).unwrap();

    let mut i = Interp::start(&checked, &RunOptions::default()).expect("power-on");
    let mut shape = TraceShape::from_layout(&layout);
    shape.lines = shape.display;
    i.set_shape(shape);
    ldh_interp::drive(&mut i, &input, &mut |_| Control::Go).expect("the interpreter runs it");
    let interp = i.battery().expect("the interpreter saved").to_vec();

    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("serve");
    run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let at: &Path = &work.join("rom.sav");
    serve
        .call(Op::Sav(SavArgs {
            path: at.display().to_string(),
        }))
        .expect("gbcli's sav");
    let rom_bytes = std::fs::read(at).expect("the .sav gbcli wrote");
    Some((interp, rom_bytes))
}

fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    (0..a.len().min(b.len())).find(|&i| a[i] != b[i])
}

/// The saved types beyond saves.rs's: a `bool`, an enum, an `i8`, a `v2`,
/// an `fx` array and a record nesting a record. Each side's `.sav` after
/// one save must be the same bytes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv165_sav_bytes_of_more_saved_types_agree() {
    let src = r#"game SavTypes { target: dmg, edition: 1, sram: 8192 }
enum Mood { calm, angry, sad }
record In { a: i8 = -5, b: u16 = 513 }
record Out { m: Mood = .sad, inner: In, lit: bool = true }
var flag: bool = true saved
var mood: Mood = .angry saved
var tiny: i8 = -100 saved
var pos: v2 = (-7, 300) saved
var fs: fx[2] = [1.25, -0.5] saved
var o: Out saved
scene S {
  wait 2
  save(3)
  loop { yield }
}
start S
"#;
    let Some((interp, rom)) = batteries("types", src, &ticks(6)) else {
        eprintln!("skipped rv165 types: no gbcli or RGBDS");
        return;
    };
    assert_eq!(interp.len(), rom.len());
    assert_eq!(
        first_difference(&interp, &rom),
        None,
        "the ROM's .sav is the interpreter's"
    );
}

/// A `saved` var holding a map handle: the ROM keeps it in its record
/// (ldh-lower saves.rs ▸ unsaveable refuses only text and unions), the
/// interpreter keeps it beside the image (ldh-interp save.rs ▸ image_len
/// has no image for `Storage::Asset`), so the two `.sav` files differ:
/// another stride, another slot count, another header.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv165_saved_map_var_sav_bytes_agree() {
    let src = r#"game SavMap { target: dmg, edition: 1, sram: 8192 }
tiles tt (empty, wall)
map m cell 8 legend { '.': empty, '#': wall } """
#.
"""
map k cell 8 legend { '.': empty, '#': wall } """
.#
"""
var cur: map = m saved
var best: u8 = 9 saved
scene S {
  wait 2
  cur = k
  save(0)
  loop { yield }
}
start S
"#;
    let Some((interp, rom)) = batteries("map", src, &ticks(6)) else {
        eprintln!("skipped rv165 map: no gbcli or RGBDS");
        return;
    };
    assert_eq!(
        interp[..8],
        rom[..8],
        "the headers (magic, edition, slot count, stride) agree"
    );
    assert_eq!(first_difference(&interp, &rom), None);
}

/// A local `var` of a union type held in temporaries, matched, and the
/// local overwritten inside the arm before the binder is read: the
/// interpreter's binder is a value, but held_leaves (matches.rs) keeps a
/// scrutinee already in temporaries in place, so the binder names the
/// local's own payload byte. The local starts from a global, so its tag
/// is a temporary too.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv165_match_binder_of_a_local_var_overwritten_in_the_arm() {
    must_agree(
        "rv165-local-match2",
        r#"game LocalMatch2 { target: dmg, edition: 1 }
union Mini { A, B(k: u8) }
var g: Mini = .B(k: 5)
var got: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    g = .B(k: n)
    var u: Mini = g
    match u {
      .B(k) => {
        u = .B(k: 99)
        got = k
      }
      .A => { got = 200 }
    }
  }
  loop { yield }
}
start S
"#,
        &ticks(8),
    );
}

/// A union local `var` started from a construction holds its tag as a
/// constant (parts.rs ▸ let_parts keeps an `Imm` part as is), so writing
/// another variant to it is a store to that constant, which the lowering
/// passes and ldh-gb refuses as malformed LIR.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv165_union_local_var_takes_another_variant() {
    must_agree(
        "rv165-local-match",
        r#"game LocalMatch { target: dmg, edition: 1 }
union Mini { A, B(k: u8) }
var got: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    var u: Mini = .B(k: n)
    match u {
      .B(k) => {
        u = .A
        got = k
      }
      .A => { got = 200 }
    }
  }
  loop { yield }
}
start S
"#,
        &ticks(8),
    );
}

/// The same through `if let`: interpreter `got` 1, ROM 77 at tick 1.
#[test]
fn rv165_if_let_binder_of_a_local_var_overwritten_in_the_body() {
    must_agree(
        "rv165-local-iflet",
        r#"game LocalIfLet { target: dmg, edition: 1 }
union Mini { A, B(k: u8) }
var got: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    var u: Mini = .B(k: n)
    if let .B(k) = u {
      u = .B(k: 77)
      got = k
    }
  }
  loop { yield }
}
start S
"#,
        &ticks(8),
    );
}

/// Control for rv165_union_local_var_takes_another_variant: a record
/// local `var` started from constants, then written by field. It fails
/// the same way, so the cause predates unions (parts.rs ▸ let_parts
/// keeps a `var` local's constant parts as `Imm`); a union meets it on
/// every construction, its tag always a constant.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv165_record_local_var_written_after_a_constant_start() {
    must_agree(
        "rv165-local-record",
        r#"game LocalRecord { target: dmg, edition: 1 }
record P { a: u8 = 1, b: u8 = 2 }
var got: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    var h: P = P()
    h.a = n
    got = h.a + h.b
  }
  loop { yield }
}
start S
"#,
        &ticks(6),
    );
}

/// A union with a payload swapped field for field from its own binders.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv165_union_rebuilt_from_its_own_binders() {
    must_agree(
        "rv165-swap",
        r#"game UnionSwap { target: dmg, edition: 1 }
union Two { P(a: u8, b: u16), Q(c: u16, d: u8) }
var u: Two = .P(a: 1, b: 700)
var n: u8 = 0
var sum: u16 = 0
scene S {
  every frame {
    n += 1
    match u {
      .P(a, b) => { u = .Q(c: b +% (n as u16), d: a) }
      .Q(c, d) => { u = .P(a: d +% 1, b: c) }
    }
    if let .Q(c, d) = u { sum +%= c +% (d as u16) }
  }
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}
