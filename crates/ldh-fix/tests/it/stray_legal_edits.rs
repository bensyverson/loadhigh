//! The remedies D-TASK-NEVER-WAITS and D-FN-IMPURE give where a call
//! stands in no body (08 Revision 1381) can be followed (leaf `yBwCvW`):
//! for each place, the program as written offers no conversion and its
//! remedy names the move; the program with the move made by hand takes the
//! conversion from `ldh fix`, and the result checks with no error.

use ldh_diag::{Code, Diagnostic};

use crate::support::fixed_clean;

/// One place no body holds: the program with a call there, the same
/// program with the call moved as the remedy asks, and the words the
/// remedy names the move with.
struct Shape {
    name: &'static str,
    /// The program around the callable, `{call}` standing for its call
    /// where no body holds it.
    before: &'static str,
    /// The program with the call moved into a body: `{call}` stands for a
    /// call a body may await, `{bind}` for the callable's value bound by a
    /// statement.
    after: &'static str,
    out_of: &'static str,
}

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

const TASK: &str = "task t() -> u8 {\n  return 3\n}\n";

const FN: &str = "var msg: u8 = 0\nfn t() -> u8 {\n  msg = 1\n  return 2\n}\n";

const SHAPES: &[Shape] = &[
    Shape {
        name: "raster band",
        before: "raster wave scroll.y {\n  lines 0..8: t()\n}\n\
                 scene S {\n  raster wave\n  wait 1\n}\nstart S\n",
        after: "var w: u8 = 0\nraster wave scroll.y {\n  lines 0..8: w\n}\n\
                scene S {\n  w = {call}\n  raster wave\n  wait 1\n}\nstart S\n",
        out_of: "out of the raster band",
    },
    Shape {
        name: "top-level var",
        before: "var hp: u8 = t()\nscene S {\n  wait 1\n}\nstart S\n",
        after: "var hp: u8 = 0\nscene S {\n  hp = {call}\n  wait 1\n}\nstart S\n",
        out_of: "off a top-level `var`'s start",
    },
    Shape {
        name: "top-level let",
        before: "let HP = t()\nscene S {\n  wait 1\n}\nstart S\n",
        after: "var hp: u8 = 0\nscene S {\n  hp = {call}\n  wait 1\n}\nstart S\n",
        out_of: "off a top-level `let`'s start",
    },
    Shape {
        name: "test expression",
        before: "test T \"a\" {\n  expect t() > 1\n}\nscene S {\n  wait 1\n}\nstart S\n",
        after: "test T \"a\" {\n  let v = {call}\n  expect v > 1\n}\n\
                scene S {\n  wait 1\n}\nstart S\n",
        out_of: "out of the test",
    },
    Shape {
        name: "map index",
        before: "tiles ts (e)\nmap m1 cell 8 legend { '.': e } \"\"\"\n...\n\"\"\"\n\
                 let LEVELS = [m1]\n\
                 scene S {\n  map LEVELS[t()]\n  wait 1\n}\nstart S\n",
        after: "tiles ts (e)\nmap m1 cell 8 legend { '.': e } \"\"\"\n...\n\"\"\"\n\
                let LEVELS = [m1]\nvar lv: u8 = 0\n\
                scene Boot {\n  let v = {call}\n  lv = v - v\n  goto S\n}\n\
                scene S {\n  map LEVELS[lv]\n  wait 1\n}\nstart Boot\n",
        out_of: "out of the scene's map index",
    },
    Shape {
        name: "legend argument",
        before: "tiles ts (e)\nactor A 8x8 {\n  hp: u8 = 0\n  wait 1\n}\n\
                 map m1 cell 8 legend { '.': e, 'a': e spawn A(hp: t()) } \"\"\"\n.a.\n\"\"\"\n\
                 scene S {\n  map m1\n  wait 1\n}\nstart S\n",
        after: "tiles ts (e)\nactor A 8x8 {\n  hp: u8 = 0\n  hp = {call}\n  wait 1\n}\n\
                map m1 cell 8 legend { '.': e, 'a': e spawn A(hp: 0) } \"\"\"\n.a.\n\"\"\"\n\
                scene S {\n  map m1\n  wait 1\n}\nstart S\n",
        out_of: "out of the legend spawn's argument",
    },
    Shape {
        name: "scene field default",
        before: "scene S {\n  hp: u8 = t() + 1\n  wait 1\n}\nstart S\n",
        after: "scene S {\n  hp: u8 = 0\n  let v = {call}\n  hp = v + 1\n  wait 1\n}\nstart S\n",
        out_of: "out of the scene's field default",
    },
];

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let sources = [ldh_check::SourceFile {
        name: "a.ldh".to_owned(),
        text: src.to_owned(),
    }];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

/// What is wrong with `shape` for the callable `callee` reported as
/// `code`, whose body calls are written `call`; empty when the remedy is
/// withheld as written and followable once moved.
fn judge(shape: &Shape, callee: &str, code: Code, call: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let before = format!("{HEAD}{callee}{}", shape.before);
    let diags = diagnostics(&before);
    let theirs: Vec<&Diagnostic> = diags.iter().filter(|d| d.code == code).collect();
    match theirs.as_slice() {
        [d] => {
            if !d.fixes.is_empty() {
                wrong.push(format!("a conversion is offered: {:?}", d.fixes));
            }
            let remedy = d.remedy.as_deref().unwrap_or("");
            if !remedy.contains(shape.out_of) {
                wrong.push(format!("the remedy does not name the move: {remedy}"));
            }
        }
        _ => wrong.push(format!("not one {}: {diags:#?}", code.name())),
    }
    let after = format!("{HEAD}{callee}{}", shape.after).replace("{call}", call);
    let followed = std::panic::catch_unwind(|| fixed_clean(code, &after));
    if followed.is_err() {
        wrong.push("the moved program does not take the conversion cleanly".to_owned());
    }
    wrong
}

/// Every shape, for both codes: withheld as written, followable once moved.
fn every_shape(callee: &str, code: Code, call: &str) {
    let mut wrong = Vec::new();
    for shape in SHAPES {
        for w in judge(shape, callee, code, call) {
            wrong.push(format!("{}: {w}", shape.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_task_called_where_no_body_holds_it_has_a_followable_remedy() {
    every_shape(TASK, Code::TaskNeverWaits, "await t()");
}

#[test]
fn a_fn_called_where_no_body_holds_it_has_a_followable_remedy() {
    every_shape(FN, Code::FnImpure, "t()");
}
