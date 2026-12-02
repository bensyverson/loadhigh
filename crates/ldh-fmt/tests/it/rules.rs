//! Each rule of 08 ▸ `ldh fmt`, one case or a few, and the choices its
//! Revisions record where 08 is silent.

use ldh_diag::Code;
use ldh_fmt::{FmtError, format};

use crate::support::{assert_canonical, assert_fmt, fmt};

// ---- indentation -----------------------------------------------------------

#[test]
fn indentation_is_two_spaces_a_level() {
    assert_fmt(
        "actor A 8x8 {\n    hp: u8 = 0\n    every frame {\n          if hp > 0 {\n     hp -= 1\n            }\n    }\n}\n",
        "actor A 8x8 {\n  hp: u8 = 0\n  every frame {\n    if hp > 0 {\n      hp -= 1\n    }\n  }\n}\n",
    );
}

#[test]
fn tabs_and_trailing_spaces_go() {
    assert_fmt("scene S {\t\n\tx = 1   \n}  \n", "scene S {\n  x = 1\n}\n");
}

#[test]
fn a_bracket_list_over_lines_indents_one_level_inside_it() {
    assert_canonical(
        "scene S {\n  f(\n    a,\n    b,\n  )\n  let xs: u8[3] = [\n    1, 2,\n    3,\n  ]\n}\n",
    );
    assert_fmt(
        "scene S {\n  f(a,\n          b)\n}\n",
        "scene S {\n  f(a,\n    b)\n}\n",
    );
}

#[test]
fn a_line_that_goes_on_with_a_statement_indents_one_more_level() {
    assert_fmt(
        "scene S {\n  let x = a +\n  b\n  voices pulse1,\n  noise\n}\n",
        "scene S {\n  let x = a +\n    b\n  voices pulse1,\n    noise\n}\n",
    );
    assert_fmt(
        "animtiles w (a, b)\n(c, d)\nevery 4\nsprite s 8x8 (a)\npart hat (b, c)\n",
        "animtiles w (a, b)\n  (c, d)\n  every 4\nsprite s 8x8 (a)\n  part hat (b, c)\n",
    );
}

#[test]
fn a_parts_shifts_space_their_lists_like_its_variants() {
    assert_fmt(
        "sprite s 8x8 (a, b)\npart w (x, y)\npart hat from \"h.png\" (p, q)\nshift   w.x(b:(0,-5))   except(q)\n",
        "sprite s 8x8 (a, b)\n  part w (x, y)\n  part hat from \"h.png\" (p, q)\n  shift w.x (b: (0, -5)) except (q)\n",
    );
}

#[test]
fn a_block_opened_on_a_continued_line_indents_from_its_statement() {
    assert_fmt(
        "scene S {\n  if a &&\n  b {\n  x = 1\n  }\n}\n",
        "scene S {\n  if a &&\n    b {\n    x = 1\n  }\n}\n",
    );
}

#[test]
fn a_block_after_parameters_over_lines_indents_from_its_item() {
    assert_fmt(
        "proc land(a: u8,\n          b: u8) -> bool {\n  return true\n}\n",
        "proc land(a: u8,\n  b: u8) -> bool {\n  return true\n}\n",
    );
}

#[test]
fn match_arms_and_table_rows_are_not_continued_lines() {
    assert_canonical(
        "fn f(s: text) -> u8 {\n  match s {\n    \"a\" => 1,\n    _ => 0\n  }\n  return 0\n}\n",
    );
}

#[test]
fn crlf_line_ends_become_lf() {
    assert_fmt("scene S {\r\n  x = 1\r\n}\r\n", "scene S {\n  x = 1\n}\n");
}

#[test]
fn the_file_ends_with_one_newline() {
    assert_fmt("let A: u8 = 1", "let A: u8 = 1\n");
    assert_fmt("let A: u8 = 1\n\n\n", "let A: u8 = 1\n");
    assert_eq!(fmt(""), "");
    assert_eq!(fmt("\n\n  \n"), "");
}

// ---- one statement per line ------------------------------------------------

#[test]
fn a_semicolon_splits_statements() {
    assert_fmt(
        "scene S {\n  a = 1; b = 2\n}\n",
        "scene S {\n  a = 1\n  b = 2\n}\n",
    );
    assert_fmt(
        "let A: u8 = 1; let B: u8 = 2\n",
        "let A: u8 = 1\nlet B: u8 = 2\n",
    );
}

#[test]
fn a_split_inside_a_one_line_block_opens_the_block() {
    assert_fmt(
        "scene S {\n  if x { a = 1; b = 2 }\n}\n",
        "scene S {\n  if x {\n    a = 1\n    b = 2\n  }\n}\n",
    );
    assert_fmt(
        "scene S {\n  if p { x += 1; l = 0 } else { y += 1; l = 1 }\n}\n",
        "scene S {\n  if p {\n    x += 1\n    l = 0\n  } else {\n    y += 1\n    l = 1\n  }\n}\n",
    );
    assert_fmt(
        "scene S {\n  if a { if b { x = 1; y = 2 } }\n}\n",
        "scene S {\n  if a {\n    if b {\n      x = 1\n      y = 2\n    }\n  }\n}\n",
    );
}

#[test]
fn a_block_without_a_semicolon_stays_on_its_line() {
    assert_canonical("scene S {\n  if x { a = 1 } else { b = 2 }\n}\n");
}

#[test]
fn a_semicolon_with_nothing_after_it_goes() {
    assert_fmt("scene S {\n  a = 1;\n}\n", "scene S {\n  a = 1\n}\n");
    assert_fmt(
        "scene S {\n  if x { a = 1; }\n}\n",
        "scene S {\n  if x { a = 1 }\n}\n",
    );
}

// ---- braces ------------------------------------------------------------------

#[test]
fn a_brace_after_else_joins_its_line() {
    assert_fmt(
        "scene S {\n  if x { a = 1 } else\n  { a = 2 }\n}\n",
        "scene S {\n  if x { a = 1 } else { a = 2 }\n}\n",
    );
}

#[test]
fn else_with_and_finally_sit_between_their_braces() {
    assert_fmt(
        "scene S {\n  if x {a = 1}else{a = 2}\n  race {wait 40}with{wait press a}finally{clear(fixed)}\n}\n",
        "scene S {\n  if x { a = 1 } else { a = 2 }\n  race { wait 40 } with { wait press a } finally { clear(fixed) }\n}\n",
    );
}

#[test]
fn an_empty_block_is_two_braces() {
    assert_fmt(
        "scene S {\n  match x {\n    .a => { }\n  }\n}\n",
        "scene S {\n  match x {\n    .a => {}\n  }\n}\n",
    );
}

// ---- spaces ------------------------------------------------------------------

#[test]
fn binary_operators_take_spaces_and_commas_one_after() {
    assert_fmt(
        "scene S {\n  x=a+b*  c\n  f(a,b ,c)\n  y = - z\n  if !(a<b) {x+=1}\n  z = p?.hp??0\n}\n",
        "scene S {\n  x = a + b * c\n  f(a, b, c)\n  y = -z\n  if !(a < b) { x += 1 }\n  z = p?.hp ?? 0\n}\n",
    );
}

#[test]
fn types_ranges_members_and_calls_take_no_inner_spaces() {
    assert_fmt(
        "fn g(a : u8, b: ring < u8 , 4 >) -> u8? { return a }\nscene S {\n  for i in 0 .. 4 { f (i) }\n  pos.x = arr [ 1 ]\n  let d: Dir = . up\n  blocks.set(& field, 1)\n}\n",
        "fn g(a: u8, b: ring<u8, 4>) -> u8? { return a }\nscene S {\n  for i in 0..4 { f(i) }\n  pos.x = arr[1]\n  let d: Dir = .up\n  blocks.set(&field, 1)\n}\n",
    );
}

/// `--1` reads as a typo for a decrement; two unary minuses keep a space
/// (rv200), and one before a number still touches it.
#[test]
fn two_unary_minuses_keep_a_space_between_them() {
    assert_fmt(
        "scene S {\n  let a = - - 1\n  let b = - 1\n}\n",
        "scene S {\n  let a = - -1\n  let b = -1\n}\n",
    );
}

#[test]
fn declarations_keep_the_space_before_their_lists() {
    assert_canonical(
        "sprite paddle 8x24 (bar)\npalette p (white, #8f8, black, black)\ntable t: S (a, b) {\n  1 2\n}\nactor Ship 16x16 hitbox 4x4 at (6, 6) sprite ship {\n  every frame { text \"HI\" at (1, 0) }\n}\n",
    );
}

/// A canvas (02 Revision 1541) is spaced as a picture is, and its handle
/// type as any keyword type.
#[test]
fn a_canvas_and_its_handle_type_take_single_spaces() {
    assert_fmt(
        "canvas   pad\t128x96    saved\ncanvas tiny 8x8\nproc dab(c :canvas, x:u8) {\n  plot(c,x,0,3)\n}\n",
        "canvas pad 128x96 saved\ncanvas tiny 8x8\nproc dab(c: canvas, x: u8) {\n  plot(c, x, 0, 3)\n}\n",
    );
}

#[test]
fn strings_and_their_holes_are_never_touched() {
    assert_canonical("scene S {\n  text \"a  {n:3}  { m }\" at (0, 0)\n}\n");
}

// ---- trailing commas -----------------------------------------------------------

#[test]
fn a_trailing_comma_goes_on_one_line_and_stays_over_several() {
    assert_fmt(
        "scene S {\n  f(a, b,)\n  g(\n    a,\n    b,\n  )\n}\nenum E { a, b, }\n",
        "scene S {\n  f(a, b)\n  g(\n    a,\n    b,\n  )\n}\nenum E { a, b }\n",
    );
}

// ---- blank lines -----------------------------------------------------------------

#[test]
fn runs_of_blank_lines_collapse_to_one_and_none_open_or_close_the_file() {
    assert_fmt(
        "\n\ngame G { target: dmg, edition: 1 }\n\n\n\nlet A: u8 = 1\nlet B: u8 = 2\n\nlet C: u8 = 3\n\n\n",
        "game G { target: dmg, edition: 1 }\n\nlet A: u8 = 1\nlet B: u8 = 2\n\nlet C: u8 = 3\n",
    );
}

#[test]
fn a_handler_shorter_than_eight_lines_has_no_blank_line() {
    assert_fmt(
        "actor A 8x8 {\n\n  every frame {\n    a = 1\n\n    b = 2\n  }\n\n  on press a { a = 0 }\n}\n",
        "actor A 8x8 {\n\n  every frame {\n    a = 1\n    b = 2\n  }\n\n  on press a { a = 0 }\n}\n",
    );
}

#[test]
fn a_handler_of_eight_lines_or_more_keeps_its_blank_lines() {
    assert_canonical(
        "actor A 8x8 {\n  every frame {\n    a = 1\n    b = 2\n\n    c = 3\n    d = 4\n    e = 5\n    f = 6\n  }\n}\n",
    );
}

// ---- tables and maps ----------------------------------------------------------------

#[test]
fn table_columns_align_numbers_right_and_names_left() {
    assert_fmt(
        "table foes: Stats (hp, atk, name) {\n  SLIME: 12 5 \"SLIME\"\n  BAT: 9 -6 \"BAT\"\n  GHOST: 120 0 \"GHOST\"\n}\n",
        "table foes: Stats (hp, atk, name) {\n  SLIME:  12  5 \"SLIME\"\n  BAT:     9 -6 \"BAT\"\n  GHOST: 120  0 \"GHOST\"\n}\n",
    );
    assert_fmt(
        "table track: Segment (length, curve, gate) {\n  300 0 false\n    200   -2 true\n}\n",
        "table track: Segment (length, curve, gate) {\n  300  0 false\n  200 -2 true\n}\n",
    );
}

#[test]
fn a_map_literal_is_untouched() {
    assert_canonical(
        "map m cell 8 legend {   '.': a,\n     '#':   b } \"\"\"\n.#\n  ##\n\"\"\"\nlet A: u8 = 1\n",
    );
}

// ---- wrapping -------------------------------------------------------------------------

#[test]
fn a_long_line_wraps_after_its_lowest_precedence_operator() {
    let a = "a".repeat(20);
    let b = "b".repeat(30);
    let c = "c".repeat(26);
    let d = "d".repeat(17);
    assert_fmt(
        &format!("scene S {{\n  let ok = {a} > 0 && {b} < 10 || {c} == {d}\n}}\n"),
        &format!("scene S {{\n  let ok = {a} > 0 && {b} < 10 ||\n    {c} == {d}\n}}\n"),
    );
}

#[test]
fn a_long_line_that_holds_a_brace_is_left_as_written() {
    let a = "a".repeat(40);
    let b = "b".repeat(40);
    assert_canonical(&format!(
        "scene S {{\n  if {a} > 0 && {b} < 10 {{ x = f(1, 2, 3) }}\n}}\n"
    ));
}

#[test]
fn a_long_argument_list_wraps_after_the_last_comma_that_fits() {
    let a = "a".repeat(24);
    let b = "b".repeat(30);
    let c = "c".repeat(26);
    let d = "d".repeat(18);
    assert_fmt(
        &format!("scene S {{\n  foo({a}, {b}, {c}, {d})\n}}\n"),
        &format!("scene S {{\n  foo({a}, {b}, {c},\n    {d})\n}}\n"),
    );
}

/// When no break at the shallowest depth and lowest precedence fits, the
/// first is taken, and the part before it, still too wide, wraps again in
/// the same run (rv200 F1).
#[test]
fn a_first_part_that_still_does_not_fit_wraps_again() {
    let a = "a".repeat(60);
    let b = "b".repeat(50);
    assert_fmt(
        &format!("scene S {{\n  let v = f({a}, {b}) + c\n}}\n"),
        &format!("scene S {{\n  let v = f({a},\n    {b}) +\n    c\n}}\n"),
    );
}

#[test]
fn a_long_line_never_breaks_inside_a_position_or_a_declaration_s_list() {
    let words = "w".repeat(80);
    assert_canonical(&format!(
        "scene S {{\n  text \"{words}\" at (0, 13 + i) on fixed\n}}\n"
    ));
}

#[test]
fn a_line_of_exactly_one_hundred_columns_stays() {
    let name = "x".repeat(100 - "  f(a, )".len());
    assert_canonical(&format!("scene S {{\n  f(a, {name})\n}}\n"));
}

#[test]
fn a_long_trailing_comment_does_not_wrap_its_code() {
    let words = "word ".repeat(30);
    assert_canonical(&format!(
        "scene S {{\n  f(a, b)  // {}\n}}\n",
        words.trim_end()
    ));
}

// ---- comments --------------------------------------------------------------------------

#[test]
fn comments_stay_where_they_were() {
    assert_fmt(
        "// head\nscene S {   // on the opener\n// own line\n      a = 1    // aligned\n  bb = 22      // aligned\n      // last words\n}\n// tail\n",
        "// head\nscene S {   // on the opener\n  // own line\n  a = 1        // aligned\n  bb = 22      // aligned\n  // last words\n}\n// tail\n",
    );
}

#[test]
fn a_trailing_comment_keeps_its_column_or_moves_out_to_one_space() {
    assert_fmt(
        "scene S {\n          f(a,b)// note\n}\n",
        "scene S {\n  f(a, b)       // note\n}\n",
    );
    assert_fmt(
        "scene S {\n  x=a+b // note\n}\n",
        "scene S {\n  x = a + b // note\n}\n",
    );
}

#[test]
fn a_comment_inside_a_split_line_stays_on_the_last_statement() {
    assert_fmt(
        "scene S {\n  a = 1; b = 2   // both\n}\n",
        "scene S {\n  a = 1\n  b = 2          // both\n}\n",
    );
}

// ---- member order --------------------------------------------------------------------------

#[test]
fn a_field_after_a_handler_is_d_order_and_nothing_is_written() {
    let src = "actor A 8x8 {\n  on press a { hp = 1 }\n  hp: u8 = 0\n}\n";
    let Err(FmtError::Diagnostics(d)) = format("a.ldh", src) else {
        panic!("formatted a field after a handler");
    };
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(d[0].code, Code::Order);
    assert_eq!(
        d[0].message,
        "handler on press a at :2 comes before field hp at :3"
    );
    assert_eq!((d[0].primary.line, d[0].primary.col), (3, 3));
    assert_eq!(d[0].item.as_deref(), Some("actor A"));
}

/// The rule is the checker's (ldh_syntax::member_order, leaf gqE9yV), so a
/// field after the script is refused too, naming the script.
#[test]
fn a_field_after_the_script_is_d_order_and_nothing_is_written() {
    let src = "scene S {\n  wait 4\n  n: u8 = 0\n}\n";
    let Err(FmtError::Diagnostics(d)) = format("a.ldh", src) else {
        panic!("formatted a field after the script");
    };
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(d[0].code, Code::Order);
    assert_eq!(d[0].message, "the script at :2 comes before field n at :3");
    assert_eq!(d[0].item.as_deref(), Some("scene S"));
}

#[test]
fn fields_then_handlers_then_the_script_is_not_d_order() {
    assert_canonical(
        "actor A 8x8 {\n  hp: u8 = 0\n  on press a { hp = 1 }\n  every frame { hp = 2 }\n}\n",
    );
    assert_canonical("scene S {\n  n: u8 = 0\n  on press a { n = 1 }\n  wait 4\n  let k = 2\n}\n");
}

#[test]
fn handler_order_is_never_changed() {
    assert_canonical("actor A 8x8 {\n  every frame { a = 2 }\n  on press a { a = 1 }\n}\n");
}

// ---- refusals --------------------------------------------------------------------------------

#[test]
fn a_file_with_a_syntax_error_is_refused_with_it() {
    let Err(FmtError::Diagnostics(d)) = format("a.ldh", "scene S {\n  if x {\n}\n") else {
        panic!("formatted a file that does not parse");
    };
    assert!(d.iter().all(|e| e.code == Code::Syntax), "{d:#?}");
    assert!(!d.is_empty());
}

#[test]
fn a_leading_byte_order_mark_goes() {
    assert_fmt("\u{feff}let X: u8 = 1\n", "let X: u8 = 1\n");
}

#[test]
fn a_menu_s_options_keep_their_space_before_a_bracket() {
    assert_canonical(
        "scene S {\n  let c = await menu [\"1P\", \"2P\"] at (8, 10) axis vertical disabled [1]\n}\n",
    );
}

#[test]
fn a_blank_line_after_the_file_s_opening_comment_stays() {
    assert_canonical("// a header\n\ngame G { target: dmg, edition: 1 }\n");
}
