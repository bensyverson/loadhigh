//! Review rv228's probes of Mul32's per-bit loop off WRAM (commit 10aa75e1,
//! leaf `cxzeCQ`; review rv219 F1). The multiplicand's high half rides in
//! HRAM (`hM32H`), stored by the emitted caller and negated in place by
//! `Mul32S`; these pin the arithmetic at every byte and sign boundary the
//! kernel serves, on the ROM against the interpreter, since a wrong high
//! half corrupts only the values whose bits 16..31 are set. Products are
//! kept within their type: a wrapping one is the interpreter's overflow
//! debug check, not a comparable run.

use crate::rv114_probes::{must_agree, ticks};

/// One multiply a tick, each an edge the fast path can get wrong: a carry
/// out of the low half into the high, the high half alone, both operands
/// dense, one operand all ones, a negative magnitude whose low half is
/// zero (a borrow into the high), a borrow across all four bytes, each
/// sign alone, the result's negation with a high half, a narrow operand's
/// sign extension, and fixed point.
const EDGES: &str = r#"game M32Edges { target: dmg, edition: 1 }
var n: u8 = 0
var ua: u32 = 0
var ub: u32 = 0
var ur: u32 = 0
var ia: i32 = 0
var ib: i32 = 0
var ir: i32 = 0
var fa: fx = 0
var fb: fx = 0
var fr: fx = 0
var s8: i8 = -3
var u8v: u8 = 200
scene S {
  every frame {
    if n == 0 {
      ua = 65535
      ub = 65535
      ur = ua * ub
    }
    if n == 1 {
      ua = 65536
      ub = 65535
      ur = ua * ub
    }
    if n == 2 {
      ua = 4294967295
      ub = 1
      ur = ua * ub
    }
    if n == 3 {
      ua = 1
      ub = 4294967295
      ur = ua * ub
    }
    if n == 4 {
      ua = 0
      ub = 4294967295
      ur = ua * ub
    }
    if n == 5 {
      ia = -65536
      ib = 3
      ir = ia * ib
    }
    if n == 6 {
      ia = -65537
      ib = 3
      ir = ia * ib
    }
    if n == 7 {
      ia = -7
      ib = -13
      ir = ia * ib
    }
    if n == 8 {
      ia = 7
      ib = -13
      ir = ia * ib
    }
    if n == 9 {
      ia = -2147483647
      ib = 1
      ir = ia * ib
    }
    if n == 10 {
      ia = 32768
      ib = 65535
      ir = ia * ib
    }
    if n == 11 {
      ia = s8
      ir = ia * 7
    }
    if n == 12 {
      ua = u8v
      ub = 3
      ur = ua * ub
    }
    if n == 13 {
      fa = -1.5
      fb = 2.0
      fr = fa * fb
    }
    if n == 14 {
      fa = 1.5
      fb = -3.5
      fr = fa * fb
    }
    if n == 15 {
      fa = -0.01171875
      fb = 1.0
      fr = fa * fb
    }
    n += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv228_mul32_agrees_on_the_rom_at_every_byte_and_sign_edge() {
    must_agree("rv228-m32-edges", EDGES, &ticks(18));
}

/// The commit's rule is that the per-bit loop touches no WRAM at all, not
/// only no `[wM32` word (rv219's probe): a read of any other WRAM word
/// added later would slip through that one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv228_the_bit_loop_touches_no_wram_word_at_all() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/ldh-gb/src/math32.asm");
    let asm = std::fs::read_to_string(&path).expect("math32.asm");
    let at = asm.find("\n.bit\n").expect("Mul32's .bit loop");
    let to = at + asm[at..].find("\tret\n").expect("its ret");
    let wram: Vec<&str> = asm[at..to]
        .lines()
        .filter(|l| l.contains("[w") || l.contains(", [w"))
        .collect();
    assert!(wram.is_empty(), "the bit loop touches WRAM: {wram:?}");
}

/// The over-broad side of D-CUT-BODY-WAITS: a `par` whose branches never
/// wait is refused in a cut body. Its two branches run to their end at
/// once, so both executors run it without a wait; this lowers and builds it
/// behind a forced verdict, as the interp's cut_body_stop does, and
/// compares. If this agrees, the refusal is over-broad (F1); if the ROM
/// diverges or refuses, the refusal is right and 08's second wording — "a
/// race or par runs on the tick's walk, and a cut body runs between ticks"
/// (review rv231 F2) — names the cause.
/// `body` in a cut body, lowered and built behind a forced verdict and
/// compared with the interpreter; the verdict's text, empty when they agree.
fn cut_body_agreement(name: &str, body: &str) -> String {
    use ldh_oracle::compare;
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

    use crate::built_roms::build;
    use crate::support::{gbcli, workdir};

    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return String::new();
    };
    let source = format!(
        "game ParNoWait {{ target: dmg, edition: 1 }}\nvar m: u8 = 0\nvar n: u8 = 0\nvar after: u8 = 0\nscene S {{\n  wait 1\n  cut {{\n    {body}\n  }}\n  after = 1\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let file = format!("{name}.ldh");
    let parses = vec![ldh_syntax::check(&file, &source)];
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert!(
        errors.is_empty() || errors == ["D-CUT-BODY-WAITS"],
        "another refusal: {errors:?}"
    );
    let mut checked = checked;
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let lir = crate::built_roms::optimized(lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("rv228", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        eprintln!("skipped: gbcli has no RGBDS");
        return String::new();
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the layout");
    let input = ldh_ir::Input::from_json(&ticks(4)).unwrap();
    let mut serve =
        Serve::start(&bin, &work, Some((&format!("rv228-{name}"), &rom))).expect("gbcli serve");
    let records = run_rom(&mut serve, &plan, &input).expect("the ROM runs it");
    let mut shape = ldh_interp::TraceShape::from_layout(&layout);
    shape.lines = shape.display;
    let interpreted =
        ldh_interp::trace_shaped(&checked, &input, shape).expect("the interpreter runs it");
    let v = compare(&interpreted, &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "nothing compared");
    if v.agrees() {
        String::new()
    } else {
        v.to_string()
    }
}

/// The control: a plain body agrees behind the same forced path.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv228_a_plain_cut_body_builds_behind_a_forced_verdict() {
    let v = cut_body_agreement("rv228-plain-body", "m = 1\n    n = 2");
    assert!(v.is_empty(), "{v}");
}

/// A `par` with no wait in a cut body: the checker refuses it, and 08's
/// second wording names the cause (review rv231 F2): a race or par runs on
/// the tick's walk, and a cut body runs between ticks. Behind a forced
/// verdict the ROM never resumes the trail past the body (`after` stays 0
/// where the interpreter reaches 1), so a `race`/`par` in a body cannot run
/// between ticks on the ROM at all. This pins that evidence.
#[test]
fn rv228_a_par_with_no_wait_in_a_cut_body_diverges_behind_a_forced_verdict() {
    let v = cut_body_agreement("rv228-par-nowait", "par { m = 1 } with { n = 2 }");
    assert!(
        v.contains("vars.after"),
        "the executors now agree, so the refusal's cause is the par's waits alone: {v:?}"
    );
}
