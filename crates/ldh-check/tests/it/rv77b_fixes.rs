//! Review rv77b's F1, F2 and F4, each form the finding reaches (part 12 ▸
//! Unknown is poison: one fault, one error, and poison silences only what
//! depends on it). F1: a refused pool's uses are poison. F2: a compound
//! assignment to poison and a fixed-point literal beside poison keep
//! their own error. F4: a failed type's constructor is no second report.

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

/// Each diagnostic's `CODE :line`.
fn codes(ds: &[String]) -> Vec<String> {
    ds.iter()
        .map(|d| d.splitn(3, ' ').take(2).collect::<Vec<_>>().join(" "))
        .collect()
}

/// `decls` then a scene whose script is `body`.
fn game(decls: &str, body: &str) -> String {
    format!(
        "game T {{ target: dmg, edition: 1 }}\n{decls}scene S {{\n{body}  wait 1\n}}\nstart S\n"
    )
}

/// The line of `src` that starts with `prefix`, 1-based.
fn line_of(src: &str, prefix: &str) -> usize {
    src.lines().position(|l| l.starts_with(prefix)).unwrap() + 1
}

/// F1: every use of a pool whose kind is no actor kind (a record, a
/// number type) or names nothing is poison: the pool's declaration has
/// the program's one report, whatever the use.
#[test]
fn every_use_of_a_refused_pool_is_poison() {
    let record = "record R { a: u8 }\npool ps: R[2]\nactor W 8x8 {\n}\n";
    let bodies = [
        "  for p in ps {\n    p.a = 3\n  }\n",
        "  for p in ps {\n    let y = p.a\n  }\n",
        "  spawn R() in ps\n",
        "  spawn R(a: 1) in ps\n",
        "  spawn W() in ps\n",
        "  let n = ps.count\n",
        "  if let f = ps.first {\n    f.a = 1\n  }\n",
        "  if let f = ps[0] {\n    kill f\n  }\n",
        "  let r = ps[0]\n",
        "  ps[1]?.a = 2\n",
        "  for p in ps {\n    kill p\n  }\n",
    ];
    let mut wrong = Vec::new();
    for decls in [
        record.to_owned(),
        record.replace("R[2]", "u8[2]"),
        record.replace("R[2]", "Nope[2]"),
    ] {
        for body in bodies {
            let src = game(&decls, body);
            let (ds, runs) = verdict(&src);
            let pool = line_of(&src, "pool");
            let only_decl = ds.len() == 1 && ds[0].contains(&format!(" :{pool} "));
            // A record spawned into a pool of another kind is refused on
            // its own: no pool makes a record spawnable.
            let own = body.contains("spawn R") && !decls.contains("R[2]");
            let spawn = src
                .lines()
                .position(|l| l.starts_with("  spawn"))
                .map_or(0, |i| i + 1);
            let kept = own
                && ds
                    .iter()
                    .any(|d| d.starts_with(&format!("D-UNKNOWN-NAME :{spawn} R ")))
                && ds.iter().all(|d| {
                    d.contains(&format!(" :{spawn} ")) || d.contains(&format!(" :{pool} "))
                });
            if runs || !(only_decl || kept) {
                wrong.push(format!("{src}runnable {runs} {ds:#?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

/// F1: a pool parameter passed a refused pool is poison at the call, and
/// a fault that does not depend on the pool keeps its own report.
#[test]
fn a_refused_pool_passed_or_beside_an_own_fault() {
    let decls = "record R { a: u8 }\npool ps: R[2]\nactor W 8x8 {\n  hp: u8 = 0\n}\n\
                 proc each(into: pool W) {\n  for w in into {\n    w.hp = 1\n  }\n}\n";
    let mut wrong = Vec::new();
    let src = game(decls, "  each(ps)\n");
    let (ds, runs) = verdict(&src);
    if runs || codes(&ds).len() != 1 || !ds[0].contains(" :3 ") {
        wrong.push(format!("{src}runnable {runs} {ds:#?}"));
    }
    let src = game(decls, "  for p in ps {\n    let y: u8 = true\n  }\n");
    let (ds, _) = verdict(&src);
    let own = line_of(&src, "    let y");
    let elsewhere = ds
        .iter()
        .any(|d| !d.contains(" :3 ") && !d.contains(&format!(" :{own} ")));
    if elsewhere
        || !ds
            .iter()
            .any(|d| d.starts_with(&format!("D-TYPE-MISMATCH :{own} ")))
    {
        wrong.push(format!("{src}{ds:#?}"));
    }
    // A record spawned with no pool is still refused (its kind is no kind).
    let src = game(decls, "  spawn R()\n");
    let (ds, _) = verdict(&src);
    if !ds
        .iter()
        .any(|d| d.contains(&format!(" :{} ", line_of(&src, "  spawn"))))
    {
        wrong.push(format!("{src}{ds:#?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

/// F2: beside poison, an operand no partner makes right is refused, in a
/// compound assignment and as a fixed-point literal; one some partner
/// would make right says nothing.
#[test]
fn compound_and_literal_beside_poison() {
    let decls = "var g: u8[5000000000] = 0\nvar x: u8 = 0\nvar b: bool = false\n";
    let refused = [
        "g += true",
        "g -= b",
        "g |= b",
        "g &= 1.5",
        "g %= 1.5",
        "g <<= b",
        "g >>= 1.5",
        "x = g % 1.5",
        "x = 1.5 % g",
        "x = g & 1.5",
        "x = g << 1.5",
    ];
    let quiet = [
        "g += 1",
        "g -= 1.5",
        "g |= 3",
        "g <<= 1",
        "g %= x",
        "x = g % 3",
        "x = g + 1.5",
    ];
    let mut wrong = Vec::new();
    for (line, want) in refused
        .iter()
        .map(|l| (l, true))
        .chain(quiet.iter().map(|l| (l, false)))
    {
        let src = game(decls, &format!("  {line}\n"));
        let (ds, runs) = verdict(&src);
        // The declaration's length is D-LITERAL-RANGE since question 432
        // (it was a gap, dropped beside a real error); it stands beside one.
        let want_codes: &[&str] = if want {
            &["D-LITERAL-RANGE :2", "D-TYPE-MISMATCH :6"]
        } else {
            &["D-LITERAL-RANGE :2"]
        };
        if runs || codes(&ds) != want_codes {
            wrong.push(format!("{line}: runnable {runs} {ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}

/// F4: a declaration whose written type failed and whose value constructs
/// that type is one report, a global's, a `let`'s, a local's or a field
/// default's; the constructor's arguments keep their own faults.
#[test]
fn a_failed_types_constructor_is_one_report() {
    let blocks = "use std.blocks { Playfield }\nvar well: u8 = 0\n";
    let decl_cases = [
        "var f: Playfield = Playfield(source: well, x: 1)\n",
        "let q: Playfield = Playfield(x: 1)\n",
        "actor A 8x8 {\n  f: Playfield = Playfield(x: 1)\n}\n",
        "record P { f: Playfield = Playfield(x: 1) }\n",
    ];
    let mut wrong = Vec::new();
    for line in decl_cases {
        let src = game(&format!("{blocks}{line}"), "");
        let (ds, runs) = verdict(&src);
        if runs || ds.len() != 1 {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    for body in [
        "  let q: Playfield = Playfield(x: 1)\n",
        "  var q: Playfield = Playfield(x: 1)\n",
    ] {
        let src = game(blocks, body);
        let (ds, runs) = verdict(&src);
        if runs || ds.len() != 1 {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    // A scene field default (fixtures/parse/s4/blocks.ldh's `field`).
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\n{blocks}scene S {{\n  \
         f: Playfield = Playfield(x: 1)\n  wait 1\n}}\nstart S\n"
    );
    let (ds, runs) = verdict(&src);
    if runs || ds.len() != 1 {
        wrong.push(format!("{src}runnable {runs} {ds:#?}"));
    }
    // An argument's own fault is still reported.
    let src = game(
        &format!("{blocks}var r: Playfield = Playfield(x: true + 1)\n"),
        "",
    );
    let (ds, _) = verdict(&src);
    // (The declaration's gap is dropped beside it.)
    if codes(&ds) != ["D-TYPE-MISMATCH :4"] {
        wrong.push(format!("{src}{ds:#?}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n---\n"));
}
