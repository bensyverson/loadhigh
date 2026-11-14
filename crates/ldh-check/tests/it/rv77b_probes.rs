//! Review rv77b's probes of the checker after 0166864b (12 Revision 71:
//! a failed global type and a pool of no actor kind are refused at the
//! declaration, and an operand beside poison keeps its own error). Each
//! is red until its finding is fixed.

/// Every diagnostic of `src`, as `CODE :line message`, and whether it has
/// a runnable typed AST.
fn verdict(src: &str) -> (Vec<String>, bool) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let ds = checked
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect();
    (ds, checked.runnable().is_some())
}

/// `decls` then a scene whose script is `body`.
fn game(decls: &str, body: &str) -> String {
    format!(
        "game T {{ target: dmg, edition: 1 }}\n{decls}scene S {{\n{body}  wait 1\n}}\nstart S\n"
    )
}

/// F1: a pool whose kind is no actor kind (a record, a number type) is
/// refused at its declaration only while nothing uses it: its kind is not
/// poison, so a use is judged as if the record or `u8` were an actor kind
/// (`R.a is not declared; nearest: R.pal`, `u8.hp is not declared`), and
/// those reports, which depend on the failed kind, replace the pool's own
/// (the D-CHECKER-GAP is hidden beside them). Part 12: one fault, one
/// error, and a failed type is poison. The fault is the pool's kind; the
/// report should be the declaration's and nothing else.
#[test]
#[ignore = "rv77b F1: a pool of no actor kind's uses are judged against the failed kind"]
fn rv77b_f1_uses_of_a_pool_of_no_actor_kind_are_poison() {
    let cases = [
        (
            "record R { a: u8 }\npool ps: R[2]\n",
            "  for p in ps {\n    p.a = 3\n  }\n",
        ),
        ("pool qs: u8[2]\n", "  for q in qs {\n    q.hp = 1\n  }\n"),
    ];
    let mut wrong = Vec::new();
    for (decls, body) in cases {
        let src = game(decls, body);
        let (ds, runs) = verdict(&src);
        // Only the declaration's report, on the pool's line (line 2 or 3).
        let pool_line = src.lines().position(|l| l.starts_with("pool")).unwrap() + 1;
        let only_decl = ds.len() == 1 && ds[0].contains(&format!(" :{pool_line} "));
        if runs || !only_decl {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

/// F2: Revision 71's "an operator with one Unknown side judges the other
/// alone" misses a compound assignment whose place is poison and a
/// fixed-point literal under `%`. With `g` a global whose written type
/// failed, `g += true`, `g |= b`, `g <<= b` and `g % 1.5` say nothing,
/// though no partner makes a `bool` under `+`, `|` or `<<`, or a fixed
/// point under `%`, right; `x += true`, `g + true` and `g & b` keep theirs.
/// stmts.rs ▸ refused_write_value judges a compound's right side alone
/// with no operator, and operands_poison.rs ▸ known_beside_poison reads
/// only a typed side, not a literal one.
#[test]
#[ignore = "rv77b F2: a compound assignment to poison, and a fixed literal under %, keep no error"]
fn rv77b_f2_compound_and_literal_beside_poison_keep_their_error() {
    let decls = "var g: u8[5000000000] = 0\nvar x: u8 = 0\nvar b: bool = false\n";
    let lines = ["g += true", "g |= b", "g <<= b", "x = g % 1.5"];
    let mut wrong = Vec::new();
    for line in lines {
        let src = game(decls, &format!("  {line}\n"));
        let (ds, runs) = verdict(&src);
        let own = ds.iter().any(|d| d.starts_with("D-TYPE-MISMATCH :6 "));
        if runs || !own {
            wrong.push(format!("{line}: runnable {runs} {ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

/// F4: a global typed by a member of a module ldh-std does not embed,
/// valued by that type's constructor, now draws two reports at one span
/// for its one fault: `a call of this callee` and `a global of no known
/// type: f` (before 0166864b, only the second). untyped_globals.rs ▸
/// failed_global_decl types the value alone (`against_error`) before the
/// gap, and a call of the unembedded type is a defect of its own there,
/// though it depends on the failed type, as `none` does, which that doc
/// comment exempts. The blocks spike writes this value as a scene field.
#[test]
#[ignore = "rv77b F4: a failed global's constructor value is reported beside the declaration's gap"]
fn rv77b_f4_a_failed_globals_constructor_value_is_one_report() {
    let decls = "use std.blocks { Playfield }\nvar well: u8 = 0\n";
    let lines = [
        "var f: Playfield = Playfield(source: well, x: 1, y: 0, w: 10, h: 18)\n",
        "let q: Playfield = Playfield(x: 1)\n",
    ];
    let mut wrong = Vec::new();
    for line in lines {
        let src = game(&format!("{decls}{line}"), "");
        let (ds, runs) = verdict(&src);
        if runs || ds.len() != 1 {
            wrong.push(format!("{line}runnable {runs} {ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}
