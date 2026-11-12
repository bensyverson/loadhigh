//! Review rv33's probes of commits afee2a0 (review rv31's optional-chaining
//! fixes) and 93a7f13 (Fifty-second round 5, 6 and 8; review rv32's
//! fixes). A probe marked `#[ignore = "rv33 F<n>: …"]` asserts the correct
//! behavior and fails today; the rest pin what was checked and found sound.

const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
  hp: u8 = 3
  target: Foe? = none
  xs: u8[4]
}
actor Foe 8x8 {
  hp: u8 = 1
  next: Foe? = none
}
pool bs: Ball[4]
var g: u8 = 0
var w: u16 = 0
var s: i8 = 0
var n: u8 = 1
var flag: bool = false
scene Main {
  yield
}
";

fn diags_of(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn diags(body: &str) -> Vec<ldh_diag::Diagnostic> {
    diags_of(&format!("{DECLS}{body}"))
}

/// Each diagnostic as `CODE :line message | remedy`, its line counted
/// within `body`.
fn shown(body: &str) -> Vec<String> {
    let lines = DECLS.lines().count() as u32;
    diags(body)
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line - lines,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn has(body: &str, code: &str) -> bool {
    diags(body).iter().any(|d| d.code.name() == code)
}

/// `body` after DECLS with every fix applied, latest first.
fn fixed(body: &str) -> String {
    let src = format!("{DECLS}{body}");
    let mut edits: Vec<_> = diags(body).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src;
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out[DECLS.len()..].to_owned()
}

// ---- F3: a chain's optional value escapes through built-ins, lists, loops -------

/// Ruled (optional-chaining design ▸ item 3): a chain's optional value
/// cannot be passed. rv31's fixes refuse it as a call's argument, an
/// operand, an index and a condition; `min`, `max`, `clamp` and `rand`
/// arguments, an array literal's element, and `for`'s iterable are silent.
#[test]

fn a_chained_value_through_a_built_in_a_list_or_a_loop_is_refused() {
    let mut silent = Vec::new();
    for stmt in [
        "g = min(b?.hp, 3)",
        "g = max(b?.hp, 3)",
        "g = clamp(b?.hp, 0, 3)",
        "g = rand(b?.hp)",
        "let a = [b?.hp, 1]",
        "for x in b?.xs {\n    g = x\n  }",
    ] {
        let body = format!("proc p(b: Ball?) {{\n  {stmt}\n}}\n");
        if !has(&body, "D-OPTIONAL-RESULT") {
            silent.push(format!("{stmt}: {:?}", shown(&body)));
        }
    }
    assert!(silent.is_empty(), "silent:\n{}", silent.join("\n"));
}

/// Sound: the consumers rv31 named, and a few more, refuse it.
#[test]
fn a_chained_value_into_a_call_a_return_or_a_store_is_refused() {
    for body in [
        "fn f(k: u8) -> u8 {\n  return k\n}\nproc p(b: Ball?) {\n  g = f(b?.hp)\n}\n",
        "fn r(b: Ball?) -> u8 {\n  return b?.hp\n}\n",
        "proc p(b: Ball?) {\n  g += b?.hp\n}\n",
        "proc p(b: Ball?) {\n  let v = b?.hp\n}\n",
        "proc p(b: Ball?) {\n  g = abs(b?.vx) as u8\n}\n",
        "proc p(b: Ball?) {\n  g = (if flag { b?.hp } else { 1 }) + 1\n}\n",
    ] {
        assert!(has(body, "D-OPTIONAL-RESULT"), "{body}: {:?}", shown(body));
    }
}

// ---- D-NEVER-NONE's fixes: they parse, keep meaning, and settle ----------------

/// Sound: each D-NEVER-NONE fix gives a program that parses and checks
/// with no D-NEVER-NONE left and no new error, and that keeps a `??`
/// still in use.
#[test]
fn never_none_fixes_parse_and_settle() {
    for (body, want) in [
        (
            "proc p(b: Ball?) {\n  if let b {\n    g = b?.hp ?? 0\n  }\n}\n",
            "g = b.hp\n",
        ),
        (
            "proc p(b: Ball?) {\n  if let b {\n    g = b ?.hp ?? 0\n  }\n}\n",
            "g = b.hp\n",
        ),
        (
            "proc p(b: Ball?) {\n  if let b {\n    g = b?.target?.hp ?? 0\n  }\n}\n",
            "?? 0",
        ),
        (
            "proc p(b: Ball?, c: Foe) {\n  if let b {\n    var k: Foe = b?.target ?? c\n  }\n}\n",
            "b.target ?? c",
        ),
        (
            "proc p(b: Ball?) {\n  if let b {\n    g = (b?.hp ?? 0) + 1\n  }\n}\n",
            "g = (b.hp) + 1",
        ),
        (
            "proc p(b: Ball?) {\n  if let b {\n    g = b?.xs[0] ?? 0\n  }\n}\n",
            "g = b.xs[0]\n",
        ),
    ] {
        let after = fixed(body);
        assert!(after.contains(want), "{body}\n=>\n{after}");
        let left = diags_of(&format!("{DECLS}{after}"));
        assert!(
            left.iter()
                .all(|d| d.severity != ldh_diag::Severity::Error && d.code.name() != "D-NEVER-NONE"),
            "{after}\n{left:?}"
        );
    }
}

/// Two narrowed chains in one `??`: the first `?.`'s fix drops `?? b?.hp
/// ?? 0` whole and the second's edits inside that span, so applied
/// together (08 ▸ D-MEMBER-TWICE, Revision 51: overlapping edits are a
/// defect) they leave the block unclosed.
#[test]

fn two_never_none_fixes_in_one_coalesce_parse() {
    let body = "proc p(b: Ball?) {\n  if let b {\n    g = b?.hp ?? b?.hp ?? 0\n  }\n}\n";
    let edits: Vec<_> = diags(body)
        .into_iter()
        .flat_map(|d| d.fixes)
        .map(|e| {
            (
                e.span.start - DECLS.len(),
                e.span.end - DECLS.len(),
                e.replacement,
            )
        })
        .collect();
    let after = fixed(body);
    let parse = ldh_syntax::check("t.ldh", &format!("{DECLS}{after}"));
    assert!(
        parse.errors().is_empty(),
        "{edits:?}\n{after}\n{:?}",
        parse.errors()
    );
}

// ---- `~` on a literal (Fifty-second round 8) -------------------------------------

/// Sound: `~` on a literal flips straight into an integer place or a cast
/// (and beside a typed partner: below); beside a literal or shifted it is
/// exact, as ruled.
#[test]
fn a_complement_flips_only_straight_into_its_place() {
    for (body, code) in [
        ("proc p() {\n  g = ~0\n}\n", None),
        ("proc p() {\n  g = (~0)\n}\n", None),
        ("proc p() {\n  w = ~0 as u8\n}\n", None),
        ("proc p() {\n  g = if flag { ~0 } else { 3 }\n}\n", None),
        ("proc p() {\n  s = ~200\n}\n", Some("D-LITERAL-RANGE")),
        ("proc p() {\n  g = ~0 >> 1\n}\n", Some("D-LITERAL-RANGE")),
        ("proc p() {\n  g = ~300\n}\n", Some("D-LITERAL-RANGE")),
    ] {
        let got = shown(body);
        match code {
            None => assert_eq!(got, Vec::<String>::new(), "{body}"),
            Some(c) => assert!(got.iter().any(|d| d.starts_with(c)), "{body}: {got:?}"),
        }
    }
}

/// The integrator's decision (04 §6, Revision 84, extending Fifty-second
/// round 8; rv33 SUSPECTED): `~` on a literal beside a typed integer
/// partner flips within the partner's type, as in a place, so `g = n & ~1`
/// is a `u8` and no D-NARROWING; one neither the type nor its complement
/// holds stays exact.
#[test]
fn a_complement_beside_a_typed_partner_flips_in_its_type() {
    for stmt in [
        "g = n & ~1",
        "g = ~1 & n",
        "g = n | (~1)",
        "g = n ^ ~0",
        "w = w & ~0x0F",
        "s = s & ~3",
        "g = n & ~(-4)",
        "flag = n == ~0",
        "flag = ~0 > n",
    ] {
        let body = format!("proc p() {{\n  {stmt}\n}}\n");
        assert_eq!(shown(&body), Vec::<String>::new(), "{stmt}");
    }
    // Exact, -301 is no `u8`: D-LITERAL-RANGE beside its typed partner
    // since the hard line (rulings ▸ Fifty-second round 1; it was widened
    // and then D-NARROWING into `g`).
    assert!(has("proc p() {\n  g = n & ~300\n}\n", "D-LITERAL-RANGE"));
    // A shift's literal still needs its type written; a literal partner
    // keeps it exact.
    assert!(has("proc p() {\n  g = ~0 << n\n}\n", "D-ANNOTATION-NEEDED"));
    assert_eq!(
        shown("proc p() {\n  g = ~0 & 0xFF\n}\n"),
        Vec::<String>::new()
    );
}

// ---- F2: an `if` of mixed arms into a typed place --------------------------------

/// literal_fit.rs ▸ arms_type (rv32's fix) types an `if` of a literal and
/// a value of another type than the place's as Unknown, as
/// chain_misuse::branches does two typed arms that differ, and the place
/// never judges Unknown: a literal the place cannot hold, a bool, and a
/// signed value all pass, where the same value alone is refused.
#[test]

fn an_if_of_mixed_arms_is_judged_by_its_place() {
    let mut silent = Vec::new();
    for (stmt, alone) in [
        ("w = if flag { 70000 } else { g }", "w = 70000"),
        ("g = if flag { true } else { 3 }", "g = true"),
        ("g = if flag { 3 } else { s }", "g = s"),
        ("g = if flag { g } else { s }", "g = s"),
        ("g = if flag { w } else { 3 }", "g = w"),
    ] {
        let alone_body = format!("proc p() {{\n  {alone}\n}}\n");
        assert!(!shown(&alone_body).is_empty(), "{alone} alone is refused");
        let body = format!("proc p() {{\n  {stmt}\n}}\n");
        if shown(&body).is_empty() {
            silent.push(stmt);
        }
    }
    assert!(silent.is_empty(), "accepted: {silent:?}");
}

// ---- F5: a row-valued constant hides a cell's read of itself -------------------

/// const_cycles.rs ▸ reads, since rv32 F4's fix, takes a `let` of no record
/// type naming a row whole (`let H: foes.Row = foes.B`, or untyped) to read
/// no cell. True of `H` itself, but `let V: u8 = H.hp` then reads
/// `foes.B.hp` through it, and nothing records that: with cell `B: V`,
/// `V` is defined by itself, refused written `foes.B.hp` (rv28 F6) and
/// clean through `H` (it was refused before 93a7f13, when `H` read every
/// cell of `B`).
#[test]

fn a_cell_reading_itself_through_a_row_valued_let_is_a_cycle() {
    let table = |v: &str, lets: &str| {
        format!(
            "record Foe {{ hp: u8, next: foes.Row }}\n{lets}let V: u8 = {v}\ntable foes: Foe (hp, next) {{\n  A: 1 .A\n  B: V .A\n}}\nscene Main {{\n  yield\n}}\n"
        )
    };
    let direct = diags_of(&table("foes.B.hp", ""));
    assert!(
        direct.iter().any(|d| d.code.name() == "D-RECURSION"),
        "direct: {direct:?}"
    );
    for lets in ["let H: foes.Row = foes.B\n", "let H = foes.B\n"] {
        let through = diags_of(&table("H.hp", lets));
        assert!(
            through.iter().any(|d| d.code.name() == "D-RECURSION"),
            "{lets}: {through:?}"
        );
    }
}

/// The same cycle through a `let` naming such a `let`, and through a cell
/// that reads the row's own cell through one; a field of the row read
/// through it that is not in the cycle stays clean.
#[test]
fn a_cycle_through_a_chain_of_row_lets_or_from_a_cell_is_found() {
    let cycle = |src: &str| {
        let d = diags_of(src);
        d.iter().any(|d| d.code.name() == "D-RECURSION")
    };
    let head = "record Foe { hp: u8, next: foes.Row }\n";
    let tail = "scene Main {\n  yield\n}\n";
    assert!(cycle(&format!(
        "{head}let H = foes.B\nlet H2 = H\nlet V: u8 = H2.hp\ntable foes: Foe (hp, next) {{\n  A: 1 .A\n  B: V .A\n}}\n{tail}"
    )));
    assert!(cycle(&format!(
        "{head}let H = foes.B\nlet V: u8 = foes.A.hp\ntable foes: Foe (hp, next) {{\n  A: H.hp .A\n  B: V .A\n}}\n{tail}"
    )));
    assert!(!cycle(&format!(
        "{head}let H = foes.B\nlet V: u8 = H.hp\ntable foes: Foe (hp, next) {{\n  A: V .A\n  B: 2 .A\n}}\n{tail}"
    )));
}

// ---- the shifted literal's remedy (Fifty-second round 5) -------------------------

/// Sound: following each remedy for a shift straight into a typed place
/// gives a program with no error.
#[test]
fn a_shift_remedy_once_followed_checks_clean() {
    for (stmt, remedy) in [
        ("s = 1 << n", "(1 as i8) << n"),
        ("s = (1 << n)", "(1 as i8) << n"),
        ("g = ~0 << n", "(~0 as u8) << n"),
        ("s = ~0 << n", "(~0 as i8) << n"),
        ("w = ~1 << n", "(~1 as u16) << n"),
    ] {
        let got = shown(&format!("proc p() {{\n  {stmt}\n}}\n"));
        assert!(got.len() == 1 && got[0].contains(remedy), "{stmt}: {got:?}");
        let lhs = stmt.split('=').next().unwrap();
        let body = format!("proc p() {{\n  {lhs}= {remedy}\n}}\n");
        assert_eq!(shown(&body), Vec::<String>::new(), "{body}");
    }
}

/// A shift whose value reaches its place through another shift names the
/// smallest type holding the literal, `u8`, and following that remedy
/// into an `i8` draws D-NARROWING. (Ruled only for a shift "straight into"
/// a place; SUSPECTED, not a defect.)
#[test]
fn a_shift_through_another_shift_names_the_smallest_type() {
    let got = shown("proc p() {\n  s = 1 << n << 1\n}\n");
    assert!(got.iter().any(|d| d.contains("(1 as u8) << n")), "{got:?}");
}

// ---- depth: the new expected-type paths at the parser's limit --------------------

/// The largest `n` for which `make(n)` parses with no error.
fn deepest_accepted(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| ldh_syntax::check("t.ldh", &make(n)).errors().is_empty();
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 2048 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Sound: if-expressions into a typed place (if_expecting ▸ arms_type),
/// `~` into a place (complement_expecting), a shift in parentheses into a
/// place (shift_expecting) and `~` under casts (complement_cast), each at
/// the parser's deepest and one past it, check without overflowing.
#[test]
fn expected_type_paths_at_the_parsers_limit_check() {
    let shapes: [&dyn Fn(usize) -> String; 4] = [
        &|n| {
            format!(
                "{DECLS}proc f() {{\n  g = {}3{}\n}}\n",
                "if flag { ".repeat(n),
                " } else { ~0 }".repeat(n)
            )
        },
        &|n| {
            format!(
                "{DECLS}proc f() {{\n  g = {}0{}\n}}\n",
                "~(".repeat(n),
                ")".repeat(n)
            )
        },
        &|n| {
            format!(
                "{DECLS}proc f() {{\n  g = {}1{}\n}}\n",
                "(1 << ".repeat(n),
                ")".repeat(n)
            )
        },
        &|n| {
            format!(
                "{DECLS}proc f() {{\n  g = {}~0{}\n}}\n",
                "(".repeat(n),
                " as u8)".repeat(n)
            )
        },
    ];
    for make in shapes {
        let n = deepest_accepted(make);
        for m in [n, n + 1] {
            let parses = [ldh_syntax::check("t.ldh", &make(m))];
            let _ = ldh_check::check(&parses);
        }
    }
}
