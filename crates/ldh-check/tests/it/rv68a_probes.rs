//! Review rv68a's probes of 6ba5ed0c, 987d7bba and 3654e5a4, and the tests
//! of their fixes (leaf UgHFce): each finding's probe, once ignored as its
//! red test, passes.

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
fn a_write_through_a_pools_first_is_optional_unchecked() {
    let d = one(&format!("{ROCKS}scene S {{\n  rocks.first.hp = 1\n}}\n"));
    assert!(d.starts_with("D-OPTIONAL-UNCHECKED [rocks.first]"), "{d}");
}

#[test]
fn a_write_through_a_pool_parameters_first_is_not_builtin_readonly() {
    let d = one(&format!(
        "{ROCKS}proc f(into: pool Rock) {{\n  into.first.hp = 1\n}}\n"
    ));
    assert!(!d.starts_with("D-BUILTIN-READONLY"), "{d}");
}

/// Every use of a place through `first` gives the read's diagnostic, and
/// `first` or `count` as the place itself stays read-only.
#[test]
fn every_place_through_first_is_the_reads_diagnostic() {
    let read = one(&format!(
        "{ROCKS}var x: u8 = 0\nscene S {{\n  x = rocks.first.hp\n}}\n"
    ));
    assert!(
        read.starts_with("D-OPTIONAL-UNCHECKED [rocks.first] rocks.first may be none here"),
        "{read}"
    );
    for body in [
        "  rocks.first.hp = 1\n",
        "  bump8(&rocks.first.hp)\n",
        "  rocks.first.hp.x = 1\n",
    ] {
        let d = one(&format!(
            "{ROCKS}proc bump8(inout v: u8) {{ v += 1 }}\nscene S {{\n{body}}}\n"
        ));
        assert!(
            d.starts_with("D-OPTIONAL-UNCHECKED [rocks.first] rocks.first may be none here"),
            "{body}: {d}"
        );
    }
    let d = one(&format!(
        "{ROCKS}scene S {{\n  loop {{ yield }}\n}}\ntest T \"t\" in S {{\n  set rocks.first.hp = 2\n}}\n"
    ));
    assert!(d.starts_with("D-OPTIONAL-UNCHECKED [rocks.first]"), "{d}");
    for place in ["rocks.first", "rocks.count"] {
        let d = one(&format!("{ROCKS}scene S {{\n  {place} = 1\n}}\n"));
        assert!(
            d.starts_with(&format!("D-BUILTIN-READONLY [{place}]")),
            "{d}"
        );
    }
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
    // The index's own refusal names the array the same way.
    let d = one("var xs: u8[4] = [0, 0, 0, 0]\nvar f: fx = 0.0\nscene S {\n  xs[(f)] = 1\n}\n");
    assert!(
        d.starts_with("D-TYPE-MISMATCH [f] expected an integer in an index of xs, found fx"),
        "{d}"
    );
}

// ---- F3: a spawn into a name that hides a pool of its name ---------------

const POOLS: &str = "actor Mortal 8x8 {\n  id: u8 = 0\n}\npool mortals: Mortal[3]\n";

/// 6ba5ed0c (spawns.rs ▸ spawn_into_no_pool): where a local, a binder or
/// an actor's field hides the declared pool of its name, the remedy names
/// that pool by the hidden name, `spawn Mortal(…) in mortals, a pool of
/// Mortal`, which, followed, is the same program and the same error.
#[test]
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
fn a_spawn_into_a_field_hiding_a_pool_does_not_offer_the_hidden_name() {
    let d = one(&format!(
        "{POOLS}actor Boss 8x8 {{\n  mortals: u8 = 0\n  every frame {{\n    spawn Mortal() in mortals\n  }}\n}}\n"
    ));
    assert!(
        !d.contains("spawn Mortal(…) in mortals, a pool of Mortal"),
        "{d}"
    );
}

/// The remedy names what hides the pool, by its word; a name that hides
/// no pool still names the kind's pool.
#[test]
fn a_spawn_into_a_name_hiding_a_pool_names_what_hides_it() {
    let hides = |word: &str| {
        format!(
            "| the {word} mortals hides the pool mortals; rename the {word} to spawn into the pool"
        )
    };
    for (src, word) in [
        (
            format!("{POOLS}scene K {{\n  let mortals: u8 = 3\n  spawn Mortal() in mortals\n}}\n"),
            "local",
        ),
        (
            format!(
                "{POOLS}scene K {{\n  for mortals in 0..3 {{\n    spawn Mortal() in mortals\n  }}\n}}\n"
            ),
            "local",
        ),
        (
            format!("{POOLS}proc f(mortals: u8) {{\n  spawn Mortal() in mortals\n}}\n"),
            "parameter",
        ),
        (
            format!(
                "{POOLS}actor Boss 8x8 {{\n  mortals: u8 = 0\n  every frame {{\n    spawn Mortal() in mortals\n  }}\n}}\n"
            ),
            "field",
        ),
    ] {
        let d = one(&src);
        assert!(d.ends_with(&hides(word)), "{word}: {d}");
    }
    let d = one(&format!(
        "{POOLS}scene K {{\n  let n: u8 = 3\n  spawn Mortal() in n\n}}\n"
    ));
    assert!(
        d.ends_with("| spawn Mortal(…) in mortals, a pool of Mortal"),
        "{d}"
    );
}

// ---- F4: cast remedies that do not compile -----------------------------

/// 987d7bba (cast_refusals.rs ▸ no_conversion) pastes the operand's text
/// into each remedy unparenthesized, and offers `!= 0` for any operand:
/// each remedy below, followed, is refused again.
#[test]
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
fn the_vector_remedy_keeps_the_operands_parentheses() {
    let d = one(
        "var v: v2 = (0, 0)\nvar w: v2 = (0, 0)\nvar p: px = 0\nscene S {\n  p = (v + w) as px\n}\n",
    );
    assert!(!d.contains("convert a component, v + w.x as px"), "{d}");
}

#[test]
fn the_to_bool_remedy_compares_only_a_number() {
    let d = one("var d: Dir = .up\nvar o: bool = false\nscene S {\n  o = d as bool\n}\n");
    assert!(!d.contains("d != 0"), "{d}");
    refused_without_defect("var d: Dir = .up\nvar o: bool = false\nscene S {\n  o = d != 0\n}\n");
}

/// Each cast remedy that writes code, followed, types: the written part is
/// what follows the remedy's last `, ` or `write `.
#[test]
fn every_cast_remedy_followed_types() {
    let head =
        "enum E { a, b }\nvar xs: u8[4] = [0, 0, 0, 0]\nvar big: u8[300] = [for i in 0..300: 0]\n";
    let params =
        "a: u8, b: u8, f: fx, o: bool, d: Dir, e: E, v: v2, w: v2, i: xs.Index, j: big.Index";
    for (cast, want) in [
        ("(a == b) as fx", "((a == b) as u8) as fx"),
        ("o as fx", "(o as u8) as fx"),
        ("(v + w) as px", "(v + w).x as px"),
        ("v as px", "v.x as px"),
        ("(a + b) as bool", "(a + b) != 0"),
        ("a as bool", "a != 0"),
        ("f as bool", "f != 0"),
        ("d as bool", "(d as u8) != 0"),
        ("e as bool", "(e as u8) != 0"),
        ("i as bool", "(i as u16) != 0"),
        ("j as bool", "(j as u16) != 0"),
    ] {
        let d = one(&format!(
            "{head}proc g({params}) {{\n  let y = {cast}\n}}\n"
        ));
        let (_, remedy) = d.split_once(" | ").unwrap_or_else(|| panic!("{d}"));
        let written = remedy
            .rsplit_once("write ")
            .or_else(|| remedy.rsplit_once(", "))
            .map(|(_, w)| w)
            .unwrap_or_else(|| panic!("{d}"));
        assert_eq!(written, want, "{cast}: {d}");
        types(&format!(
            "{head}proc g({params}) {{\n  let y = {written}\n}}\n"
        ));
    }
}

// ---- F5: a cast to Dir from a number words Dir as unconvertible ----------

/// `f as Dir` (fx) is "expected Dir … no as converts to Dir", though 03
/// says `k as Dir` converts an integer and `(f as u8) as Dir` types: Dir
/// is an enum target, "an integer", as `f as E` reads.
#[test]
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
fn an_oam_or_bg_member_named_like_a_ring_method_is_unknown() {
    for call in [
        "oam.push(1)",
        "bg.clear()",
        "bg.pop()",
        "oam.top()",
        "oam.size()",
        "bg.push(2)",
    ] {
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
fn a_text_position_split_over_lines_types() {
    types("scene S {\n  text \"hi\" at (\n    0, 0)\n}\n");
}

/// The tree finds a position however it is broken or parenthesized, in a
/// `text` and in a menu, and each coordinate is still checked.
#[test]
fn every_position_shape_is_found_by_the_tree() {
    for at in [
        "(0, 0)",
        "(\n    0,\n    0)",
        "((0), 0)",
        "(0, (0))",
        "((0), (0))",
        "( 0 , 0 )",
        "(\n    (0), 1)",
    ] {
        types(&format!("scene S {{\n  text \"hi\" at {at}\n}}\n"));
        types(&format!(
            "task t() {{\n  let c = await menu [\"A\", \"B\"] at {at} wrap\n}}\n"
        ));
    }
    let d = one("var f: fx = 0.0\nscene S {\n  text \"hi\" at (\n    0, f)\n}\n");
    assert!(d.starts_with("D-TYPE-MISMATCH [f]"), "{d}");
    let d = one("var f: fx = 0.0\ntask t() {\n  let c = await menu [\"A\"] at (\n    f, 0)\n}\n");
    assert!(d.starts_with("D-TYPE-MISMATCH [f]"), "{d}");
}

/// A menu's options sit in nodes of their own: each reaches the typed AST,
/// where `at`, `wrap`, `axis` and `cursor` were dropped with no diagnostic
/// and `disabled` items were a defect unless an `at (` shared their line.
#[test]
fn every_menu_option_reaches_the_typed_ast() {
    let p = probe(
        "sprite arrow 8x8 (rest)\nvar g: bool = false\nscene S {\n  let c = await menu [\"A\", \"B\"] at (1, 2) wrap axis horizontal cursor arrow disabled [if g { 1 } else { 0 }, 1] start 1\n  let d = await menu [\"A\", \"B\"] disabled [1]\n}\n",
    );
    let t = p
        .program
        .unwrap_or_else(|| panic!("{:?} {:?}", p.diags, p.defects));
    assert!(
        t.contains("await menu [\"A\", \"B\"] start 1u8 disabled [(if g then 1u8 else 0u8), 1u8] at (1u8, 2u8) wrap axis horizontal cursor arrow"),
        "{t}"
    );
    assert!(
        t.contains("await menu [\"A\", \"B\"] disabled [1u8]"),
        "{t}"
    );
}

// ---- F8: an edition of a typed top-level let ---------------------------

/// Revision 49: `edition:` takes a constant. `let N = 2` with `N + 1`
/// types; `let N: u8 = 2` with `N` is the defect "a game edition that is
/// no constant: N", though a top-level `let` is a constant.
#[test]
fn an_edition_of_a_typed_let_types() {
    types("let N: u8 = 2\ngame G { target: dmg, edition: N }\nscene S {\n  wait 1\n}\nstart S\n");
    let p = probe(
        "let N: u16 = 3\ngame G { target: dmg, edition: N }\nscene S {\n  wait 1\n}\nstart S\n",
    );
    let t = p.program.expect("a typed AST");
    assert!(t.contains("game G { target: dmg, edition: 3 }"), "{t}");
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
