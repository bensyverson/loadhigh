//! Question 432 (rulings ▸ Eighty-second round 3; leaf `euBf3Q`): the
//! forms only D-CHECKER-GAP refused. A wrong program gets a real
//! diagnostic, D-TYPE-MISMATCH where a value meets a place it cannot fill
//! (a pool's slot written whole, a range or `back` as a value, `&` to a
//! parameter that is not `inout`, a call of what is no callable, a table's
//! row type or a pool's kind of the wrong sort, a tuple pattern of another
//! type), D-UNKNOWN-NAME where a name names nothing there (`self` outside
//! an actor, a method no type has); a table row of another count than its
//! columns is D-TYPE-MISMATCH worded as a destructuring's count; a right
//! one is typed (`let (a, b) = v` of a vector).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

type Row = (String, String, String, String);

/// Every diagnostic `src` draws: its code, the text it spans, its message
/// and its remedy, sorted.
fn diags(src: &str) -> Vec<Row> {
    let mut out: Vec<_> = ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.code.name().to_owned(),
                src[d.primary.start..d.primary.end].to_owned(),
                d.message.clone(),
                d.remedy.clone().unwrap_or_default(),
            )
        })
        .collect();
    out.sort();
    out
}

fn one(code: &str, span: &str, message: &str, remedy: &str) -> Row {
    (
        code.to_owned(),
        span.to_owned(),
        message.to_owned(),
        remedy.to_owned(),
    )
}

/// `src` draws exactly `want`.
#[track_caller]
fn exactly(src: &str, want: Row) {
    assert_eq!(diags(src), [want], "{src}");
}

/// `src` checks clean and has a typed AST the interpreter can run.
#[track_caller]
fn typed_clean(src: &str) {
    let files = [parse_ok(src)];
    let checked = ldh_check::check(&files);
    assert!(
        checked.diagnostics.is_empty(),
        "{src}\n{:#?}",
        checked.diagnostics
    );
    assert!(checked.runnable().is_some(), "{src}: no typed AST");
}

const SHOT: &str = "actor Shot 8x8 {\n  hp: u8 = 0\n  loop { yield }\n}\npool shots: Shot[4]\n";

// ---- (1) a pool's slot written whole -------------------------------------

#[test]
fn a_declared_pools_slot_assigned_none_is_a_type_mismatch() {
    exactly(
        &format!("{SHOT}proc p(i: u8) {{\n  shots[i] = none\n}}\n"),
        one(
            "D-TYPE-MISMATCH",
            "shots[i]",
            "expected a variable, a field or an element in a write, found a slot of pool shots (shots[i])",
            "kill the member to empty its slot (if let s = shots[i] { kill s }), or spawn Shot(…) in shots to fill one",
        ),
    );
}

#[test]
fn a_declared_pools_slot_assigned_an_actor_is_a_type_mismatch() {
    exactly(
        &format!("{SHOT}proc p(s: Shot) {{\n  shots[0] = s\n}}\n"),
        one(
            "D-TYPE-MISMATCH",
            "shots[0]",
            "expected a variable, a field or an element in a write, found a slot of pool shots (shots[0])",
            "kill the member to empty its slot (if let s = shots[0] { kill s }), or spawn Shot(…) in shots to fill one",
        ),
    );
}

#[test]
fn a_pool_parameters_slot_assigned_is_a_type_mismatch() {
    exactly(
        &format!("{SHOT}proc p(xs: pool Shot, i: u8) {{\n  xs[i] = none\n}}\n"),
        one(
            "D-TYPE-MISMATCH",
            "xs[i]",
            "expected a variable, a field or an element in a write, found a slot of pool xs (xs[i])",
            "kill the member to empty its slot (if let s = xs[i] { kill s }), or spawn Shot(…) in xs to fill one",
        ),
    );
}

#[test]
fn a_slot_lent_inout_is_a_type_mismatch() {
    exactly(
        &format!("{SHOT}proc q(inout s: Shot?) {{\n}}\nproc p() {{\n  q(&shots[0])\n}}\n"),
        one(
            "D-TYPE-MISMATCH",
            "shots[0]",
            "expected a variable, a field or an element in a write, found a slot of pool shots (shots[0])",
            "kill the member to empty its slot (if let s = shots[0] { kill s }), or spawn Shot(…) in shots to fill one",
        ),
    );
}

#[test]
fn a_field_written_through_a_slot_is_still_optional_unchecked() {
    let got = diags(&format!("{SHOT}proc p(i: u8) {{\n  shots[i].hp = 1\n}}\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].0, "D-OPTIONAL-UNCHECKED");
    typed_clean(&format!("{SHOT}proc p(i: u8) {{\n  shots[i]?.hp = 1\n}}\n"));
}

// ---- (2) a range as a value ---------------------------------------------

const RANGE_REMEDY: &str = "a range is only a for loop's sequence: for i in 0..3 { … }";

#[test]
fn a_range_bound_to_a_local_is_a_type_mismatch() {
    exactly(
        "proc p() {\n  let r = 0..3\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "0..3",
            "expected a value in local r, found a range (0..3)",
            RANGE_REMEDY,
        ),
    );
}

#[test]
fn a_range_assigned_to_a_var_is_a_type_mismatch() {
    let got = diags("var n: u8 = 0\nproc p() {\n  n = (0..3)\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].0, "D-TYPE-MISMATCH");
    assert!(got[0].1.contains("0..3"), "{got:#?}");
    assert_eq!(got[0].2, "expected u8 in var n, found a range (0..3)");
    assert_eq!(got[0].3, RANGE_REMEDY);
}

#[test]
fn a_range_as_a_ranges_bound_is_a_type_mismatch() {
    let got = diags("proc p() {\n  for i in 0..(0..3) {\n  }\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].0, "D-TYPE-MISMATCH");
    assert_eq!(
        got[0].2,
        "expected an integer in bound of a range, found a range (0..3)"
    );
}

#[test]
fn a_range_as_an_argument_and_a_condition_is_a_type_mismatch() {
    let got = diags("proc q(x: u8) {\n}\nproc p() {\n  q(0..3)\n  if 0..3 {\n  }\n}\n");
    let messages: Vec<&str> = got.iter().map(|d| d.2.as_str()).collect();
    assert_eq!(
        messages,
        [
            "expected bool in condition of if, found a range (0..3)",
            "expected u8 in argument x of q, found a range (0..3)",
        ],
        "{got:#?}"
    );
}

#[test]
fn a_range_in_a_for_loop_stays_legal() {
    typed_clean("var n: u8 = 0\nproc p() {\n  for i in 0..3 {\n    n = i\n  }\n}\n");
}

// ---- (3) `&` to a parameter that is not inout ---------------------------

#[test]
fn an_ampersand_to_a_by_value_parameter_is_a_type_mismatch() {
    exactly(
        "var n: u8 = 0\nproc q(x: u8) {\n}\nproc p() {\n  q(&n)\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "&n",
            "expected u8 in argument x of q, found a lent place (&n)",
            "drop the &: x of q is not inout, so q takes the value of n",
        ),
    );
}

// ---- (4) `back` outside a menu -------------------------------------------

const BACK_REMEDY: &str = "back is no value; a menu's Back is the Choice variant, written .Back";

#[test]
fn back_bound_to_a_local_is_a_type_mismatch() {
    exactly(
        "proc p() {\n  let x = back\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "back",
            "expected a value in local x, found back (back)",
            BACK_REMEDY,
        ),
    );
}

#[test]
fn back_where_a_choice_is_expected_is_a_type_mismatch() {
    exactly(
        "proc p() {\n  let c: Choice = back\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "back",
            "expected Choice in local c, found back (back)",
            BACK_REMEDY,
        ),
    );
}

// ---- a call of what is no callable ---------------------------------------

#[test]
fn a_kind_called_as_a_value_is_a_type_mismatch() {
    exactly(
        "actor Ball 8x8 {\n  loop { yield }\n}\nactor F 8x8 {\n  u: Ball = Ball()\n  loop { yield }\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "Ball",
            "expected a callable in a call, found the kind Ball (Ball)",
            "spawn Ball(…) in a pool of Ball: a kind's actors are made by spawn",
        ),
    );
}

#[test]
fn a_var_called_is_a_type_mismatch() {
    exactly(
        "var n: u8 = 0\nproc p() {\n  n()\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "n",
            "expected a callable in a call, found u8 (n)",
            "call a fn, a proc or a record here; n is a u8",
        ),
    );
}

// ---- a method no type has --------------------------------------------------

#[test]
fn len_called_on_a_vector_is_an_unknown_name() {
    let got = diags("var pos: v2 = (1, 2)\nvar g: u8 = 0\nproc p() {\n  g = pos.len()\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(
        (got[0].0.as_str(), got[0].1.as_str(), got[0].2.as_str()),
        ("D-UNKNOWN-NAME", "len", "v2.len is not declared")
    );
}

// ---- `self` outside an actor -----------------------------------------------

#[test]
fn kill_self_in_a_top_level_proc_is_an_unknown_name() {
    exactly(
        "proc p() {\n  kill self\n}\n",
        one(
            "D-UNKNOWN-NAME",
            "self",
            "self is the actor running the code, which only an actor's own bodies read",
            "take the actor as a parameter, and name it; a bare kill in a proc ends the calling actor",
        ),
    );
}

#[test]
fn self_read_in_a_scene_is_an_unknown_name() {
    let got = diags("scene S {\n  let x = self\n  loop { yield }\n}\n");
    assert!(
        got.iter().any(|d| d.0 == "D-UNKNOWN-NAME" && d.1 == "self"),
        "{got:#?}"
    );
    assert!(got.iter().all(|d| d.0 != "D-CHECKER-GAP"), "{got:#?}");
}

// ---- a table's row type and row length -------------------------------------

#[test]
fn a_table_of_no_record_is_a_type_mismatch() {
    exactly(
        "table foes: u8 (hp) {\n  A: 1\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "u8",
            "expected a record in table foes, found u8 (u8)",
            "name a record whose fields are the columns: table foes: R (hp)",
        ),
    );
}

#[test]
fn a_table_row_of_too_many_cells_is_a_type_mismatch() {
    exactly(
        "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1 2\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "A: 1 2",
            "expected 1 cell in row A of table foes, found 2 cells (A: 1 2)",
            "write one cell per column: hp",
        ),
    );
}

#[test]
fn a_table_row_of_too_few_cells_is_a_type_mismatch() {
    exactly(
        "record Foe { hp: u8, atk: u8 }\ntable foes: Foe (hp, atk) {\n  A: 1\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "A: 1",
            "expected 2 cells in row A of table foes, found 1 cell (A: 1)",
            "write one cell per column: hp atk",
        ),
    );
}

// ---- a pool of no actor kind ------------------------------------------------

const POOL_REMEDY: &str = "a pool holds actors: write pool ps: K[2] with K an actor kind";

#[test]
fn a_pool_of_a_number_is_a_type_mismatch() {
    exactly(
        "pool ps: u8[2]\n",
        one(
            "D-TYPE-MISMATCH",
            "u8",
            "expected an actor kind in pool ps, found u8 (u8)",
            POOL_REMEDY,
        ),
    );
}

#[test]
fn a_pool_of_a_record_or_a_scene_is_a_type_mismatch() {
    exactly(
        "record R { a: u8 }\npool ps: R[2]\n",
        one(
            "D-TYPE-MISMATCH",
            "R",
            "expected an actor kind in pool ps, found the record R (R)",
            POOL_REMEDY,
        ),
    );
    exactly(
        "scene S {\n  loop { yield }\n}\npool ps: S[2]\n",
        one(
            "D-TYPE-MISMATCH",
            "S",
            "expected an actor kind in pool ps, found the scene S (S)",
            POOL_REMEDY,
        ),
    );
}

// ---- a tuple pattern in a let ----------------------------------------------

#[test]
fn a_tuple_let_of_a_number_is_a_type_mismatch() {
    exactly(
        "proc p(m: u8) {\n  let (a, b) = m\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "(a, b)",
            "expected u8 in a let pattern, found v2 ((a, b))",
            "convert it (as), or change the declaration",
        ),
    );
}

#[test]
fn a_tuple_let_of_three_against_a_vector_is_a_type_mismatch() {
    exactly(
        "proc p(v: v2) {\n  let (a, b, c) = v\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "(a, b, c)",
            "expected v2 in a let pattern, found a tuple of 3 ((a, b, c))",
            "convert it (as), or change the declaration",
        ),
    );
}

#[test]
fn a_tuple_let_of_a_vector_is_typed() {
    typed_clean("var g: px = 0.0\nproc p(v: v2) {\n  let (a, b) = v\n  g = a + b\n}\n");
}

#[test]
fn an_if_let_tuple_of_a_number_draws_the_mismatch_alone() {
    exactly(
        "proc p(m: u8) {\n  if let (a, b) = m {\n  }\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "(a, b)",
            "expected u8 in an if let pattern, found v2 ((a, b))",
            "convert it (as), or change the declaration",
        ),
    );
}

// ---- beside another error ---------------------------------------------------

/// Each new refusal stands beside an unrelated error of the walk
/// (owners.rs ▸ merge keeps a code no judge owns only through
/// report_moved).
#[test]
fn each_refusal_stands_beside_a_walk_error() {
    let other = "proc w() {\n  zork = 1\n}\n";
    for (src, code) in [
        ("proc p() {\n  kill self\n}\n", "D-UNKNOWN-NAME"),
        (
            "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1 2\n}\n",
            "D-TYPE-MISMATCH",
        ),
        ("proc p() {\n  let r = 0..3\n}\n", "D-TYPE-MISMATCH"),
        ("pool ps: u8[2]\n", "D-TYPE-MISMATCH"),
        ("table foes: u8 (hp) {\n  A: 1\n}\n", "D-TYPE-MISMATCH"),
    ] {
        let got = diags(&format!("{src}{other}"));
        assert!(
            got.iter().any(|d| d.0 == code && d.1 != "zork"),
            "{src}\n{got:#?}"
        );
    }
}

#[test]
fn len_called_on_a_vector_as_a_statement_is_an_unknown_name() {
    let got = diags("var pos: v2 = (1, 2)\nproc p() {\n  pos.len()\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(
        (got[0].0.as_str(), got[0].1.as_str(), got[0].2.as_str()),
        ("D-UNKNOWN-NAME", "len", "v2.len is not declared")
    );
}

// ---- an array length no type holds ----------------------------------------

#[test]
fn an_array_length_past_a_u32_is_a_literal_range() {
    let want = |text: &str| {
        one(
            "D-LITERAL-RANGE",
            "5000000000",
            &format!("5000000000 does not fit an array length (max 4294967295) in {text}"),
            "write a length the cartridge's memory can hold",
        )
    };
    exactly("var a: u8[5000000000]\n", want("u8[5000000000]"));
    exactly("proc p(a: u8[5000000000]) {\n}\n", want("u8[5000000000]"));
    exactly(
        "record R { a: u8[2][5000000000] }\n",
        want("u8[2][5000000000]"),
    );
}

#[test]
fn len_called_on_an_array_is_a_type_mismatch() {
    exactly(
        "var a: u8[3]\nvar g: u8 = 0\nproc p() {\n  g = a.len()\n}\n",
        one(
            "D-TYPE-MISMATCH",
            "len",
            "expected a callable in a call, found the member len of u8[3] (len)",
            "read it without parentheses: .len",
        ),
    );
}
