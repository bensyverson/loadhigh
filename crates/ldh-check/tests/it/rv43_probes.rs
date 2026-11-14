//! Review rv43's probes of the Core desugarer and resolver (commits
//! 85f4141, 9a3c3d1, 5a50320). A red probe is a finding's red test.

use ldh_check::core_lang::debug::{desugared, resolved, shared_cst_origins};

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    parses
}

fn core(src: &str) -> String {
    desugared(&parse(src)).0
}

fn drift(src: &str) -> Vec<String> {
    resolved(&parse(src)).drift
}

fn checker_codes(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

// ---- constants hidden by a root Actor field -------------------------------------

/// Today's checker reads bare `flip` in an actor as the root `Actor` field
/// (expr.rs ▸ name_value: own_actor_field before def_name), so a top-level
/// `let flip = true` does not reach it; the desugarer inlines `true`.
#[test]
fn rv43_a_root_actor_field_hides_a_constant_of_its_name() {
    let src = "let flip = true\nactor A 8x8 {\n  let f = flip\n}\n";
    // Today's checker accepts this program (no guarded name at the top level).
    let today = checker_codes(src);
    assert!(
        !today
            .iter()
            .any(|d| d.starts_with("D-SHADOWS") || d.starts_with("D-UNKNOWN")),
        "{today:?}"
    );
    let c = core(src);
    // The constant's own declaration holds `true`; the use must not.
    assert!(
        c.contains("let f = flip  --"),
        "the desugarer inlined the constant where `flip` is the actor field:\n{c}"
    );
    assert!(drift(src).is_empty(), "{:?}", drift(src));
}

/// drift.rs reported the inlined constant before the fix (this probe
/// asserted drift was not empty); with the desugarer asking the same rule
/// (scope.rs ▸ hides_value) the two agree, and the table is today's.
#[test]
fn rv43_drift_reports_the_constant_inlined_under_a_root_actor_field() {
    let src = "let flip = true\nactor A 8x8 {\n  let f = flip\n}\n";
    assert!(drift(src).is_empty(), "{:?}", drift(src));
}

/// As the base of a field read, an actor's root field does not hide a
/// constant (members.rs ▸ field; resolve/names.rs ▸ field_base_res): the
/// constant is inlined there, as before, and resolved as today.
#[test]
fn rv43_a_root_actor_field_does_not_hide_a_constant_as_a_field_base() {
    let src = "let pos = 2\nactor A 8x8 {\n  let f = pos.x\n  let g = pos\n}\n";
    let c = core(src);
    assert!(
        c.contains("let f = «2 | NameRef \"pos\" from constant».x"),
        "{c}"
    );
    assert!(c.contains("let g = pos  --"), "{c}");
    assert!(drift(src).is_empty(), "{:?}", drift(src));
}

// ---- folded constants: the fixed-point zero edge --------------------------------

/// `let A = 0.0; let B = A`: const_values folded A to the integer 0 for
/// D-DIVIDE-BY-ZERO, so B was in its integer-literal set and the desugarer
/// inlined B as the integer 0. Fixed (M2): B is the fixed-point 0.0, typed
/// as a fixed-point literal is. It was left a name in Core (part 12
/// Revision 4); since leaf `jytpVR` it is inlined as the exact fixed-point
/// value, as rulings ▸ Fifty-sixth round 2 and part 12's constant row say
/// of every constant folded from literals.
#[test]
fn rv43_a_constant_copying_a_fixed_zero() {
    for (decl, want_clean) in [("var p: fx = B", true), ("var p: u8 = B", false)] {
        let src = format!("let A = 0.0\nlet B = A\n{decl}\nlet C = A + 1\nvar q: fx = C\n");
        let today = checker_codes(&src);
        assert_eq!(today.is_empty(), want_clean, "{decl}: {today:?}");
        if !want_clean {
            assert_eq!(
                today,
                ["D-TYPE-MISMATCH expected u8 in var p, found fx (B)"],
                "as a fixed-point literal into u8 is refused"
            );
        }
        let c = core(&src);
        let inlined = decl.replace("= B", "= «0.0 | NameRef \"B\" from constant»");
        assert!(c.contains(&format!("{inlined}\n")), "{c}");
        assert!(
            c.contains("var q: fx = «1.0 | NameRef \"C\" from constant»\n"),
            "{c}"
        );
    }
}

/// A fixed zero is still a zero divisor, through a constant folded from it.
#[test]
fn rv43_a_fixed_zero_folded_into_a_constant_still_divides_by_zero() {
    let src = "let A = 0.0\nlet B = A * 3\nvar x: fx = 1.5\nproc f() {\n  x = x / B\n}\n";
    let today = checker_codes(src);
    assert!(
        today.iter().any(|d| d.starts_with("D-DIVIDE-BY-ZERO")),
        "{today:?}"
    );
}

/// `let A = 0.0; let C = A + 1` is the fixed-point 1.0 (a fixed literal
/// plus an integer literal), so `C / 2` is 0.5. const_values holds the
/// fixed zero as the integer 0 (for D-DIVIDE-BY-ZERO only) and folds C to
/// the integer 1, which the desugarer inlines: the Core's `C / 2` is the
/// integer fold 1 / 2. The known edge (`let B = A`) spreads to every
/// constant computed from a fixed zero. Since leaf `jytpVR` C is inlined
/// as the exact fixed-point 1.0 (rulings ▸ Fifty-sixth round 2), never as
/// the integer 1.
#[test]
fn rv43_a_constant_computed_from_a_fixed_zero_is_not_an_integer() {
    let src = "let A = 0.0\nlet C = A + 1\nvar q: fx = C / 2\nvar r: u8 = C\n";
    // Today's checker accepted `var r: u8 = C`; C is a fixed-point 1.0, so
    // it is refused as a fixed-point literal into u8 is (04:82).
    let today = checker_codes(src);
    assert_eq!(
        today,
        ["D-TYPE-MISMATCH expected u8 in var r, found fx (C)"]
    );
    let c = core(src);
    assert!(
        c.contains("var q: fx = («1.0 | NameRef \"C\" from constant» / 2)\n"),
        "{c}"
    );
    assert!(
        !c.contains("«1 | NameRef \"C\" from constant»"),
        "the Core inlines C, a fixed-point 1.0, as the integer 1:\n{c}"
    );
}

/// The resolver's name diagnostics against today's, sorted and deduped.
fn name_diags_differ(src: &str) -> Option<(Vec<String>, Vec<String>)> {
    const CODES: &[&str] = &[
        "D-UNKNOWN-NAME",
        "D-SHADOWS-FIELD",
        "D-SHADOWS-BUILTIN",
        "D-SHADOWS-LOCAL",
        "D-MEMBER-TWICE",
        "D-UNWRAP-NOT-LOCAL",
    ];
    let parses = parse(src);
    let line = |d: &ldh_diag::Diagnostic| {
        format!(
            "{} {}:{} {}",
            d.code.name(),
            d.primary.start,
            d.primary.end,
            d.message
        )
    };
    let mut ours: Vec<String> = resolved(&parses).diagnostics.iter().map(line).collect();
    let mut today: Vec<String> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| CODES.contains(&d.code.name()))
        .map(line)
        .collect();
    ours.sort();
    ours.dedup();
    today.sort();
    today.dedup();
    (ours != today).then_some((ours, today))
}

#[test]
fn rv43_defaults_and_scene_tests_resolve_as_today() {
    for src in [
        "fn f(a: u8, b: u8 = a) -> u8 {\n  return b\n}\n",
        "let K = 1\nfn f(K: u8, b: u8 = K) -> u8 {\n  return b\n}\n",
        "scene S {\n  lives: u8 = 3\n}\ntest T1 \"t\" in S {\n  set lives = 2\n  expect lives == 2\n}\n",
        "var o: u8? = none\nproc f() {\n  if let a = o {\n  } else if let b = a {\n  }\n}\n",
        "var o: u8? = none\nproc f() {\n  if let a = o {\n  } else {\n    let c = a\n  }\n}\n",
        "actor A 8x8 {\n  hp: u8 = 1\n  on hit A as hp {\n  }\n}\n",
        "proc f() {\n  let x = [for i in 0..3: i]\n  let y = i\n}\n",
    ] {
        assert_eq!(name_diags_differ(src), None, "{src}");
        assert!(drift(src).is_empty(), "{src}");
    }
}

#[test]
fn rv43_no_shared_cst_origins_in_assorted_forms() {
    let src = "actor B 8x8 {\n  hp: u8 = 3\n  loop { yield }\n}\npool bs: B[4]\nvar g: u8 = 0\nvar o: u8? = none\nlet K = -2\ntask walk(n: u8) -> u8 {\n  return n\n}\nproc f() {\n  let b = spawn B(hp: 1) in bs\n  g = await walk(1)\n  g = clamp(g, 1, 3)\n  let z = o else {\n    return\n  }\n  if let o {\n  }\n  g += await walk(K)\n}\n";
    assert_eq!(shared_cst_origins(&parse(src)), Vec::<String>::new());
}

// ---- evaluation order of labeled arguments --------------------------------------

/// Labeled arguments are put in parameter order by the desugarer, which is
/// safe only while every argument is pure: two `rand` draws would swap
/// which parameter they reach. Sound: today's checker refuses `rand` inside
/// an expression (D-PROC-IN-EXPRESSION), as it does a ring's `pop`.
#[test]
fn rv43_sound_rand_in_arguments_is_refused_so_reordering_is_safe() {
    let src = "fn f(a: u8, b: u8) -> u8 {\n  return a\n}\nvar x: u8 = 0\nproc g() {\n  x = f(b: rand(1, 6), a: rand(10, 60))\n}\n";
    let today = checker_codes(src);
    eprintln!("today: {today:?}");
    let c = core(src);
    assert!(
        today.iter().any(|d| d.starts_with("D-PROC-IN-EXPRESSION")),
        "today's checker accepts it, and the Core reorders the draws:\n{c}"
    );
}

// ---- a ring method called through a chain ---------------------------------------

/// Today's checker accepts a ring's method called through an optional link
/// as a statement. Part 12's sugar table has no row for it, the Core keeps
/// the `?.` in the callee place, and ldh-ir's `Place` has no optional
/// segment, so `Callee::Ring`'s receiver (an `Arg::Inout` place) cannot
/// hold it as written.
#[test]
fn rv43_a_ring_push_through_a_chain_is_accepted_today() {
    let src = "actor B 8x8 {\n  q: ring<u8, 4>\n  loop { yield }\n}\nvar b: B? = none\nproc f() {\n  b?.q.push(1)\n}\n";
    let today = checker_codes(src);
    assert!(today.is_empty(), "{today:?}");
    // Fixed (M4): the call is the body of a chain write's `if let`, on the
    // link's hidden local, so no `?.` is left in the callee's place.
    let c = core(src);
    assert!(
        c.contains("  if  -- CallStmt \"b?.q.push(1)\" from chain-write\n"),
        "{c}"
    );
    assert!(
        c.contains("««%0.q.push | Place \"b?.q.push\" from chain-write»(1)"),
        "{c}"
    );
    assert!(drift(src).is_empty(), "{:?}", drift(src));
}

/// A test's `set` through a chain (corpus: fixtures/programs/plat.ldh:208)
/// keeps its `?.` in the Core's place, though tree.rs ▸ Seg::OptField says
/// a write through a chain is an `if let` by then; ldh-ir's
/// `TestStmt::Set` takes a `Place`, which has no optional link.
#[test]
fn rv43_a_tests_set_through_a_chain_keeps_its_optional_link() {
    let src = "actor B 8x8 {\n  hp: u8 = 0\n  loop { yield }\n}\nvar w: B? = none\ntest T1 \"t\" {\n  set w?.hp = 3\n}\n";
    let today = checker_codes(src);
    assert!(today.is_empty(), "{today:?}");
    let c = core(src);
    // The origin annotations quote the CST text `w?.hp`; the place is
    // `%0.hp`, the link's hidden local's field (M4).
    assert!(
        c.contains("set «%0.hp | Place \"w?.hp\" from chain-write» = 3"),
        "the Core keeps a write through a chain as a place with `?.`:\n{c}"
    );
    assert!(drift(src).is_empty(), "{:?}", drift(src));
}

/// `g = b?.hist.pop() ?? 0` checks clean today (round51_chain_types.rs).
/// ldh-ir's `Callee::Ring` takes its receiver as `args[0]`, an
/// `Arg::Inout(Place)`, and a `Place` has no optional link, so the typed
/// AST has no way to say "pop the ring of `b` if `b` is there, else none".
/// The Core keeps the call on an `OptField` expression; no sugar row
/// rewrites it.
#[test]
fn rv43_a_ring_pop_through_a_chain_in_an_expression_is_accepted_today() {
    let src = "actor B 8x8 {\n  hist: ring<u8, 4>\n  loop { yield }\n}\nvar g: u8 = 0\nproc p(b: B?) {\n  g = b?.hist.pop() ?? 0\n  g = b?.hist.size() ?? 0\n}\n";
    let today = checker_codes(src);
    assert!(today.is_empty(), "{today:?}");
    // Awaiting a design ruling (M4 (c)): left as is, and nothing panics.
    let c = core(src);
    assert!(c.contains("g = (b?.hist.pop() ?? 0)"), "{c}");
    let _ = resolved(&parse(src));
}

// ---- nits -------------------------------------------------------------------------

/// Today's checker types an untyped `let` of `true`, a string or a char as
/// Unknown (const_values.rs ▸ const_type), so the Core inlines only the
/// numeric literals it types: an integer or one fixed-point literal.
#[test]
fn rv43_only_the_constants_todays_checker_types_are_inlined() {
    let src = "let T = true\nlet S = \"hi\"\nlet C = 'a'\nlet F = -1.5\nlet N = 3\nproc f() {\n  let t = T\n  let s = S\n  let c = C\n  let x = F\n  let n = N\n}\n";
    let c = core(src);
    for kept in ["let t = T  --", "let s = S  --", "let c = C  --"] {
        assert!(c.contains(kept), "{kept}:\n{c}");
    }
    assert!(c.contains("let x = «-«1.5 |"), "{c}");
    assert!(
        c.contains("let n = «3 | NameRef \"N\" from constant»"),
        "{c}"
    );
    assert!(drift(src).is_empty(), "{:?}", drift(src));
}

/// `if let NAME`'s clause is `let NAME = NAME`; its hidden value is
/// resolved as the name it copies (a parameter here), so the resolver
/// leaves no Core name unresolved.
#[test]
fn rv43_an_if_let_names_hidden_value_is_resolved() {
    let src = "proc f(a: u8?) {\n  if let a {\n  }\n}\n";
    let names = resolved(&parse(src)).names;
    assert!(
        names.iter().any(|n| n == "a (hidden) -> param 0"),
        "{names:?}"
    );
}

// ldh-ir's place of many segments (m5): the probe is
// crates/ldh-ir/tests/it/rv43_place_depth.rs, beside the type it tests.
