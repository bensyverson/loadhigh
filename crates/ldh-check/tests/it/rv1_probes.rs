//! Review probes for 42de835 (std members typed, D-ARG-COUNT). A probe
//! that demonstrates a bug asserts the correct behavior and fails today.

fn diags_files(files: &[(&str, &str)]) -> Vec<String> {
    let parses: Vec<ldh_syntax::Parse> = files
        .iter()
        .map(|(n, s)| {
            let p = ldh_syntax::check(n, s);
            assert!(p.errors().is_empty(), "{:?}\n{s}", p.errors());
            p
        })
        .collect();
    let c = ldh_check::check(&parses);
    c.diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{}:{} {} {}",
                d.primary.file,
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn diags(src: &str) -> Vec<String> {
    diags_files(&[("t.ldh", src)])
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want none, got {got:#?}\n{src}");
}

#[track_caller]
fn has(src: &str, code: &str, says: &str) {
    let got = diags(src);
    assert!(
        got.iter().any(|d| d.contains(code) && d.contains(says)),
        "want {code} `{says}`, got {got:#?}\n{src}"
    );
}

const USE: &str = "use std.platformer\n";
const K: &str = "let K = platformer.Body(accel: 0.25, decel: 0.25, max_x: 1.5, gravity: 0.25, max_fall: 4.0, jump: -3.5, release: -1.0, coyote: 4, buffer: 4)\n";

// ---- defaults, labels, order ---------------------------------------------------

#[test]
fn rv1_defaults_positional_and_labeled_are_clean() {
    clean(
        "proc p(a: u8, b: u8 = 2) { }\nfn f(a: u8, b: u8 = 2) -> u8 { return a + b }\ntask t(a: u8 = 1) { wait 1 }\nscene Main {\n  p(1)\n  p(1, 3)\n  p(b: 3, a: 1)\n  p(a: 1)\n  p(1, b: 3)\n  let x = f(1)\n  let y = f(b: 1, a: 2)\n  await t()\n  await t(a: 2)\n}\n",
    );
}

#[test]
fn rv1_inout_arguments_by_label_are_clean() {
    clean(&format!(
        "{USE}{K}proc p(inout v: vel2, inout s: platformer.State) {{\n  platformer.control(vel: &v, body: &s, k: K)\n  platformer.control(k: K, body: &s, vel: &v)\n}}\n"
    ));
}

#[test]
fn rv1_record_construction_with_defaults() {
    clean(&format!(
        "{USE}{K}let S = platformer.State()\nlet S2 = platformer.State(grounded: true)\nlet C = platformer.TileCell(1, 2)\nrecord R {{ a: u8, b: u8 = 0 }}\nlet r = R(1)\nlet r2 = R(b: 1, a: 2)\n"
    ));
    has(
        &format!("{USE}let B = platformer.Body(accel: 0.25)\n"),
        "D-ARG-COUNT",
        "decel: fx",
    );
}

#[test]
fn rv1_spawn_labels_root_actor_fields() {
    clean(
        "actor Ball 8x8 sprite ball {\n  speed: u8 = 1\n}\nscene Main {\n  let b = spawn Ball(pos: (8, 64), visible: false, flip: true, speed: 2) else { return }\n}\n",
    );
    has(
        "actor Ball 8x8 sprite ball {\n  speed: u8 = 1\n}\nscene Main {\n  let b = spawn Ball(nosuch: 1) else { return }\n}\n",
        "D-UNKNOWN-NAME",
        "Ball.nosuch",
    );
}

// ---- wrong programs where coverage is claimed --------------------------------

#[test]
fn rv1_wrong_label_on_std_callable() {
    has(
        &format!("{USE}{K}proc p(inout v: vel2) {{\n  platformer.apply_gravity(&v, kk: K)\n}}\n"),
        "D-UNKNOWN-NAME",
        "platformer.apply_gravity.kk",
    );
}

#[test]
fn rv1_wrong_count_on_std_proc_statement() {
    has(
        &format!("{USE}{K}proc p(inout v: vel2) {{\n  platformer.apply_gravity(&v)\n}}\n"),
        "D-ARG-COUNT",
        "k: platformer.Body",
    );
}

#[test]
fn rv1_wrong_type_into_std_record_field() {
    has(
        &format!("{USE}let C = platformer.TileCell(x: true)\n"),
        "D-TYPE-MISMATCH",
        "",
    );
}

// ---- effect facts in the unsafe direction --------------------------------------

#[test]
fn rv1_fn_calling_std_fn_is_pure() {
    clean(&format!(
        "{USE}fn f(m: map) -> bool {{\n  return platformer.solid_at(m, 1, 2)\n}}\n"
    ));
}

#[test]
fn rv1_fn_calling_std_proc_through_label_is_impure() {
    has(
        &format!(
            "{USE}{K}fn w() -> u8 {{\n  var v: vel2 = (0, 0)\n  platformer.apply_gravity(k: K, vel: &v)\n  return 1\n}}\n"
        ),
        "D-FN-IMPURE",
        "",
    );
}

#[test]
fn rv1_fn_writing_a_global_through_std_inout_is_impure() {
    has(
        &format!(
            "{USE}{K}var gv: vel2 = (0, 0)\nfn w() -> u8 {{\n  platformer.apply_gravity(&gv, K)\n  return 1\n}}\n"
        ),
        "D-FN-IMPURE",
        "",
    );
}

// ---- names and the cache -------------------------------------------------------

#[test]
fn rv1_two_programs_in_one_process_do_not_contaminate() {
    // A program without the use: platformer.State is not reachable.
    let a = diags("record Body { a: u8 = 0 }\nvar b: Body = Body()\n");
    assert!(a.is_empty(), "{a:#?}");
    let b = diags(&format!(
        "{USE}{K}var s: platformer.State = platformer.State()\n"
    ));
    assert!(b.is_empty(), "{b:#?}");
    let c = diags("var s: platformer.State = platformer.State()\n");
    assert!(!c.is_empty(), "no use, still resolved: {c:#?}");
    let d = diags("record Body { a: u8 = 0 }\nvar b: Body = Body(a: 1)\n");
    assert!(d.is_empty(), "{d:#?}");
}

#[test]
fn rv1_user_record_named_like_std_record_keeps_its_own_fields() {
    clean(&format!(
        "{USE}{K}record Body {{ a: u8 = 0 }}\nrecord Hit {{ z: u8 }}\nvar b: Body = Body(a: 1)\nvar h: Hit = Hit(z: 2)\nproc p(inout q: v2, inout v: vel2, inout s: platformer.State, m: map) {{\n  let hit: platformer.Hit = platformer.step(&q, &v, &s, K, m)\n  let g: bool = hit.ground\n  let z: u8 = h.z\n}}\n"
    ));
}

#[test]
fn rv1_two_uses_of_one_module() {
    let got = diags(&format!("{USE}{USE}{K}"));
    eprintln!("two uses: {got:#?}");
    let got = diags_files(&[("a.ldh", &format!("{USE}{K}")), ("b.ldh", USE)]);
    assert!(got.is_empty(), "{got:#?}");
}

#[test]
fn rv1_user_item_named_like_the_module() {
    let got = diags(&format!("{USE}var platformer: u8 = 0\n"));
    eprintln!("var named like module: {got:#?}");
    let got = diags(&format!(
        "{USE}proc p() {{\n  let platformer = 1\n  let x = platformer + 1\n}}\n"
    ));
    eprintln!("local named like module: {got:#?}");
}

#[test]
fn rv1_imported_member_is_typed_as_the_qualified_one() {
    // It stayed untyped while 03 ▸ Scopes and names left a selectively
    // imported name untyped; the checker gap audit's unit 2 (leaf `Fu9zoe`)
    // types it as `platformer.step`, so the one argument is counted.
    has(
        "use std.platformer { step }\nproc p() {\n  step(1)\n}\n",
        "D-ARG-COUNT",
        "platformer.step",
    );
}

#[test]
fn rv1_diagnostics_order_is_deterministic() {
    let src = format!(
        "{USE}{K}proc p(inout v: vel2) {{\n  platformer.nosuch(&v)\n  platformer.apply_gravity(&v)\n  platformer.apply_gravity(&v, K, 1)\n  let c = platformer.TileCell(q: 1)\n}}\n"
    );
    let first = diags(&src);
    for _ in 0..20 {
        assert_eq!(diags(&src), first);
    }
    eprintln!("{first:#?}");
}

// ---- second batch ----------------------------------------------------------

#[test]
fn rv1_array_of_std_record_is_typed() {
    has(
        &format!("{USE}var cs: platformer.TileCell[2]\nproc p() {{\n  let b: bool = cs[0].x\n}}\n"),
        "D-TYPE-MISMATCH",
        "found u8",
    );
}

#[test]
fn rv1_exclusivity_on_std_call() {
    let got = diags(&format!(
        "{USE}{K}proc q(inout v: vel2, m: map) {{\n  platformer.move_x(&v, &v, K, m)\n}}\n"
    ));
    eprintln!("exclusivity: {got:#?}");
    assert!(got.iter().any(|d| d.contains("D-EXCLUSIVITY")), "{got:#?}");
}

#[test]
fn rv1_labeled_args_out_of_order_typed_by_label() {
    has(
        "proc p(a: u8, b: bool = false) { }\nscene Main {\n  p(b: 1, a: 2)\n}\n",
        "D-TYPE-MISMATCH",
        "argument b of p",
    );
    clean("proc p(a: u8, b: bool = false) { }\nscene Main {\n  p(b: true, a: 2)\n}\n");
}

#[test]
fn rv1_positional_after_label() {
    // Ruled (rulings ▸ Thirty-fifth round 4, open question 82): positional
    // arguments first, then labeled; a parameter bound twice is an error.
    let got = diags("proc p(a: u8, b: u8 = 0) { }\nscene Main {\n  p(b: 3, 1)\n}\n");
    assert_eq!(
        got,
        ["t.ldh:3:11 D-ARG-ORDER p: the positional argument 1 follows the labeled argument b"],
    );
    let got = diags("proc p(a: u8, b: u8 = 0) { }\nscene Main {\n  p(1, a: 3)\n}\n");
    assert_eq!(got, ["t.ldh:3:8 D-ARG-TWICE p: a is passed twice"]);
}
