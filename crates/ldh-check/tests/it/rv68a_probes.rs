//! Review rv68a's probes of 6ba5ed0c, 987d7bba and 3654e5a4. Each failing
//! probe is marked `#[ignore = "rv68a F<n>: …"]` so it is the fix's red test.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn probe(src: &str) -> ProgramProbe {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    elaborated(&[p])
}

/// The elaborator's one diagnostic, with no defect.
#[track_caller]
fn one(src: &str) -> String {
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}\n{src}", p.diags);
    p.diags[0].clone()
}

/// The program types with no diagnostic and no defect.
#[track_caller]
fn types(src: &str) {
    let p = probe(src);
    assert!(
        p.defects.is_empty() && p.diags.is_empty() && p.earlier.is_empty(),
        "{src}\n diags {:?}\n earlier {:?}\n defects {:?}",
        p.diags,
        p.earlier,
        p.defects
    );
    assert!(p.program.is_some(), "{src}");
}

/// The program is refused with a diagnostic and no defect.
#[track_caller]
fn refused_without_defect(src: &str) {
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert!(!p.diags.is_empty() || !p.earlier.is_empty(), "{src}");
}

// ---- F1: a write through a pool's `first` -------------------------------

const ROCKS: &str = "actor Rock 8x8 {\n  hp: u8 = 0\n}\npool rocks: Rock[3]\n";

/// 3654e5a4 (place.rs ▸ pool_member_place) refuses every place whose
/// segment after a pool is `first`, so `rocks.first.hp = 1`, a write of
/// the actor's `hp`, not of `first`, is D-BUILTIN-READONLY with the
/// remedy "read rocks.first instead". The read `x = rocks.first.hp` is
/// D-OPTIONAL-UNCHECKED, and `rocks.first?.hp = 1` types: the write
/// should be the read's code, whose remedy compiles.
#[test]
#[ignore = "rv68a F1: a write through rocks.first is D-BUILTIN-READONLY, not D-OPTIONAL-UNCHECKED"]
fn a_write_through_a_pools_first_is_optional_unchecked() {
    let d = one(&format!("{ROCKS}scene S {{\n  rocks.first.hp = 1\n}}\n"));
    assert!(d.starts_with("D-OPTIONAL-UNCHECKED [rocks.first]"), "{d}");
}

#[test]
#[ignore = "rv68a F1: a write through a pool parameter's first is D-BUILTIN-READONLY"]
fn a_write_through_a_pool_parameters_first_is_not_builtin_readonly() {
    let d = one(&format!(
        "{ROCKS}proc f(into: pool Rock) {{\n  into.first.hp = 1\n}}\n"
    ));
    assert!(!d.starts_with("D-BUILTIN-READONLY"), "{d}");
}

#[test]
fn the_chained_write_through_first_types() {
    types(&format!("{ROCKS}scene S {{\n  rocks.first?.hp = 1\n}}\n"));
}

// ---- F2: an index place whose index is parenthesized --------------------

/// 6ba5ed0c (place.rs ▸ indexed_base) cuts the base's text at the index
/// expression's start, trimming one `[`; the elaborator's tree drops the
/// parentheses, so `k[(1)] = 3` is reported at `k[(`, and the message and
/// remedy read "k[( is a u8".
#[test]
#[ignore = "rv68a F2: an index place with a parenthesized index is reported at `k[(`"]
fn an_index_place_with_a_parenthesized_index_is_reported_at_the_base() {
    for index in ["(1)", "((1))", "(x + 1)"] {
        let d = one(&format!(
            "var x: u8 = 0\nscene S {{\n  var k: u8 = 2\n  k[{index}] = 3\n}}\n"
        ));
        assert!(
            d.starts_with("D-TYPE-MISMATCH [k] expected an array in an index, found u8 (k)"),
            "{index}: {d}"
        );
    }
}

// ---- F3: a spawn into a name that hides a pool of its name ---------------

const POOLS: &str = "actor Mortal 8x8 {\n  id: u8 = 0\n}\npool mortals: Mortal[3]\n";

/// 6ba5ed0c (spawns.rs ▸ spawn_into_no_pool): where a local, a binder or
/// an actor's field hides the declared pool of its name, the remedy names
/// that pool by the hidden name, `spawn Mortal(…) in mortals, a pool of
/// Mortal`, which, followed, is the same program and the same error.
#[test]
#[ignore = "rv68a F3: the remedy names the pool the local hides, which does not compile"]
fn a_spawn_into_a_local_hiding_a_pool_does_not_offer_the_hidden_name() {
    for body in [
        "  let mortals: u8 = 3\n  spawn Mortal() in mortals\n",
        "  for mortals in 0..3 {\n    spawn Mortal() in mortals\n  }\n",
    ] {
        let d = one(&format!("{POOLS}scene K {{\n{body}}}\n"));
        assert!(
            d.starts_with("D-TYPE-MISMATCH [mortals] expected a pool in spawn"),
            "{d}"
        );
        assert!(
            !d.contains("spawn Mortal(…) in mortals, a pool of Mortal"),
            "a remedy that, followed, is this program:\n{d}"
        );
    }
}

#[test]
#[ignore = "rv68a F3: the remedy names the pool the field hides, which does not compile"]
fn a_spawn_into_a_field_hiding_a_pool_does_not_offer_the_hidden_name() {
    let d = one(&format!(
        "{POOLS}actor Boss 8x8 {{\n  mortals: u8 = 0\n  every frame {{\n    spawn Mortal() in mortals\n  }}\n}}\n"
    ));
    assert!(
        !d.contains("spawn Mortal(…) in mortals, a pool of Mortal"),
        "{d}"
    );
}

// ---- F4: cast remedies that do not compile -----------------------------

/// 987d7bba (cast_refusals.rs ▸ no_conversion) pastes the operand's text
/// into each remedy unparenthesized, and offers `!= 0` for any operand:
/// each remedy below, followed, is refused again.
#[test]
#[ignore = "rv68a F4: the bool-to-fx remedy drops the operand's parentheses"]
fn the_bool_to_fixed_remedy_keeps_the_operands_parentheses() {
    let src = "var a: u8 = 0\nvar b: u8 = 0\nvar f: fx = 0.0\nscene S {\n  f = (a == b) as fx\n}\n";
    let d = one(src);
    assert!(d.contains("((a == b) as u8) as fx"), "{d}");
    // What it offers today is refused again.
    refused_without_defect(
        "var a: u8 = 0\nvar b: u8 = 0\nvar f: fx = 0.0\nscene S {\n  f = (a == b as u8) as fx\n}\n",
    );
}

#[test]
#[ignore = "rv68a F4: the vector remedy drops the operand's parentheses"]
fn the_vector_remedy_keeps_the_operands_parentheses() {
    let d = one(
        "var v: v2 = (0, 0)\nvar w: v2 = (0, 0)\nvar p: px = 0\nscene S {\n  p = (v + w) as px\n}\n",
    );
    assert!(!d.contains("convert a component, v + w.x as px"), "{d}");
}

#[test]
#[ignore = "rv68a F4: `compare it, d != 0` is offered for a Dir, which != 0 refuses"]
fn the_to_bool_remedy_compares_only_a_number() {
    let d = one("var d: Dir = .up\nvar o: bool = false\nscene S {\n  o = d as bool\n}\n");
    assert!(!d.contains("d != 0"), "{d}");
    refused_without_defect("var d: Dir = .up\nvar o: bool = false\nscene S {\n  o = d != 0\n}\n");
}

// ---- F5: a cast to Dir from a number words Dir as unconvertible ----------

/// `f as Dir` (fx) is "expected Dir … no as converts to Dir", though 03
/// says `k as Dir` converts an integer and `(f as u8) as Dir` types: Dir
/// is an enum target, "an integer", as `f as E` reads.
#[test]
#[ignore = "rv68a F5: f as Dir says no as converts to Dir"]
fn a_cast_to_dir_from_a_fixed_names_an_integer() {
    let d = one("var f: fx = 0.0\nvar d: Dir = .up\nscene S {\n  d = f as Dir\n}\n");
    assert!(d.contains("expected an integer"), "{d}");
    assert!(!d.contains("no as converts to Dir"), "{d}");
    types("var f: fx = 0.0\nvar d: Dir = .up\nscene S {\n  d = (f as u8) as Dir\n}\n");
}

// ---- F6: oam/bg members named like a ring method, as a statement ---------

/// 987d7bba (builtin_names.rs ▸ place_method_call) is reached only for a
/// method name that is no ring's; `oam.push(1)` or `bg.clear()` as a call
/// statement goes down the ring path and stays the defect "the place oam",
/// where Revision 50 makes any member neither has D-UNKNOWN-NAME (as
/// `let a = bg.pop()` is).
#[test]
#[ignore = "rv68a F6: oam.push(1) and bg.clear() as statements stay defects"]
fn an_oam_or_bg_member_named_like_a_ring_method_is_unknown() {
    for call in ["oam.push(1)", "bg.clear()", "bg.pop()"] {
        let d = one(&format!("scene S {{\n  {call}\n}}\n"));
        assert!(d.starts_with("D-UNKNOWN-NAME"), "{call}: {d}");
    }
}

// ---- F7: a text position split over lines -----------------------------

/// forms.rs ▸ position finds a pair written as two operands by the text
/// before each on its own line, so `at (` then a newline drops the
/// statement: "a part dropped with no diagnostic". 987d7bba's at_paren
/// widened that search for `((0), 0)` and left this.
#[test]
#[ignore = "rv68a F7: a text position broken after `at (` is dropped with no diagnostic"]
fn a_text_position_split_over_lines_types() {
    types("scene S {\n  text \"hi\" at (\n    0, 0)\n}\n");
}

// ---- F8: an edition of a typed top-level let ---------------------------

/// Revision 49: `edition:` takes a constant. `let N = 2` with `N + 1`
/// types; `let N: u8 = 2` with `N` is the defect "a game edition that is
/// no constant: N", though a top-level `let` is a constant.
#[test]
#[ignore = "rv68a F8: edition: N with a typed top-level let is a defect"]
fn an_edition_of_a_typed_let_types() {
    types("let N: u8 = 2\ngame G { target: dmg, edition: N }\nscene S {\n  wait 1\n}\nstart S\n");
}

// ---- checked and sound ---------------------------------------------------

#[test]
fn every_cast_04_s6_gives_types_with_its_conversion() {
    let head = "enum E { a, b }\nrecord Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1\n}\nvar xs: u8[4] = [0, 0, 0, 0]\nvar big: u8[300] = [for i in 0..300: 0]\nsprite lead 16x16 (rest) part hat (bare, wide)\n";
    let params = "a: u8, f: fx, o: bool, dr: Dir, e: E, i: xs.Index, j: big.Index, r: foes.Row";
    for (cast, printed) in [
        ("a as Dir", "as.int_enum<Dir>(a)"),
        ("a as lead.Hat", "as.int_enum<lead.Hat>(a)"),
        ("i as big.Index", "as.int_index<big.Index>(i)"),
        ("r as xs.Index", "as.int_index<xs.Index>(r)"),
        ("j as foes.Row", "as.int_row<foes.Row>(j)"),
        ("dr as u8", "as.tag_int<u8>(dr)"),
        ("e as i8", "as.tag_int<i8>(e)"),
        ("o as u16", "as.bool_int<u16>(o)"),
        ("f as u8", "as<u8>(f)"),
        ("r as Foe", "row_record<Foe>(r)"),
    ] {
        let p = probe(&format!(
            "{head}proc g({params}) {{\n  let y = {cast}\n}}\n"
        ));
        let t = p.program.unwrap_or_else(|| panic!("{cast}: {:?}", p.diags));
        assert!(t.contains(printed), "{cast}:\n{t}");
    }
}

#[test]
fn a_kill_of_an_if_of_actors_and_a_spawn_into_a_kind_pool_parameter_type() {
    types(
        "actor Shot 8x8 {\n}\npool shots: Shot[3]\nvar x: u8 = 0\nproc fire(into: pool Shot) {\n  spawn Shot() in into\n}\nscene K {\n  fire(shots)\n  for s in shots {\n    kill (if x == 0 { s } else { s })\n  }\n}\n",
    );
}
