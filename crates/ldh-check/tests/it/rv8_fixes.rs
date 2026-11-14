//! The cases around leaf yLYYMw and review rv8's probes (rv8_probes.rs)
//! that the probes do not cover: a name declared twice in a payload, an
//! owner or a parameter list; parentheses on a variant with no payload; a
//! payload variant written bare as a value; a frame named `pending` on a
//! parted sprite. Each refusal has its clean twin, since Unknown absorbs
//! what the checker does not read.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

/// Each diagnostic as `CODE message`.
fn names(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

fn remedies(src: &str, code: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .filter(|d| d.code.name() == code)
        .map(|d| d.remedy.clone().unwrap_or_default())
        .collect()
}

#[track_caller]
fn exactly(src: &str, want: &[&str]) {
    assert_eq!(names(src), want, "{src}");
}

#[track_caller]
fn clean(src: &str) {
    exactly(src, &[]);
}

fn scene(body: &str) -> String {
    format!("scene Main {{\n{body}  wait 1\n}}\n")
}

// ---- Item 1: D-MEMBER-TWICE widens -----------------------------------------

#[test]
fn a_payload_field_named_twice_is_named_with_its_variant() {
    exactly(
        &format!(
            "union V {{ C(n: u8, n: u8), D }}\n{}",
            scene("  var v: V = .D\n")
        ),
        &["D-MEMBER-TWICE n is named twice in variant C of union V"],
    );
}

#[test]
fn an_actors_field_declared_twice_is_refused() {
    exactly(
        &format!(
            "actor Hero 8x8 {{\n  hp: u8 = 1\n  hp: u8 = 2\n  wait 1\n}}\n{}",
            scene("  spawn Hero\n")
        ),
        &["D-MEMBER-TWICE hp is named twice in actor Hero"],
    );
}

#[test]
fn a_scenes_field_declared_twice_is_refused() {
    exactly(
        &scene("  s: u8 = 1\n  s: u8 = 2\n"),
        &["D-MEMBER-TWICE s is named twice in scene Main"],
    );
}

#[test]
fn a_parameter_named_twice_is_refused_in_a_proc_a_fn_and_a_task() {
    exactly(
        &format!("proc p(n: u8, n: u8) {{\n}}\n{}", scene("  p(1, 2)\n")),
        &["D-MEMBER-TWICE n is named twice in the parameters of proc p"],
    );
    exactly(
        &format!(
            "fn f(a: u8, inout a: u8) -> u8 {{\n  return 1\n}}\n{}",
            scene("")
        ),
        &["D-MEMBER-TWICE a is named twice in the parameters of fn f"],
    );
    exactly(
        &format!("task t(k: u8, k: u8) {{\n  wait 1\n}}\n{}", scene("")),
        &["D-MEMBER-TWICE k is named twice in the parameters of task t"],
    );
}

#[test]
fn names_shared_across_variants_owners_and_callables_are_clean() {
    clean(&format!(
        "union V {{ A(n: u8), B(n: u8, m: u8), C }}\nprotocol Hurt {{ hp: u8 }}\nactor Hero: Hurt 8x8 {{\n  hp: u8 = 1\n  n: u8 = 0\n  wait 1\n}}\nactor Foe 8x8 {{\n  hp: u8 = 2\n  wait 1\n}}\nproc p(n: u8, m: u8) {{\n}}\nproc q(n: u8) {{\n}}\nfn f(hp: u8) -> u8 {{\n  return hp\n}}\n{}",
        scene(
            "  hp: u8 = 0\n  n: u8 = 1\n  var v: V = .C\n  spawn Hero\n  spawn Foe\n  p(1, 2)\n  q(1)\n"
        )
    ));
}

// ---- Item 2: parentheses on a variant with no payload ----------------------

#[test]
fn a_bare_variant_called_with_parentheses_is_an_arg_count() {
    for init in ["Act.Idle()", ".Idle()"] {
        let src = format!(
            "union Act {{ Idle, Move(by: i8) }}\n{}",
            scene(&format!("  var a: Act = {init}\n"))
        );
        exactly(
            &src,
            &["D-ARG-COUNT Act.Idle takes no payload; this call passes an empty ()"],
        );
        let written = init.trim_end_matches("()");
        assert_eq!(
            remedies(&src, "D-ARG-COUNT"),
            vec![format!("write {written}, without parentheses")]
        );
    }
}

#[test]
fn a_bare_variant_without_parentheses_and_a_payload_variant_with_its_payload_are_clean() {
    clean(&format!(
        "union Act {{ Idle, Move(by: i8) }}\n{}",
        scene("  var a: Act = Act.Idle\n  a = .Idle\n  a = .Move(by: 1)\n  a = Act.Move(by: 2)\n")
    ));
}

// ---- rv8 M1: a payload variant written bare as a value ---------------------

#[test]
fn a_payload_variant_bare_as_an_assignment_or_an_argument_is_refused() {
    let src = format!(
        "union Act {{ Idle, Move(by: i8, far: bool) }}\nproc go(a: Act) {{\n}}\n{}",
        scene("  var a: Act = .Idle\n  a = Act.Move\n  go(.Move)\n")
    );
    exactly(
        &src,
        &[
            "D-ARG-COUNT Act.Move: nothing is passed for by: i8, far: bool, declared without a default",
            "D-ARG-COUNT Act.Move: nothing is passed for by: i8, far: bool, declared without a default",
        ],
    );
}

#[test]
fn a_payload_variant_whose_every_field_has_a_default_is_legal_bare() {
    clean(&format!(
        "union Act {{ Idle, Move(by: i8 = 1) }}\n{}",
        scene("  var a: Act = .Move\n  a = Act.Move\n")
    ));
}

#[test]
fn a_payload_variant_bare_in_a_pattern_or_an_is_test_stays_legal() {
    clean(&format!(
        "union Act {{ Idle, Move(by: i8) }}\nproc p(a: Act) {{\n  if a is .Move {{\n  }}\n  if a is Act.Move {{\n  }}\n  match a {{\n    .Move(_) => {{}}\n    Act.Idle => {{}}\n  }}\n  if let .Move(n) = a {{\n  }}\n}}\n{}",
        scene("")
    ));
}

// ---- Item 3: a frame named pending on a parted sprite ----------------------

#[test]
fn a_parted_sprites_frame_or_animation_named_pending_is_refused() {
    exactly(
        "sprite lead 16x16 (rest, pending) part hat (bare, wide)\n",
        &[
            "D-PART-NAME-TAKEN frame pending of sprite lead has the name of its built-in pending, which a sprite with parts has",
        ],
    );
    assert_eq!(
        remedies(
            "sprite lead 16x16 (rest, pending) part hat (bare, wide)\n",
            "D-PART-NAME-TAKEN"
        ),
        vec!["rename the frame"]
    );
}

#[test]
fn an_unparted_sprites_frame_named_pending_is_clean() {
    clean(
        "sprite flag 8x8 (waving, pending)\nactor Pole 8x8 sprite flag {\n  frame = flag.pending\n  wait 1\n}\nscene Main {\n  spawn Pole\n  wait 1\n}\n",
    );
}

#[test]
fn a_parted_sprites_pending_read_and_its_other_frames_are_clean() {
    clean(
        "sprite lead 16x16 (rest, sing) part hat (bare, wide)\nscene Main {\n  lead.hat = .wide\n  wait until !lead.pending\n  wait 1\n}\n",
    );
}
