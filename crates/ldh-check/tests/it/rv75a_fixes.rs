//! Review rv75a's F1 and F3, each form the finding reaches. F1: a name an
//! `if let` or `guard let` narrowed, read after a wait that can kill its
//! kind, is its binding's optional again (03 ▸ Optional references; part
//! 12), in the elaborator as in the flow walk, at every form that asks
//! whether it can be none. F3: a global or field whose written type failed
//! is poison, as a parameter's is (part 12 ▸ Unknown is poison): its
//! declaration's D-CHECKER-GAP is its one report.

/// Every diagnostic of `src`, as `CODE :line message`.
fn diags(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    ldh_check::check(&files)
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

/// Every diagnostic of `src`, as `CODE :line`: a narrowed name's wording
/// ("checked before wait 1") differs from a plain optional's.
fn codes(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| d.splitn(3, ' ').take(2).collect::<Vec<_>>().join(" "))
        .collect()
}

/// Whether `src` checks clean and has a runnable typed AST.
fn runnable(src: &str) -> bool {
    let parse = ldh_syntax::check("t.ldh", src);
    let files = [parse];
    let checked = ldh_check::check(&files);
    checked.diagnostics.is_empty() && checked.runnable().is_some()
}

/// B can be killed (its own frame kills it), S cannot, and C, which can,
/// holds an optional B.
const KINDS: &str = "actor B 8x8 {
  hp: u8 = 1
  every frame {
    kill self
  }
}
actor S 8x8 {
  hp: u8 = 1
}
actor C 8x8 {
  t: B? = none
  every frame {
    kill self
  }
}
var n: u8 = 0
proc f(x: u8) {
  n = x
}
";

/// A task taking `b` and `o` of kind `kind`, optional, whose body is
/// `narrow` (a line), `wait 1`, then `body`.
fn task(kind: &str, narrow: &str, body: &str) -> String {
    format!("{KINDS}task t(b: {kind}?, o: {kind}?) {{\n  {narrow}\n  wait 1\n{body}}}\n")
}

/// Each form that reads a narrowed name after a wait that can kill its
/// kind, as `body`s of [`task`].
const AFTER_WAIT: &[&str] = &[
    "  n = b?.hp ?? 0\n",
    "  f(b?.hp ?? 0)\n",
    "  f(b?.hp)\n",
    "  n = b?.hp\n",
    "  b?.hp = 1\n",
    "  let c = b ?? o\n  if let c {\n    kill c\n  }\n",
    "  if let c = b {\n    n = c.hp\n  }\n",
    "  let c = b else { return }\n  n = c.hp\n",
    "  guard let b else { return }\n  n = b.hp\n",
    "  if let b {\n    n = b.hp\n  }\n",
    "  if b != none {\n    n = 1\n  }\n",
    "  if b == none {\n    return\n  }\n",
    "  n = b.hp\n",
];

/// After a wait that can kill B, a guard-narrowed `b` reads at each form
/// as the unnarrowed optional does: the program with the guard and the
/// program with a plain line in its place report the same.
#[test]
fn a_narrowed_name_after_a_killing_wait_reads_as_its_optional() {
    let mut differ = Vec::new();
    for body in AFTER_WAIT {
        let narrowed = task("B", "guard let b else { return }", body);
        let plain = task("B", "n = 0", body);
        let (dn, dp) = (codes(&narrowed), codes(&plain));
        if dn != dp {
            differ.push(format!("{narrowed}narrowed {dn:#?}\nplain {dp:#?}"));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n\n"));
}

/// The same through `if let b`, which narrows within its block.
#[test]
fn an_if_let_narrowed_name_after_a_killing_wait_reads_as_its_optional() {
    let mut differ = Vec::new();
    for body in AFTER_WAIT {
        let inner: String = body.lines().map(|l| format!("  {l}\n")).collect();
        let narrowed =
            format!("{KINDS}task t(b: B?, o: B?) {{\n  if let b {{\n    wait 1\n{inner}  }}\n}}\n");
        let plain =
            format!("{KINDS}task t(b: B?, o: B?) {{\n  if true {{\n    wait 1\n{inner}  }}\n}}\n");
        let (dn, dp) = (codes(&narrowed), codes(&plain));
        if dn != dp {
            differ.push(format!("{narrowed}narrowed {dn:#?}\nplain {dp:#?}"));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n\n"));
}

/// A guard-narrowed local (not a parameter), after a killing wait.
#[test]
fn a_narrowed_local_after_a_killing_wait_chains_clean() {
    let src = format!(
        "{KINDS}task t(q: B?) {{\n  let b = q\n  guard let b else {{ return }}\n  wait 1\n  n = b?.hp ?? 0\n}}\n"
    );
    assert!(runnable(&src), "{src}{:#?}", diags(&src));
}

/// A chain of two links, the first through a narrowed `c` after a wait
/// that can kill C.
#[test]
fn a_two_link_chain_through_a_narrowed_name_after_a_killing_wait_is_clean() {
    let src = format!(
        "{KINDS}task t(c: C?) {{\n  guard let c else {{ return }}\n  wait 1\n  n = c?.t?.hp ?? 0\n}}\n"
    );
    assert!(runnable(&src), "{src}{:#?}", diags(&src));
}

/// The clean forms run: the typed AST exists and holds no Error.
#[test]
fn chains_and_defaults_after_a_killing_wait_are_runnable() {
    for body in [
        "  n = b?.hp ?? 0\n",
        "  f(b?.hp ?? 0)\n",
        "  let c = b ?? o\n  if let c {\n    kill c\n  }\n",
    ] {
        let src = task("B", "guard let b else { return }", body);
        assert!(runnable(&src), "{src}{:#?}", diags(&src));
    }
}

/// With no wait between, the narrowing holds, and each test of `b` is
/// D-NEVER-NONE ("already checked"), as before.
#[test]
fn a_narrowed_name_with_no_wait_between_is_still_never_none() {
    let cases: &[(&str, &[&str])] = &[
        (
            "  n = b?.hp ?? 0\n",
            &[
                "D-NEVER-NONE :22 b cannot be none here (already checked), so ?. never skips",
                "D-NEVER-NONE :22 b?.hp cannot be none here (already checked), so ?? 0 is never used",
            ],
        ),
        (
            "  f(b?.hp ?? 0)\n",
            &[
                "D-NEVER-NONE :22 b cannot be none here (already checked), so ?. never skips",
                "D-NEVER-NONE :22 b?.hp cannot be none here (already checked), so ?? 0 is never used",
            ],
        ),
        // The elaborator leaves whether `b` is still narrowed to the flow
        // walk, so `b ?? o` is a `B?` as `o` is, and `kill c` is unchecked
        // too; following the first remedy (`let c = b`) clears both.
        (
            "  let c = b ?? o\n  kill c\n",
            &[
                "D-NEVER-NONE :22 b cannot be none here (already checked), so ?? o is never used",
                "D-OPTIONAL-UNCHECKED :23 c may be none here (its type is B?)",
            ],
        ),
    ];
    for (body, want) in cases {
        let src = format!(
            "{KINDS}task t(b: B?, o: B?) {{\n  guard let b else {{ return }}\n{body}  wait 1\n}}\n"
        );
        assert_eq!(diags(&src), *want, "{src}");
    }
}

/// A wait that cannot kill S leaves `b` narrowed, so `?.` and `??` on it
/// are D-NEVER-NONE after it too.
#[test]
fn a_wait_that_cannot_kill_the_kind_keeps_the_narrowing() {
    let src = task("S", "guard let b else { return }", "  n = b?.hp ?? 0\n");
    assert_eq!(
        diags(&src),
        [
            "D-NEVER-NONE :23 b cannot be none here (already checked), so ?. never skips",
            "D-NEVER-NONE :23 b?.hp cannot be none here (already checked), so ?? 0 is never used",
        ],
        "{src}"
    );
}

/// A loop's top ends the narrowing when its body waits on a kind that can
/// be killed (optional_flow.rs), so a chain at the top of the body is
/// clean, as the flow walk judges it.
#[test]
fn a_chain_at_a_waiting_loops_top_is_clean() {
    let src = format!(
        "{KINDS}task t(b: B?) {{\n  guard let b else {{ return }}\n  loop {{\n    n = b?.hp ?? 0\n    wait 1\n  }}\n}}\n"
    );
    assert!(runnable(&src), "{src}{:#?}", diags(&src));
}

/// Code after a `return` has no flow state, so the flow walk judges no
/// D-NEVER-NONE there; the elaborator, leaving that to the walk, no longer
/// refuses `?.` on a narrowed name in it. It never runs, and stays
/// W-UNREACHABLE.
#[test]
fn a_chain_on_a_narrowed_name_in_dead_code_is_only_unreachable() {
    let src = format!(
        "{KINDS}proc p(b: B?) {{\n  guard let b else {{ return }}\n  return\n  n = b?.hp ?? 0\n}}\n"
    );
    let ds = diags(&src);
    assert_eq!(codes(&src), ["W-UNREACHABLE :23"], "{src}{ds:#?}");
}

/// Each diagnostic of `src`, and whether it has a runnable typed AST.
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

const BLOCKS: &str = "use std.blocks { Playfield }\nvar n: u8 = 0\nproc q(x: u8) {\n  n = x\n}\n";
const BIG: &str = "var n: u8 = 0\nproc q(x: u8) {\n  n = x\n}\n";

/// A program whose one fault is a global or field whose written type
/// failed: each reads, writes, passes or spawns through it at every form,
/// and the declaration's D-CHECKER-GAP (`want`, its line and text) is the
/// only report; the program stays refused.
#[test]
fn a_failed_global_or_field_type_is_poison_at_every_use() {
    let global = "D-CHECKER-GAP :6 the checker cannot type this yet: a global with no type: f";
    let play =
        "D-CHECKER-GAP :6 the checker cannot type this yet: a field with no type: field of Play";
    // The length is D-LITERAL-RANGE since question 432 (it was a checker
    // gap); the declaration's one report either way.
    let big = "D-LITERAL-RANGE :5 5000000000 does not fit an array length (max 4294967295) in u8[5000000000]";
    let cases: &[(String, &[&str])] = &[
        // Globals: a read, a write, a compound write, an argument, the
        // whole, a read before the declaration.
        (
            format!("{BLOCKS}var f: Playfield\nproc p() {{\n  n = f.w\n  n = f.h\n}}\n"),
            &[global],
        ),
        (
            format!("{BLOCKS}var f: Playfield\nproc p() {{\n  f.w = 1\n  f.h = 2\n}}\n"),
            &[global],
        ),
        (
            format!("{BLOCKS}var f: Playfield\nproc p() {{\n  f.w += 1\n}}\n"),
            &[global],
        ),
        (
            format!("{BLOCKS}var f: Playfield\nproc p() {{\n  q(f.w)\n  q(f.h)\n}}\n"),
            &[global],
        ),
        (
            format!("{BLOCKS}var f: Playfield\nvar g: Playfield\nproc p() {{\n  g = f\n}}\n"),
            &[
                global,
                "D-CHECKER-GAP :7 the checker cannot type this yet: a global with no type: g",
            ],
        ),
        (
            format!("{BIG}var a: u8[5000000000]\nproc p() {{\n  n = a[0]\n  n = a[1]\n}}\n"),
            &[big],
        ),
        (
            format!("{BIG}var a: u8[5000000000]\nproc p() {{\n  a[0] = 1\n  a[1] = 2\n}}\n"),
            &[big],
        ),
        (
            format!("{BIG}var a: u8[5000000000]\nproc p() {{\n  q(a[0])\n  q(a[1])\n}}\n"),
            &[big],
        ),
        (
            format!("{BIG}proc p() {{\n  n = a[0]\n  n = a[1]\n}}\nvar a: u8[5000000000]\n"),
            &[
                "D-LITERAL-RANGE :9 5000000000 does not fit an array length (max 4294967295) in u8[5000000000]",
            ],
        ),
        // Fields: bare in the owner, through `self`, through a reference,
        // written, in a record, in a scene, an array field.
        (
            format!(
                "{BLOCKS}actor Play 8x8 {{\n  field: Playfield\n  every frame {{\n    n = field.w\n    n = field.h\n  }}\n}}\n"
            ),
            &[play],
        ),
        (
            format!(
                "{BLOCKS}actor Play 8x8 {{\n  field: Playfield\n  every frame {{\n    n = self.field.w\n  }}\n}}\n"
            ),
            &[play],
        ),
        (
            format!(
                "{BLOCKS}actor Play 8x8 {{\n  field: Playfield\n}}\nproc p(a: Play) {{\n  n = a.field.w\n  q(a.field.h)\n}}\n"
            ),
            &[play],
        ),
        (
            format!(
                "{BLOCKS}actor Play 8x8 {{\n  field: Playfield\n  every frame {{\n    field.w = 1\n    field.h = 2\n  }}\n}}\n"
            ),
            &[play],
        ),
        (
            format!(
                "{BLOCKS}actor Play 8x8 {{\n  field: Playfield\n}}\nproc p(a: Play) {{\n  a.field.w = 1\n}}\n"
            ),
            &[play],
        ),
        (
            format!(
                "{BIG}actor Play 8x8 {{\n  cells: u8[5000000000]\n  every frame {{\n    n = cells[0]\n    cells[1] = 2\n  }}\n}}\n"
            ),
            &[
                "D-LITERAL-RANGE :6 5000000000 does not fit an array length (max 4294967295) in u8[5000000000]",
            ],
        ),
        (
            format!(
                "{BIG}record R {{\n  cells: u8[5000000000]\n}}\nproc p(r: R) {{\n  n = r.cells[0]\n  q(r.cells[1])\n}}\n"
            ),
            &[
                "D-LITERAL-RANGE :6 5000000000 does not fit an array length (max 4294967295) in u8[5000000000]",
            ],
        ),
        (
            format!(
                "{BLOCKS}scene Main {{\n  field: Playfield\n  every frame {{\n    n = field.w\n    field.h = 1\n  }}\n}}\nproc p() {{\n  n = Main.field.w\n}}\n"
            ),
            &[
                "D-CHECKER-GAP :6 the checker cannot type this yet: a field with no type: field of Main",
            ],
        ),
        // A parameter's failed type, at each call.
        (
            format!("{BLOCKS}proc r(f: Playfield) {{\n}}\nproc p() {{\n  r(0)\n  r(1)\n}}\n"),
            &["D-CHECKER-GAP :6 the checker cannot type this yet: a parameter with no type: f"],
        ),
    ];
    let mut wrong = Vec::new();
    for (src, want) in cases {
        let (ds, runs) = verdict(src);
        if ds != *want || runs {
            wrong.push(format!("{src}runnable {runs} {ds:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// A failed field type at a spawn's argument and at a record's
/// construction: the declaration's report only.
#[test]
fn a_failed_field_type_is_poison_at_a_spawn_and_a_construction() {
    let cases: &[(String, &str)] = &[
        (
            format!(
                "{BIG}actor Play 8x8 {{\n  cells: u8[5000000000]\n}}\nproc p() {{\n  spawn Play(cells: 0)\n  spawn Play(cells: 1)\n}}\n"
            ),
            "D-LITERAL-RANGE :6 5000000000 does not fit an array length (max 4294967295) in u8[5000000000]",
        ),
        (
            format!(
                "{BIG}record R {{\n  cells: u8[5000000000]\n}}\nproc p() {{\n  let r = R(cells: 0)\n  let s = R(cells: 1)\n}}\n"
            ),
            "D-LITERAL-RANGE :6 5000000000 does not fit an array length (max 4294967295) in u8[5000000000]",
        ),
    ];
    for (src, want) in cases {
        let (ds, runs) = verdict(src);
        assert_eq!(ds, [*want], "{src}");
        assert!(!runs, "{src}");
    }
}

/// Poison hides no other fault: a user error beside a failed global is
/// reported, and the program is refused.
#[test]
fn a_failed_global_hides_no_other_error() {
    let src = format!("{BLOCKS}var f: Playfield\nproc p() {{\n  n = f.w\n  n = true\n}}\n");
    let (ds, runs) = verdict(&src);
    assert!(
        ds.iter().any(|d| d.starts_with("D-TYPE-MISMATCH :9")),
        "{src}{ds:#?}"
    );
    assert!(!runs, "{src}");
}

/// A global whose written type failed but whose value types alone is typed
/// by that value at its declaration, which reports nothing (03 Revision
/// 136), so its reads are no poison: they stay the checker's gap, and the
/// program is refused.
#[test]
fn a_failed_global_typed_by_its_value_is_still_refused_at_its_reads() {
    let src = format!("{BIG}var a: u8[5000000000] = 0\nproc p() {{\n  n = a[0]\n}}\n");
    let (ds, runs) = verdict(&src);
    assert!(!ds.is_empty() && !runs, "{src}{ds:#?}");
}
