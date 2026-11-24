//! A sprite's frame is castable to and from an integer as an enum is (Ben's
//! ruling, 2026-11-24; 03 ▸ Tile kinds and frames, Revision 1900): `frame
//! as u8` is the frame's index, `k as hero` is frame `k` of sprite `hero`,
//! and a frame of one sprite still never meets another's. The sprite's name
//! is the frame's written type, so it is also a variable's, a field's, a
//! parameter's and an array element's.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .map(|d| d.split(':').next().unwrap_or("").to_owned())
        .collect()
}

const HEAD: &str = "game Drawing { target: dmg, edition: 1 }\nsprite hero 8x8 (a, b, c)\nsprite dot 8x8 (lit, dim)\nvar k: u8 = 1\nvar wide: u16 = 1\nvar signed: i8 = 1\n";

fn in_actor(body: &str) -> String {
    format!("{HEAD}actor H 8x8 sprite hero {{\n  every frame {{ {body} }}\n}}\n")
}

fn in_scene(items: &str, body: &str) -> String {
    format!("{HEAD}{items}\nscene S {{\n  {body}\n  loop {{ yield }}\n}}\nstart S\n")
}

#[test]
fn an_integer_cast_to_the_sprite_is_the_actors_frame() {
    assert_eq!(all(&in_actor("frame = k as hero")), Vec::<String>::new());
}

#[test]
fn any_integer_type_casts_to_a_frame() {
    for k in ["k", "wide", "signed", "(k + 1)"] {
        let src = in_actor(&format!("frame = {k} as hero"));
        assert_eq!(all(&src), Vec::<String>::new(), "{k}");
    }
}

#[test]
fn a_frame_cast_to_an_integer_is_its_index() {
    let src = in_scene(
        "var n: u8 = 0\nvar w: u16 = 0\nvar f: hero = hero.b",
        "n = f as u8\n  w = hero.c as u16\n  n = (f as u8) + 1",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn the_wrapping_cast_goes_both_ways() {
    let src = in_actor("frame = wide as! hero\n    let n: u8 = frame as! u8");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_constant_within_the_frames_is_clean() {
    let src = in_actor("frame = 2 as hero\n    frame = 0 as hero");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_constant_past_the_frames_is_refused_at_check() {
    let src = in_actor("frame = 3 as hero");
    assert_eq!(codes(&src), vec!["D-LITERAL-RANGE"], "{:#?}", all(&src));
    let msg = all(&src).remove(0);
    assert!(msg.contains("3") && msg.contains("hero"), "{msg}");
}

#[test]
fn a_negative_constant_is_refused_at_check() {
    let src = in_actor("frame = -1 as hero");
    assert_eq!(codes(&src), vec!["D-LITERAL-RANGE"], "{:#?}", all(&src));
}

#[test]
fn a_folded_constant_past_the_frames_is_refused_at_check() {
    let src = in_actor("frame = (1 + 5) as hero");
    assert_eq!(codes(&src), vec!["D-LITERAL-RANGE"], "{:#?}", all(&src));
}

#[test]
fn a_wrapping_constant_is_not_judged() {
    let src = in_actor("frame = 9 as! hero");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_frame_of_another_sprite_still_never_mixes() {
    let src = in_actor("frame = k as dot");
    assert_eq!(codes(&src), vec!["D-TYPE-MISMATCH"], "{:#?}", all(&src));
    let src = in_actor("frame = dot.lit");
    assert_eq!(codes(&src), vec!["D-TYPE-MISMATCH"], "{:#?}", all(&src));
    let src = in_scene(
        "var f: hero = hero.a",
        "f = dot.lit\n  let same: bool = f == dot.dim",
    );
    assert_eq!(
        codes(&src),
        vec!["D-TYPE-MISMATCH", "D-TYPE-MISMATCH"],
        "{:#?}",
        all(&src)
    );
}

#[test]
fn a_frame_does_not_cast_to_another_sprites() {
    let src = in_scene("var f: dot = dot.lit", "f = hero.a as dot");
    assert_eq!(codes(&src), vec!["D-TYPE-MISMATCH"], "{:#?}", all(&src));
    assert!(all(&src)[0].contains("frame of hero"), "{:#?}", all(&src));
}

#[test]
fn a_bare_integer_is_still_no_frame() {
    let src = in_actor("frame = k");
    assert_eq!(codes(&src), vec!["D-TYPE-MISMATCH"], "{:#?}", all(&src));
}

#[test]
fn a_frame_casts_to_no_bool_or_fixed_point() {
    let src = in_scene("var b: bool = false", "b = hero.a as bool");
    assert_eq!(codes(&src), vec!["D-TYPE-MISMATCH"], "{:#?}", all(&src));
    let src = in_scene("var x: fx = 0", "x = hero.a as fx");
    assert_eq!(codes(&src), vec!["D-TYPE-MISMATCH"], "{:#?}", all(&src));
}

#[test]
fn the_sprites_name_types_a_var_a_param_a_field_and_an_array() {
    let src = in_scene(
        "var f: hero = hero.a\nvar fs: hero[2]\nrecord Pair { x: hero, n: u8 }\nvar p: Pair = Pair(x: hero.c, n: 0)\nproc show(g: hero) -> u8 { return g as u8 }",
        "f = k as hero\n  fs[0] = f\n  p.x = f\n  k = show(f)\n  k = p.x as u8",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_frame_of_the_wrong_sprite_does_not_pass_a_typed_place() {
    let src = in_scene(
        "var f: hero = hero.a\nproc show(g: hero) {}",
        "f = dot.lit\n  show(dot.dim)",
    );
    assert_eq!(
        codes(&src),
        vec!["D-TYPE-MISMATCH", "D-TYPE-MISMATCH"],
        "{:#?}",
        all(&src)
    );
}

#[test]
fn a_cast_to_a_name_no_sprite_has_is_still_unknown() {
    let src = in_actor("frame = k as nope");
    assert_eq!(codes(&src), vec!["D-UNKNOWN-NAME"], "{:#?}", all(&src));
}

#[test]
fn an_enum_cast_is_unchanged() {
    let src = in_scene(
        "enum Mode { calm, cross }\nvar m: Mode = Mode.calm",
        "m = k as Mode\n  k = m as u8",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A top-level `let` is not followed (typed_index.rs, as for an index): the
/// interpreter's check catches `N as hero` at run time.
#[test]
fn a_top_level_let_is_not_followed_to_its_value() {
    let src = format!(
        "{HEAD}let N: u8 = 5\nactor H 8x8 sprite hero {{\n  every frame {{ frame = N as hero }}\n}}\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A frame is a number under the hood but not an enum: `match f` takes no
/// member arms (matching by member would reach the members machinery of
/// both checkers, leaf Nud4Sx), so the arm says so and names the remedy,
/// instead of D-UNKNOWN-NAME for a frame that is declared.
fn frame_match(arms: &str) -> String {
    in_scene(
        "var f: hero = hero.b\nvar n: u8 = 0",
        &format!("match f {{\n{arms}\n  }}"),
    )
}

#[test]
fn a_frame_arm_by_member_says_a_frame_is_matched_by_its_index() {
    for arm in [
        "hero.a => { n = 1 }",
        ".b => { n = 2 }",
        "dot.lit => { n = 3 }",
    ] {
        let src = frame_match(&format!("    {arm}\n    _ => {{ n = 9 }}"));
        let found = checked(&src);
        assert_eq!(found.len(), 1, "{arm}: {found:#?}");
        let d = &found[0];
        assert_eq!(d.code.name(), "D-TYPE-MISMATCH", "{arm}: {found:#?}");
        assert!(d.message.contains("index"), "{arm}: {}", d.message);
        assert!(!d.message.contains("not declared"), "{arm}: {}", d.message);
        let remedy = d.remedy.as_deref().unwrap_or("");
        assert!(remedy.contains("match f as u8"), "{arm}: {remedy}");
    }
}

#[test]
fn a_frame_matched_by_its_index_is_clean() {
    let src = in_scene(
        "var f: hero = hero.b\nvar n: u8 = 0",
        "match f as u8 {\n    0 => { n = 1 }\n    1 => { n = 2 }\n    _ => { n = 3 }\n  }",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_name_the_sprite_lacks_is_still_unknown() {
    let src = frame_match("    hero.zz => { n = 1 }\n    _ => { n = 9 }");
    assert_eq!(codes(&src), vec!["D-UNKNOWN-NAME"], "{:#?}", all(&src));
    let src = frame_match("    .zz => { n = 1 }\n    _ => { n = 9 }");
    assert_eq!(codes(&src), vec!["D-UNKNOWN-NAME"], "{:#?}", all(&src));
}

#[test]
fn an_enum_match_by_member_is_unchanged() {
    let src = in_scene(
        "enum Mode { calm, cross }\nvar m: Mode = Mode.calm\nvar n: u8 = 0",
        "match m {\n    Mode.calm => { n = 1 }\n    .cross => { n = 2 }\n  }",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A sprite from a sheet, with animations and a part: the frame count the
/// checker reads (`3 as lead` refused, `2 as lead` clean) is the three
/// frames in parentheses, not the part's variants or the animations; the
/// interpreter counts the same list (its frame_casts test).
#[test]
fn the_frame_count_is_the_listed_frames_of_a_sheet_sprite_with_animations() {
    let head = "game D { target: dmg, edition: 1 }\nsprite lead 8x8 from \"lead.png\" (a, b, c) {\n  run: [a, b] every 4\n  idle: [c] every 4\n}\nvar f: lead = lead.a\n";
    let past = format!("{head}scene S {{\n  f = 3 as lead\n  loop {{ yield }}\n}}\nstart S\n");
    assert_eq!(codes(&past), vec!["D-LITERAL-RANGE"], "{:#?}", all(&past));
    assert!(all(&past)[0].contains("max 2"), "{:#?}", all(&past));
    let inside = format!("{head}scene S {{\n  f = 2 as lead\n  loop {{ yield }}\n}}\nstart S\n");
    assert_eq!(all(&inside), Vec::<String>::new());
}
