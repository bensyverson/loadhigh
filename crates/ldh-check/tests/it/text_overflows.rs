//! W-TEXT-OVERFLOWS (rulings ▸ Hundred-twenty-fourth round 1, question
//! 960; 08 Revision 1310): a template whose worst-case length passes 128
//! glyphs, the most a text shows (ldh_tables::MAX_TEXT_GLYPHS), or one
//! with no bound, a text that feeds on itself, is warned of. A template's
//! bound is its literal glyphs plus each hole's; a text variable's is the
//! longest value assigned to it, a parameter's the longest argument passed,
//! a `fn`'s result the longest value it returns, a field's the longest
//! value it is given, an element's the longest of its array. The ROM keeps
//! its 128-glyph cut of a copied text and the interpreter its
//! `text_too_long`; this is the warning before either.

use std::path::Path;

/// A 130-glyph literal's text, past the 128 a text shows.
fn long() -> String {
    "A".repeat(130)
}

/// Each W-TEXT-OVERFLOWS of `src`, as `line:col message`, asserting the
/// program checks with no error.
fn overflows(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the program checks: {errors:?}\n{src}");
    checked
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::TextOverflows)
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

fn silent(src: &str) {
    assert_eq!(overflows(src), Vec::<String>::new(), "{src}");
}

/// A scene whose script is `body`, then waits forever.
fn scene(body: &str) -> String {
    format!("scene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n")
}

/// The warning's first wording, at `at`.
fn past(at: &str, max: usize, why: &str) -> String {
    format!("{at} this template can show {max} glyphs ({why}); a text shows at most 128")
}

/// The warning's second wording, at `at`, for a hole that has no bound.
fn unbounded(at: &str, name: &str) -> String {
    format!(
        "{at} this template has no bound: {name} can grow without end, a text that feeds on itself; a text shows at most 128"
    )
}

// ---- a parameter's bound: the longest argument passed ---------------------

#[test]
fn greet_with_short_names_is_silent() {
    silent(&format!(
        "proc greet(name: text) {{\n  text \"HI {{name}}\" at (0, 0) on bg\n}}\n{}",
        scene("  greet(\"ANN\")\n  greet(\"BARTHOLOMEW\")\n")
    ));
}

#[test]
fn a_parameter_given_a_text_past_128_warns_at_the_template_copying_it() {
    let src = format!(
        "proc greet(name: text) {{\n  text \"HI {{name}}\" at (0, 0) on bg\n}}\n{}",
        scene(&format!("  greet(\"ANN\")\n  greet(\"{}\")\n", long()))
    );
    assert_eq!(overflows(&src), [past("2:8", 133, "name up to 130")]);
}

#[test]
fn a_parameter_passed_on_takes_the_callers_bound() {
    let src = format!(
        "proc inner(t: text) {{\n  text \"<{{t}}>\" at (0, 0) on bg\n}}\nproc outer(s: text) {{\n  inner(s)\n}}\n{}",
        scene(&format!("  outer(\"{}\")\n", long()))
    );
    assert_eq!(overflows(&src), [past("2:8", 132, "t up to 130")]);
}

#[test]
fn a_callable_no_one_calls_is_silent() {
    silent(&format!(
        "proc greet(name: text) {{\n  text \"HI {{name}}\" at (0, 0) on bg\n}}\n{}",
        scene("")
    ));
}

#[test]
fn a_default_left_out_is_an_argument_passed() {
    let src = format!(
        "proc greet(name: text = \"{}\") {{\n  text \"HI {{name}}\" at (0, 0) on bg\n}}\n{}",
        long(),
        scene("  greet()\n")
    );
    assert_eq!(overflows(&src), [past("2:8", 133, "name up to 130")]);
}

#[test]
fn an_inout_parameter_written_bounds_the_callers_place() {
    let src = format!(
        "proc put(inout o: text, s: text) {{\n  o = s\n}}\n{}",
        scene(&format!(
            "  var t: text = \"\"\n  put(&t, \"{}\")\n  text \"{{t}}.\" at (0, 0) on bg\n",
            long()
        ))
    );
    assert_eq!(overflows(&src), [past("7:8", 131, "t up to 130")]);
}

#[test]
fn a_fn_results_bound_is_the_longest_value_it_returns() {
    let src = format!(
        "fn label(n: u8) -> text {{\n  if n == 0 {{\n    return \"NONE\"\n  }}\n  return \"{}\"\n}}\n{}",
        long(),
        scene("  text \"[{label(1)}]\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src), [past("8:8", 132, "label(1) up to 130")]);
}

// ---- a variable's bound: the longest value assigned to it -----------------

#[test]
fn a_local_given_a_long_text_once_warns() {
    let src = scene(&format!(
        "  var s: text = \"A\"\n  s = \"{}\"\n  text \"{{s}}!\" at (0, 0) on bg\n",
        long()
    ));
    assert_eq!(overflows(&src), [past("4:8", 131, "s up to 130")]);
}

#[test]
fn a_global_given_a_long_text_in_a_proc_warns_where_it_is_shown() {
    let src = format!(
        "var title: text = \"\"\nproc name_it() {{\n  title = \"{}\"\n}}\n{}",
        long(),
        scene("  name_it()\n  text \"={title}=\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src), [past("7:8", 132, "title up to 130")]);
}

#[test]
fn a_field_given_a_long_text_warns_where_it_is_shown() {
    let src = format!(
        "record Member {{ name: text, hp: u8 }}\nvar m: Member = Member(name: \"ANN\", hp: 1)\n{}",
        scene(&format!(
            "  m.name = \"{}\"\n  text \"{{m.name}}:{{m.hp}}\" at (0, 0) on bg\n",
            long()
        ))
    );
    assert_eq!(
        overflows(&src),
        [past("5:8", 134, "m.name up to 130, m.hp up to 3")]
    );
}

#[test]
fn a_record_built_with_a_long_text_bounds_its_field_everywhere() {
    let src = format!(
        "record Member {{ name: text }}\nproc show(m: Member) {{\n  text \"{{m.name}}?\" at (0, 0) on bg\n}}\n{}",
        scene(&format!("  show(Member(name: \"{}\"))\n", long()))
    );
    assert_eq!(overflows(&src), [past("3:8", 131, "m.name up to 130")]);
}

#[test]
fn an_actors_field_given_a_long_text_by_a_spawn_warns() {
    let src = format!(
        "actor A 8x8 {{\n  label: text = \"\"\n  text \"{{label}}.\" at (0, 0) on bg\n  loop {{ yield }}\n}}\n{}",
        scene(&format!("  spawn A(pos: (0, 0), label: \"{}\")\n", long()))
    );
    assert_eq!(overflows(&src), [past("3:8", 131, "label up to 130")]);
}

// ---- texts picked from constant arrays ------------------------------------

#[test]
fn a_text_picked_from_a_constant_array_takes_its_longest_element() {
    let src = format!(
        "var i: u8 = 0\nlet NAMES = [\"ANN\", \"{}\"]\n{}",
        long(),
        scene("  text \"{NAMES[i]}:\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src), [past("4:8", 131, "NAMES[i] up to 130")]);
}

#[test]
fn a_text_picked_from_a_short_constant_array_is_silent() {
    silent(&format!(
        "var i: u8 = 0\nlet NAMES = [\"ANN\", \"BOB\"]\n{}",
        scene("  text \"{NAMES[i]}:\" at (0, 0) on bg\n")
    ));
}

#[test]
fn a_table_column_takes_its_longest_cell() {
    let src = format!(
        "record Word {{ s: text, n: u8 }}\ntable WORDS: Word (s, n) {{\n  \"HI\" 1\n  \"{}\" 2\n}}\nvar i: u8 = 0\n{}",
        long(),
        scene("  text \"{WORDS[i].s}.\" at (0, 0) on bg\n")
    );
    assert_eq!(overflows(&src), [past("8:8", 131, "WORDS[i].s up to 130")]);
}

// ---- a place with no initializer starts at its type's defaults ---------

/// A record's field defaults reach a place with no initializer: a
/// top-level `var`, an array's elements, an actor's or scene's field
/// with no default, each read through the record's field (03 Revision
/// 203). A field with no default starts at its own type's start.
#[test]
fn a_scene_field_of_a_record_with_no_default_takes_the_records_default() {
    let src = format!(
        "record Msg {{ body: text = \"{}\" }}\nscene S {{\n  m: Msg\n  text \"{{m.body}}.\" at (0, 0) on bg\n  loop {{ yield }}\n}}\nstart S\n",
        long()
    );
    assert_eq!(
        overflows(&src),
        [past("4:8", 131, "m.body up to 130")],
        "{src}"
    );
}

#[test]
fn a_nested_records_field_defaults_reach_through_the_outer_place() {
    let src = format!(
        "record Inner {{ s: text = \"{}\" }}\nrecord Outer {{ inner: Inner }}\nvar o: Outer\n{}",
        long(),
        scene("  text \"{o.inner.s}.\" at (0, 0) on bg\n")
    );
    assert_eq!(
        overflows(&src),
        [past("5:8", 131, "o.inner.s up to 130")],
        "{src}"
    );
}

/// A field of union type with no default starts at the union's first
/// variant, its payload at its defaults (Revision 204).
#[test]
fn a_record_field_of_union_type_with_no_default_takes_the_unions_start() {
    let src = format!(
        "union U {{ A(s: text = \"{}\"), B }}\nrecord R {{ u: U }}\nvar r: R\n{}",
        long(),
        scene("  match r.u {\n    .A(s) => { text \"{s}.\" at (0, 0) on bg }\n    .B => {}\n  }\n")
    );
    assert_eq!(overflows(&src), [past("6:21", 131, "s up to 130")], "{src}");
}

#[test]
fn an_array_of_unions_with_no_initializer_takes_the_first_variants_default() {
    let src = format!(
        "union U {{ A(s: text = \"{}\"), B }}\nvar us: U[2]\nvar i: u8 = 0\n{}",
        long(),
        scene(
            "  match us[i] {\n    .A(s) => { text \"{s}.\" at (0, 0) on bg }\n    .B => {}\n  }\n"
        )
    );
    assert_eq!(overflows(&src), [past("6:21", 131, "s up to 130")], "{src}");
}

#[test]
fn an_actors_field_of_union_type_with_no_default_takes_the_unions_start() {
    let src = format!(
        "union U {{ A(s: text = \"{}\"), B }}\nactor A 8x8 {{\n  u: U\n  match u {{\n    .A(s) => {{ text \"{{s}}.\" at (0, 0) on bg }}\n    .B => {{}}\n  }}\n  loop {{ yield }}\n}}\n{}",
        long(),
        scene("  spawn A(pos: (0, 0))\n")
    );
    assert_eq!(overflows(&src), [past("5:21", 131, "s up to 130")], "{src}");
}

#[test]
fn a_scene_field_of_union_type_with_no_default_takes_the_unions_start() {
    let src = format!(
        "union U {{ A(s: text = \"{}\"), B }}\nscene S {{\n  u: U\n  match u {{\n    .A(s) => {{ text \"{{s}}.\" at (0, 0) on bg }}\n    .B => {{}}\n  }}\n  loop {{ yield }}\n}}\nstart S\n",
        long()
    );
    assert_eq!(overflows(&src), [past("5:21", 131, "s up to 130")], "{src}");
}

/// The records' rule applied to the payload (Revision 204): a payload
/// field of record type with no default starts at the record's fields'
/// defaults, read through them.
#[test]
fn a_union_payload_field_of_record_type_takes_the_records_fields_defaults() {
    let src = format!(
        "record Inner {{ s: text = \"{}\" }}\nunion U {{ A(r: Inner), B }}\nvar u: U\n{}",
        long(),
        scene("  match u {\n    .A(r) => { text \"{r.s}.\" at (0, 0) on bg }\n    .B => {}\n  }\n")
    );
    assert_eq!(
        overflows(&src),
        [past("6:21", 131, "r.s up to 130")],
        "{src}"
    );
}

/// What none of the above feeds: a field with no default starts at empty
/// text, and a short default stays short.
#[test]
fn a_record_field_with_no_default_or_a_short_one_is_silent() {
    for body in ["body: text", "body: text = \"hi\""] {
        let src = format!(
            "record Msg {{ {body} }}\nvar m: Msg\n{}",
            scene("  text \"{m.body}.\" at (0, 0) on bg\n")
        );
        silent(&src);
    }
}

/// A union place with no initializer takes only its first variant's
/// payload defaults: a payload with no default starts at empty text, and
/// a later variant's default never reaches such a place.
#[test]
fn only_a_unions_first_variants_payload_defaults_reach_a_place_with_no_initializer() {
    let src = format!(
        "union U {{ A(s: text), B }}\nvar u: U\n{}",
        scene("  match u {\n    .A(s) => { text \"{s}.\" at (0, 0) on bg }\n    .B => {}\n  }\n")
    );
    silent(&src);
    let src = format!(
        "union U {{ A(s: text = \"x\"), B(s: text = \"{}\") }}\nvar u: U\n{}",
        long(),
        scene(
            "  match u {\n    .A(s) => { text \"{s}.\" at (0, 0) on bg }\n    .B(s) => { text \"{s}.\" at (0, 0) on bg }\n  }\n"
        )
    );
    silent(&src);
}

// ---- a protocol's field ---------------------------------------------------

/// A read through a protocol sees every conforming kind's field, and a
/// write through it (or a spawn through it) bounds each of them; one
/// kind's field never reaches a sibling kind's through the protocol.
#[test]
fn a_read_through_the_protocol_sees_every_conforming_kinds_field() {
    let src = format!(
        "protocol Named {{ label: text }}\nactor A: Named 8x8 {{\n  label: text = \"{}\"\n  loop {{ yield }}\n}}\nproc show(n: Named) {{\n  text \"{{n.label}}\" at (0, 0) on bg\n}}\n{}",
        long(),
        scene("  spawn A(pos: (0, 0))\n  show(A)\n")
    );
    assert_eq!(
        overflows(&src),
        [past("7:8", 130, "n.label up to 130")],
        "{src}"
    );
}

#[test]
fn a_spawn_through_the_protocol_bounds_the_conforming_kinds_field() {
    let src = format!(
        "protocol Named {{ label: text }}\nactor A: Named 8x8 {{\n  label: text = \"\"\n  text \"{{label}}.\" at (0, 0) on bg\n  loop {{ yield }}\n}}\nproc fill(into: pool Named) {{\n  spawn Named(pos: (0, 0), label: \"{}\") in into\n}}\npool nameds: A[4]\nscene S {{\n  fill(nameds)\n  loop {{ yield }}\n}}\nstart S\n",
        long()
    );
    assert_eq!(
        overflows(&src),
        [past("4:8", 131, "label up to 130")],
        "{src}"
    );
}

// ---- holes holding numbers -------------------------------------------------

/// A template of `lit` literal glyphs, then `hole`.
fn with_hole(lit: usize, decl: &str, hole: &str) -> String {
    format!(
        "{decl}\n{}",
        scene(&format!(
            "  text \"{}{hole}\" at (0, 0) on bg\n",
            "A".repeat(lit)
        ))
    )
}

#[test]
fn a_u8_hole_is_three_glyphs_and_a_u16_five() {
    silent(&with_hole(125, "var n: u8 = 0", "{n}"));
    assert_eq!(
        overflows(&with_hole(124, "var n: u16 = 0", "{n}")),
        [past("3:8", 129, "n up to 5")]
    );
}

#[test]
fn a_signed_hole_counts_its_sign_and_plus_signs_an_unsigned_one() {
    assert_eq!(
        overflows(&with_hole(118, "var n: i32 = 0", "{n}")),
        [past("3:8", 129, "n up to 11")]
    );
    assert_eq!(
        overflows(&with_hole(125, "var n: u8 = 0", "{n:+}")),
        [past("3:8", 129, "n up to 4")]
    );
}

#[test]
fn a_width_wider_than_the_digits_is_the_holes_bound() {
    assert_eq!(
        overflows(&with_hole(123, "var n: u8 = 0", "{n:6}")),
        [past("3:8", 129, "n up to 6")]
    );
}

/// The most a width may be (255, the most the ROM's hole descriptors
/// spell, refused past by D-HOLE-FORMAT) still warns here.
#[test]
fn the_most_a_width_may_be_still_warns() {
    assert_eq!(
        overflows(&with_hole(123, "var n: u8 = 0", "{n:255}")),
        [past("3:8", 378, "n up to 255")]
    );
}

#[test]
fn a_fixed_point_hole_is_its_widest_decimal() {
    assert_eq!(
        overflows(&with_hole(121, "var x: fx = 0.0", "{x}")),
        [past("3:8", 129, "x up to 8")]
    );
    // `.2` of an fx: `-128.00`, seven glyphs.
    silent(&with_hole(121, "var x: fx = 0.0", "{x:.2}"));
    assert_eq!(
        overflows(&with_hole(122, "var x: fx = 0.0", "{x:.2}")),
        [past("3:8", 129, "x up to 7")]
    );
}

#[test]
fn a_bool_hole_is_five_glyphs_and_an_enum_its_longest_name() {
    assert_eq!(
        overflows(&with_hole(124, "var b: bool = false", "{b}")),
        [past("3:8", 129, "b up to 5")]
    );
    assert_eq!(
        overflows(&with_hole(
            123,
            "enum Mood { calm, furious }\nvar m: Mood = .calm",
            "{m}"
        )),
        [past("4:8", 130, "m up to 7")]
    );
}

#[test]
fn a_template_of_exactly_128_is_silent() {
    silent(&with_hole(125, "var n: u8 = 0", "{n}"));
    silent(&scene(&format!(
        "  var s: text = \"{}\"\n  text \"{{s}}\" at (0, 0) on bg\n",
        "A".repeat(128)
    )));
}

// ---- a say's text, and where the warning stands -----------------------------

/// Each code `src` draws, in order, errors among them.
fn codes(src: &str) -> Vec<&'static str> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    checked.diagnostics.iter().map(|d| d.code.name()).collect()
}

#[test]
fn a_say_of_known_width_past_128_is_d_text_too_long_alone() {
    let src = format!(
        "var n: u8 = 0\nscene S {{\n  messages rows 4 at row 14\n  await say \"{{n:3}}{}\"\n  loop {{ yield }}\n}}\nstart S\n",
        long()
    );
    assert_eq!(codes(&src), ["D-TEXT-TOO-LONG"]);
}

/// A width past the most a width may be (D-HOLE-FORMAT's) is that code
/// alone in a `say` too: D-TEXT-TOO-LONG's width dropped one past `u32`,
/// so it stays silent beside the refusal.
#[test]
fn a_say_of_a_width_past_the_most_is_d_hole_format_alone() {
    let src = "var n: u8 = 0\nscene S {\n  messages rows 4 at row 14\n  await say \"{n:5000000000}\"\n  loop { yield }\n}\nstart S\n";
    assert_eq!(codes(src), ["D-HOLE-FORMAT"]);
}

/// The same below `u32::MAX`: a width the ROM cannot build is no width, so
/// the say's own length is unknown until it is fixed, and D-TEXT-TOO-LONG
/// waits (review rv225 F3).
#[test]
fn a_say_of_a_width_in_u32_that_the_rom_cannot_build_is_one_refusal() {
    for fmt in ["256", "300", "2560", "0256"] {
        let src = format!(
            "var n: u8 = 0\nscene S {{\n  messages rows 4 at row 14\n  await say \"{{n:{fmt}}}\"\n  loop {{ yield }}\n}}\nstart S\n"
        );
        assert_eq!(codes(&src), ["D-HOLE-FORMAT"], "{{n:{fmt}}}: {src}");
    }
    // Beside literal glyphs a text alone cannot show, the warning is the
    // literal's: the refused width counts its type's widest, not 256, so
    // the width's fault stays D-HOLE-FORMAT's alone.
    let src = format!(
        "var n: u8 = 0\nscene S {{\n  messages rows 4 at row 14\n  await say \"{{n:256}}{}\"\n  loop {{ yield }}\n}}\nstart S\n",
        long()
    );
    assert_eq!(codes(&src), ["W-TEXT-OVERFLOWS", "D-HOLE-FORMAT"]);
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let warned: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::TextOverflows)
        .map(|d| d.message.clone())
        .collect();
    assert_eq!(warned.len(), 1, "{warned:?}\n{src}");
    assert!(
        warned[0].contains("up to 3") && !warned[0].contains("up to 256"),
        "the refused width is not a length: {warned:?}"
    );
}

/// A stored template holding a refused width draws that refusal alone: a
/// width past 255 is no length the template can show, so
/// W-TEXT-OVERFLOWS waits too (review rv225 F3).
#[test]
fn a_stored_template_with_a_refused_width_is_not_warned_of() {
    let src = "var n: u8 = 0\nscene S {\n  text \"{n:256}\" at (0, 0) on bg\n  loop { yield }\n}\nstart S\n";
    assert_eq!(codes(src), ["D-HOLE-FORMAT"]);
    // Nor is the text out of the map: its width is unknown until the width
    // is fixed, so the width's fault is the one report.
    let src = "var n: u8 = 0\nscene S {\n  text \"{n:256}\" at (31, 31) on bg\n  loop { yield }\n}\nstart S\n";
    assert_eq!(codes(src), ["D-HOLE-FORMAT"]);
}

/// A table cell is a stored template, and a text copying it takes its
/// bound; a refused width is neither, so one fault draws one report (review
/// rv225 F3).
#[test]
fn a_table_cell_with_a_refused_width_warns_no_text_copying_it() {
    let src = "var n: u8 = 0\nrecord Row { msg: text }\ntable rows: Row (msg) {\n  \"{n:256}\"\n}\nscene S {\n  text \"{rows[0].msg}\" at (0, 0) on bg\n  loop { yield }\n}\nstart S\n";
    assert_eq!(codes(src), ["D-HOLE-FORMAT"]);
}

#[test]
fn a_say_copying_a_long_parameter_is_warned_of() {
    let src = format!(
        "task speak(s: text) {{\n  await say \"> {{s}}\"\n}}\nscene S {{\n  messages rows 4 at row 14\n  await speak(\"{}\")\n  loop {{ yield }}\n}}\nstart S\n",
        long()
    );
    assert_eq!(overflows(&src), [past("2:13", 132, "s up to 130")]);
}

#[test]
fn the_warning_names_the_item_the_template_is_in() {
    let src = format!(
        "proc greet(name: text) {{\n  text \"HI {{name}}\" at (0, 0) on bg\n}}\n{}",
        scene(&format!("  greet(\"{}\")\n", long()))
    );
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let items: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::TextOverflows)
        .map(|d| (d.severity, d.item.clone()))
        .collect();
    assert_eq!(
        items,
        [(ldh_diag::Severity::Warning, Some("proc greet".to_owned()))]
    );
}

// ---- a text that feeds on itself --------------------------------------------

#[test]
fn a_local_that_feeds_on_itself_in_a_loop_has_no_bound() {
    let src = "scene S {\n  var t: text = \"\"\n  loop {\n    t = \"{t}x\"\n    text t at (0, 0) on bg\n    yield\n  }\n}\nstart S\n";
    assert_eq!(overflows(src), [unbounded("4:9", "t")]);
}

#[test]
fn a_global_fed_on_itself_by_a_handler_has_no_bound() {
    let src = "var log: text = \"\"\nscene S {\n  on press a {\n    log = \"{log}A\"\n  }\n  loop { yield }\n}\nstart S\n";
    assert_eq!(overflows(src), [unbounded("4:11", "log")]);
}

#[test]
fn an_actors_field_fed_on_itself_has_no_bound() {
    let src = format!(
        "actor A 8x8 {{\n  trail: text = \"\"\n  loop {{\n    trail = \"{{trail}}.\"\n    yield\n  }}\n}}\n{}",
        scene("  spawn A(pos: (0, 0))\n")
    );
    assert_eq!(overflows(&src), [unbounded("4:13", "trail")]);
}

#[test]
fn a_text_that_doubles_itself_has_no_bound() {
    let src = scene("  var t: text = \"a\"\n  loop {\n    t = \"{t}{t}\"\n    yield\n  }\n");
    assert_eq!(overflows(&src), [unbounded("4:9", "t")]);
}

#[test]
fn an_inout_parameter_grown_on_each_call_has_no_bound() {
    let src = format!(
        "proc grow(inout s: text) {{\n  s = \"{{s}}x\"\n}}\n{}",
        scene("  var t: text = \"\"\n  loop {\n    grow(&t)\n    yield\n  }\n")
    );
    assert_eq!(overflows(&src), [unbounded("2:7", "s")]);
}

#[test]
fn a_text_fed_back_through_a_fns_parameter_and_result_has_no_bound() {
    let src = format!(
        "fn more(t: text) -> text {{\n  return \"{{t}}+\"\n}}\n{}",
        scene("  var s: text = \"\"\n  loop {\n    s = more(s)\n    yield\n  }\n")
    );
    assert_eq!(overflows(&src), [unbounded("2:10", "t")]);
}

#[test]
fn a_template_reading_an_unbounded_text_has_no_bound_either() {
    let src = "var log: text = \"\"\nscene S {\n  on press a {\n    log = \"{log}A\"\n  }\n  text \"[{log}]\" at (0, 0) on bg\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        overflows(src),
        [unbounded("4:11", "log"), unbounded("6:8", "log")]
    );
}

#[test]
fn copies_that_go_round_without_growing_are_bounded() {
    silent(&scene(
        "  var a: text = \"AB\"\n  var b: text = \"CD\"\n  loop {\n    a = b\n    b = a\n    text \"{a}{b}\" at (0, 0) on bg\n    yield\n  }\n",
    ));
}

#[test]
fn a_text_kept_or_reset_to_a_literal_is_bounded() {
    silent(&scene(
        "  var t: text = \"\"\n  loop {\n    t = if held.a { t } else { \"RESET\" }\n    text \"{t}\" at (0, 0) on bg\n    yield\n  }\n",
    ));
}

// ---- linear and stack-safe -------------------------------------------------

/// How long the chains below are: past the depth a walk that recursed
/// through them could take on the test thread's 2 MiB stack.
const CHAIN: usize = 6000;

/// A chain of `links` procs, each passing its text parameter on to the
/// next, the last showing it in a template on line `3 * links + 2`.
fn chain(links: usize) -> String {
    let mut src = String::new();
    for i in 0..links {
        src.push_str(&format!("proc p{i}(t: text) {{\n  p{}(t)\n}}\n", i + 1));
    }
    src.push_str(&format!(
        "proc p{links}(t: text) {{\n  text \"<{{t}}>\" at (0, 0) on bg\n}}\n"
    ));
    src
}

#[test]
fn a_long_chain_of_text_parameters_is_bounded_from_the_first_call() {
    let src = format!(
        "{}{}",
        chain(CHAIN),
        scene(&format!("  p0(\"{}\")\n", long()))
    );
    let line = 3 * CHAIN + 2;
    assert_eq!(
        overflows(&src),
        [past(&format!("{line}:8"), 132, "t up to 130")]
    );
}

#[test]
fn a_long_chain_of_text_parameters_given_a_short_text_is_silent() {
    silent(&format!("{}{}", chain(CHAIN), scene("  p0(\"HI\")\n")));
}

/// The checker's time on a chain of `links` text parameters given a long
/// text, the warning found, best of three.
fn chain_time(links: usize) -> std::time::Duration {
    let src = format!(
        "{}{}",
        chain(links),
        scene(&format!("  p0(\"{}\")\n", long()))
    );
    (0..3)
        .map(|_| {
            let start = std::time::Instant::now();
            assert_eq!(overflows(&src).len(), 1);
            start.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
#[ignore = "pre-release: a linearity ratio, which a busy core fails by chance"]
fn prerelease_timing_text_bounds_grow_linearly_with_a_chain_of_parameters() {
    let (small, big) = (chain_time(2000), chain_time(8000));
    let ratio = big.as_secs_f64() / small.as_secs_f64();
    // Four times the links: linear is 4, quadratic 16.
    assert!(
        ratio < 8.0,
        "{small:?} at 2000 links, {big:?} at 8000: {ratio:.1}"
    );
}

#[test]
fn a_long_cycle_of_text_globals_that_grows_has_no_bound() {
    let mut src = String::new();
    for i in 0..CHAIN {
        src.push_str(&format!("var v{i}: text = \"\"\n"));
    }
    let mut body = String::new();
    for i in 1..CHAIN {
        body.push_str(&format!("    v{i} = v{}\n", i - 1));
    }
    body.push_str(&format!("    v0 = \"{{v{}}}!\"\n", CHAIN - 1));
    src.push_str(&scene(&format!("  loop {{\n{body}    yield\n  }}\n")));
    let line = CHAIN + 2 + CHAIN;
    assert_eq!(
        overflows(&src),
        [unbounded(&format!("{line}:10"), &format!("v{}", CHAIN - 1))]
    );
}

// ---- every example game is silent ------------------------------------------

#[test]
fn no_example_game_draws_the_warning() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut games = Vec::new();
    for dir in std::fs::read_dir(&root).expect("examples/") {
        let dir = dir.expect("an entry").path();
        let Ok(files) = std::fs::read_dir(&dir) else {
            continue;
        };
        for f in files {
            let f = f.expect("an entry").path();
            if f.extension().is_some_and(|e| e == "ldh") {
                games.push(f);
            }
        }
    }
    assert!(games.len() >= 5, "{games:?}");
    for game in games {
        let src = std::fs::read_to_string(&game).expect("the game's source");
        let parses = [ldh_syntax::check("game.ldh", &src)];
        let checked = ldh_check::check(&parses);
        let warned: Vec<_> = checked
            .diagnostics
            .iter()
            .filter(|d| d.code == ldh_diag::Code::TextOverflows)
            .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
            .collect();
        assert!(warned.is_empty(), "{}: {warned:?}", game.display());
    }
}
