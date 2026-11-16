//! Review rv138's interpreter probes of commit 7da6d0b9: the template
//! rules' reach through `var`s written by `inout` (global_writes.rs) and
//! left-out text defaults, checked against power-on.

use ldh_diag::Severity;

use crate::support::{check, input};

const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\n";

/// The checker's errors for whole program `src`, or what `ticks` ticks
/// give when it accepts it.
fn verdict_of(src: &str, ticks: u32) -> String {
    let files = vec![ldh_syntax::check("t.ldh", src)];
    let checked = check(&files);
    let errors: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    if !errors.is_empty() {
        return format!("refused: {errors:?}");
    }
    match ldh_interp::trace(&checked, &input(ticks, &[])) {
        Ok(_) => "accepted, runs".into(),
        Err(e) => format!("accepted, FAULTS: {e:?}"),
    }
}

fn verdict(decls: &str) -> String {
    verdict_of(&format!("{BASE}{decls}"), 1)
}

const G: &str = "var G: text = \"\"\n";
const PUT: &str = "fn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\n";
const SH: &str = "fn sh(t: text) -> text {\n  return \"{t}\"\n}\n";
const LATER: &str = "var later: u8 = 3\n";

#[test]
#[ignore = "exploration: rv138"]
fn rv138_explore() {
    let cases: Vec<(&str, String)> = vec![
        (
            "stored hole reads H, H written later",
            format!(
                "var H: text = \"\"\nvar G: text = \"<{{H}}>\"\n{PUT}{SH}var A: u8 = put(&H, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "written hole reads H, H written later",
            format!(
                "var H: text = \"\"\n{G}{PUT}{SH}var A: u8 = put(&G, \"<{{H}}>\")\nvar A2: u8 = put(&H, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "fn body literal into inout",
            format!(
                "{G}fn put(inout o: text) -> u8 {{\n  o = \"<{{later}}>\"\n  return 1\n}}\n{SH}var A: u8 = put(&G)\nvar B: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "nested record field",
            format!(
                "record I {{ t: text }}\nrecord R {{ i: I }}\nvar Q: R = R(i: I(t: \"\"))\n{PUT}{SH}var A: u8 = put(&Q.i.t, \"<{{later}}>\")\nvar B: text = sh(Q.i.t)\n{LATER}"
            ),
        ),
        (
            "array element",
            format!(
                "var Arr: [text; 2] = [\"\", \"\"]\n{PUT}{SH}var A: u8 = put(&Arr[0], \"<{{later}}>\")\nvar B: text = sh(Arr[0])\n{LATER}"
            ),
        ),
        (
            "fn passes field of its inout record",
            format!(
                "record R {{ t: text }}\nvar Q: R = R(t: \"\")\n{PUT}{SH}fn put3(inout o: R, s: text) -> u8 {{\n  return put(&o.t, s)\n}}\nvar A: u8 = put3(&Q, \"<{{later}}>\")\nvar B: text = sh(Q.t)\n{LATER}"
            ),
        ),
        (
            "fn writes whole record holding param",
            format!(
                "record R {{ t: text }}\nvar Q: R = R(t: \"\")\n{SH}fn put4(inout o: R, s: text) -> u8 {{\n  o = R(t: s)\n  return 1\n}}\nvar A: u8 = put4(&Q, \"<{{later}}>\")\nvar B: text = sh(Q.t)\n{LATER}"
            ),
        ),
        (
            "fn fills through a local",
            format!(
                "{G}{SH}fn put5(inout o: text, s: text) -> u8 {{\n  let x: text = s\n  o = x\n  return 1\n}}\nvar A: u8 = put5(&G, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "write inside a let-like nested call arg of another init",
            format!(
                "{G}{PUT}{SH}fn two(a: u8, b: u8) -> u8 {{\n  return a\n}}\nvar A: u8 = two(1, put(&G, \"<{{later}}>\"))\nvar B: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "write in a hole of an init, shown in same init after",
            format!(
                "{G}{PUT}{SH}fn n2t(n: u8) -> text {{\n  return \"x\"\n}}\nvar B: text = \"{{put(&G, \\\"<{{later}}>\\\")}}\"\nvar C: text = sh(B)\nvar D: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "scene field init writes global, shown in T",
            "var G: text = \"\"\nfn put(inout o: text, s: text) -> u8 {\n  o = s\n  return 1\n}\nscene S2 {\n  lv: u8 = 1\n  n: u8 = put(&G, \"<{lv}>\")\n  goto T\n}\nscene T {\n  let x: text = \"{G}\"\n  loop { yield }\n}\nstart S2\n".to_string(),
        ),
        (
            "proc default naming scene field from its scene",
            "var sink: u8 = 0\nproc p(n: u8 = S.level) {\n  sink = n\n}\nscene S {\n  level: u8 = 1\n  loop {\n    p()\n    yield\n  }\n}\nstart S\n".to_string(),
        ),
        (
            "fn text default naming scene field, call stmt in its scene",
            "fn f(inout o: u8, s: text = \"<{S.level}>\") {\n  o = 1\n}\nscene S {\n  level: u8 = 1\n  n: u8 = 0\n  loop {\n    f(&n)\n    yield\n  }\n}\nstart S\n".to_string(),
        ),
        (
            "default naming var started earlier, call stmt at...",
            "var a: u8 = 2\nvar sink: u8 = 0\nproc p(n: u8 = a) {\n  sink = n\n}\nscene S {\n  loop {\n    p()\n    yield\n  }\n}\nstart S\n".to_string(),
        ),
        (
            "await task default naming own scene field",
            "var sink: u8 = 0\ntask t(n: u8 = S.level) {\n  sink = n\n  yield\n}\nscene S {\n  level: u8 = 1\n  loop {\n    await t()\n  }\n}\nstart S\n".to_string(),
        ),
        (
            "fn text default naming S field, call stmt in T",
            "fn f(inout o: u8, s: text = \"<{S.level}>\") {\n  o = 1\n}\nscene S {\n  level: u8 = 1\n  goto T\n}\nscene T {\n  n: u8 = 0\n  loop {\n    f(&n)\n    yield\n  }\n}\nstart S\n".to_string(),
        ),
        (
            "u8 var init leaving out text default naming later",
            format!("fn f(s: text = \"<{{later}}>\") -> u8 {{\n  return 1\n}}\nvar A: u8 = f()\n{SH}{LATER}"),
        ),
        (
            "text var init leaving out unshown text default naming later, shown after later",
            format!("fn f(s: text = \"<{{later}}>\") -> text {{\n  return \"x\"\n}}\nvar A: text = f()\n{SH}{LATER}var B: text = sh(A)\n"),
        ),
        (
            "default writes G; dated read before default could run",
            format!("{G}{PUT}{SH}fn k(n: u8 = put(&G, \"<{{later}}>\")) -> u8 {{\n  return n\n}}\nvar B: text = sh(G)\n{LATER}var Q: u8 = k()\n"),
        ),
        (
            "fn copies a global into its inout",
            format!(
                "var H: text = \"<{{later}}>\"\n{G}fn cp(inout o: text) -> u8 {{\n  o = H\n  return 1\n}}\n{SH}var A: u8 = cp(&G)\nvar B: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "write ordered by a call nested in a later arg of the same call",
            format!(
                "var H: text = \"\"\n{G}{SH}fn sw(inout a: text, n: u8, inout b: text) -> u8 {{\n  a = b\n  return 1\n}}\nvar A: u8 = sw(&G, put(&H, \"<{{later}}>\"), &H)\n{PUT}var B: text = sh(G)\n{LATER}"
            ),
        ),
        (
            "u8 let leaving out an unshown text default naming a var",
            "var hp: u8 = 3\nfn f(s: text = \"<{hp}>\") -> u8 {\n  return 1\n}\nlet N: u8 = f()\n".to_string(),
        ),
        (
            "text let leaving out an unshown text default naming a var",
            "var hp: u8 = 3\nfn f(s: text = \"<{hp}>\") -> text {\n  return \"x\"\n}\nlet N: text = f()\n".to_string(),
        ),
        (
            "u8 var leaving out an unshown text default naming a later var",
            format!("fn f(s: text = \"<{{later}}>\") -> u8 {{\n  return 1\n}}\nvar N: u8 = f()\n{LATER}"),
        ),
        (
            "fn stmt in T leaving out an unshown text default naming T's own field",
            "fn f(inout o: u8, s: text = \"<{T.k}>\") {\n  o = 1\n}\nscene S {\n  goto T\n}\nscene T {\n  k: u8 = 1\n  n: u8 = 0\n  loop {\n    f(&n)\n    yield\n  }\n}\nstart S\n".to_string(),
        ),
    ];
    for (name, src) in cases {
        let src = if src.starts_with("scene") || src.contains("start ") {
            src
        } else {
            format!("{BASE}{src}")
        };
        println!("{name}: {}", verdict_of(&src, 4));
    }
}

/// F1: `G`'s stored template's hole reads `H` where `G` is shown, not
/// where `G` starts; `A` writes `"<{later}>"` into `H` between the two,
/// so `B`'s show of `G` reads `later` before it starts. The checker reads
/// `H` as it stood at `G`'s initializer (start_walk.rs ▸ `dated` for a
/// `Body::Stored`) and accepts; power-on stops.
#[test]
#[ignore = "backlog: rv138 F1 (rulings ▸ Ninety-seventh round 2)"]
fn rv138_f1_a_stored_templates_hole_reads_a_var_written_after_it_and_before_the_show() {
    let v = verdict(&format!(
        "var H: text = \"\"\nvar G: text = \"<{{H}}>\"\n{PUT}{SH}var A: u8 = put(&H, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
    ));
    assert!(v.contains("D-VAR-NOT-STARTED"), "{v}");
}

/// F1, the template written through `inout` (global_writes.rs): `put`
/// stores `"<{H}>"` into `G`, a later write stores `"<{later}>"` into
/// `H`, and `B` shows `G`. `wrote` reads the argument's holes as of the
/// call (start_walk/wrote.rs, scene_current_steps.rs ▸ wrote); power-on
/// stops.
#[test]
#[ignore = "backlog: rv138 F1 (rulings ▸ Ninety-seventh round 2)"]
fn rv138_f1_a_written_templates_hole_reads_a_var_written_after_the_write() {
    let v = verdict(&format!(
        "var H: text = \"\"\n{G}{PUT}{SH}var A: u8 = put(&G, \"<{{H}}>\")\nvar A2: u8 = put(&H, \"<{{later}}>\")\nvar B: text = sh(G)\n{LATER}"
    ));
    assert!(v.contains("D-VAR-NOT-STARTED"), "{v}");
}

/// F1's D-SCENE-NOT-CURRENT side: `H` written with a scene's field after
/// `G` stores `"<{H}>"`, `G` shown at power-on (scene_current_steps.rs ▸
/// `initializer(.., true)` dates the stored template's holes). The
/// checker accepts; power-on stops.
#[test]
#[ignore = "backlog: rv138 F1 (rulings ▸ Ninety-seventh round 2)"]
fn rv138_f1_a_stored_templates_hole_reads_a_scene_field_written_later_at_power_on() {
    let v = verdict(&format!(
        "var H: text = \"\"\nvar G: text = \"<{{H}}>\"\n{PUT}{SH}var A: u8 = put(&H, \"<{{S.level}}>\")\nvar B: text = sh(G)\n"
    ));
    assert!(v.contains("D-SCENE-NOT-CURRENT"), "{v}");
}

/// F3: `sw` copies `b` into `a` when it runs, after its arguments; the
/// middle argument writes `"<{later}>"` into `H` first, so `G` gets it.
/// start_walk/wrote.rs ▸ wrote (and scene_current_steps.rs ▸ wrote) reads
/// each place passed as of the call's start, before `put`'s write, and
/// the checker accepts; power-on stops at `B`.
#[test]
#[ignore = "backlog: rv138 F3 (rulings ▸ Ninety-seventh round 2)"]
fn rv138_f3_a_place_copied_by_a_call_reads_a_write_in_an_earlier_argument() {
    let v = verdict(&format!(
        "var H: text = \"\"\n{G}{SH}fn sw(inout a: text, n: u8, inout b: text) -> u8 {{\n  a = b\n  return 1\n}}\nvar A: u8 = sw(&G, put(&H, \"<{{later}}>\"), &H)\n{PUT}var B: text = sh(G)\n{LATER}"
    ));
    assert!(v.contains("D-VAR-NOT-STARTED"), "{v}");
}
