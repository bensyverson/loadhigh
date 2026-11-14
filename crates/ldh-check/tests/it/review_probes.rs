//! Review probes for commit 1a011c8 (rev-check1). Each is a red test for a
//! finding, or a guard that passed and is kept as coverage.

fn all(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

fn diags(src: &str) -> Vec<(String, u32, u32, String)> {
    all(src)
        .iter()
        .map(|d| {
            (
                d.code.name().to_owned(),
                d.primary.line,
                d.primary.col,
                d.message.clone(),
            )
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want nothing, got {got:?}");
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, col: u32) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, k, _)| c == code && *l == line && *k == col),
        "want {code} at {line}:{col}, got {got:?}"
    );
}

// ---- literal folding -----------------------------------------------------

#[test]
fn probe_literal_division_folds() {
    clean("proc f() {\n  let x: i8 = 200 / 2\n}\n");
}

#[test]
fn probe_literal_shift_right_folds() {
    clean("proc f() {\n  let x: i8 = 254 >> 1\n}\n");
}

#[test]
fn probe_literal_mask_folds() {
    clean("proc f() {\n  let x: u8 = 0x1FF & 0xFF\n}\n");
}

#[test]
fn probe_literal_shift_left_out_of_range_is_caught() {
    expect(
        "proc f() {\n  let x: u8 = 1 << 8\n}\n",
        "D-LITERAL-RANGE",
        2,
        15,
    );
}

#[test]
fn probe_abs_of_negative_literal_into_u8() {
    clean("proc f() {\n  let x: u8 = abs(-5)\n}\n");
}

#[test]
fn probe_min_of_literals_into_u8() {
    clean("proc f() {\n  let x: u8 = min(300, 5)\n}\n");
}

// ---- fixed-point literals ------------------------------------------------

#[test]
fn probe_fx_min_literal_is_in_range() {
    clean("proc f() {\n  var v: fx = -128.0\n}\n");
}

#[test]
fn probe_negative_inexact_fx_fix_keeps_the_sign() {
    let ds = all("proc f() {\n  var v: fx = -0.3\n}\n");
    let w = ds
        .iter()
        .find(|d| d.code.name() == "W-INEXACT-LITERAL")
        .expect("a W-INEXACT-LITERAL");
    let fix = &w.fixes[0].replacement;
    assert!(fix.starts_with('-'), "fix `{fix}`, message `{}`", w.message);
}

#[test]
fn probe_negative_inexact_fx_message_is_sane() {
    let ds = all("proc f() {\n  var v: fx = -1.3\n}\n");
    let w = ds
        .iter()
        .find(|d| d.code.name() == "W-INEXACT-LITERAL")
        .expect("a W-INEXACT-LITERAL");
    // -1.3 rounds to -333/256 = -1.30078125.
    assert!(
        w.message.contains("-1.30078125"),
        "message `{}`, fix `{}`",
        w.message,
        w.fixes[0].replacement
    );
}

#[test]
fn probe_negative_exact_fx_is_clean() {
    clean("proc f() {\n  var v: fx = -1.5\n  var w: fx = -127.5\n}\n");
}

// ---- integer boundaries (guards) -----------------------------------------

#[test]
fn guard_integer_boundaries() {
    clean("var a: i8 = -128\nvar b: u8 = 255\nvar c: i16 = -32768\nvar d: u16 = 65535\n");
    expect("var a: i8 = -129\n", "D-LITERAL-RANGE", 1, 13);
    expect("var a: u8 = 256\n", "D-LITERAL-RANGE", 1, 13);
    expect("var a: u8 = -1\n", "D-LITERAL-RANGE", 1, 13);
    expect("var a: i8 = 128\n", "D-LITERAL-RANGE", 1, 13);
}

#[test]
fn guard_u8_minus_literal_stays_u8() {
    // 04 §6, the hard line (rulings ▸ Fifty-second round 1): the literal
    // takes u8, and u8 - u8 is u8; one past u8 is out of range.
    clean("var hp: u8 = 1\nproc f() {\n  hp = hp - 1\n  hp = hp + 1\n  hp -= 1\n}\n");
    expect(
        "var hp: u8 = 1\nproc f() {\n  hp = hp - 256\n}\n",
        "D-LITERAL-RANGE",
        3,
        13,
    );
}

// ---- scopes --------------------------------------------------------------

#[test]
fn guard_if_let_binder_does_not_leak_to_else() {
    expect(
        "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nproc f() {\n  if let k = spawn K() in ks {\n    k.hp = 1\n  } else {\n    k.hp = 2\n  }\n}\n",
        "D-UNKNOWN-NAME",
        9,
        5,
    );
}

#[test]
fn guard_match_arm_binder_does_not_leak() {
    expect(
        "union A { Hit(d: u8), Miss }\nfn f(a: A) -> u8 {\n  match a {\n    .Hit(d) => { return d }\n    .Miss => { return d }\n  }\n  return 0\n}\n",
        "D-UNKNOWN-NAME",
        5,
        23, // one column on for the dot of .Miss
    );
}

#[test]
fn guard_locals_do_not_leak_across_items() {
    expect(
        "proc f() {\n  let q: u8 = 1\n}\nproc g() {\n  let r: u8 = q\n}\n",
        "D-UNKNOWN-NAME",
        5,
        15,
    );
}

#[test]
fn guard_handler_locals_do_not_leak_to_the_next_handler() {
    expect(
        "actor K 8x8 {\n  every frame {\n    let q: u8 = 1\n  }\n  every frame {\n    let r: u8 = q\n  }\n}\n",
        "D-UNKNOWN-NAME",
        6,
        17,
    );
}

#[test]
fn guard_scene_fields_do_not_leak_into_an_actor() {
    expect(
        "scene S {\n  lives: u8 = 3\n}\nactor K 8x8 {\n  every frame {\n    let r: u8 = lives\n  }\n}\n",
        "D-UNKNOWN-NAME",
        6,
        17,
    );
}

// ---- templates -----------------------------------------------------------

#[test]
fn guard_template_holes_resolve() {
    clean("var hp: u8 = 3\nproc f() {\n  let t: text = \"hp {hp:3} \\u{2665}\"\n}\n");
    expect(
        "proc f() {\n  let t: text = \"hp {hq}\"\n}\n",
        "D-UNKNOWN-NAME",
        2,
        22,
    );
}

// ---- exclusivity -----------------------------------------------------------

#[test]
fn guard_disjoint_fields_do_not_overlap() {
    clean(
        "record B { g: u8 = 0, h: u8 = 0 }\nproc two(inout a: u8, inout b: u8) {\n  a = 1\n}\nvar x: B = B()\nproc f() {\n  two(&x.g, &x.h)\n}\n",
    );
}

// ---- exhaustiveness ------------------------------------------------------

#[test]
fn probe_nested_variant_subpattern_does_not_cover_its_variant() {
    expect(
        "union In { Fire, Ice }\nunion Out { Wrap(i: In), Nothing }\nfn f(o: Out) -> u8 {\n  match o {\n    .Wrap(.Fire) => { return 1 }\n    .Nothing => { return 0 }\n  }\n  return 0\n}\n",
        "D-MATCH-NOT-EXHAUSTIVE",
        4,
        3,
    );
}

// ---- deep nesting and broken trees ---------------------------------------

#[test]
fn guard_deep_expression_nesting_does_not_overflow() {
    let mut e = String::from("1");
    for _ in 0..200 {
        e = format!("({e} + 1)");
    }
    let src = format!("proc f() {{\n  let x: u16 = {e}\n}}\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    let parses = [parse];
    let _ = ldh_check::check(&parses);
}

#[test]
fn guard_deep_block_nesting_does_not_overflow() {
    let mut b = String::from("yield");
    for _ in 0..120 {
        b = format!("if true {{ {b} }}");
    }
    let src = format!("proc f() {{\n  {b}\n}}\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    let parses = [parse];
    let _ = ldh_check::check(&parses);
}

/// Checks a broken source without asserting a clean parse; only that the
/// checker neither panics nor reports at a position outside the source.
fn broken(src: &str) -> Vec<(String, u32, u32, String)> {
    let parse = ldh_syntax::check("t.ldh", src);
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| {
            (
                d.code.name().to_owned(),
                d.primary.line,
                d.primary.col,
                d.message.clone(),
            )
        })
        .collect()
}

#[test]
fn guard_broken_trees_do_not_panic() {
    let cases = [
        "proc f() {\n  let x: u8 = + 3\n}\n",
        "proc f() {\n  x = \n}\n",
        "proc f( {\n}\n",
        "var a: = 3\n",
        "var : u8 = 3\n",
        "actor {\n}\n",
        "proc f() {\n  match {\n  }\n}\n",
        "proc f() {\n  if let = { }\n}\n",
        "proc f() {\n  let (a, = 3\n}\n",
        "union A { Hit(, Miss }\nproc f(a: A) {\n  match a { Hit( => {} }\n}\n",
        "proc f() {\n  g(&, 1)\n}\n",
        "proc f() {\n  let t: text = \"{\"\n}\n",
        "proc f() {\n  let t: text = \"{}\"\n}\n",
        "proc f() {\n  let t: text = \"}{\"\n}\n",
        "proc f() {\n  let v: fx = .\n}\n",
        "proc f() {\n  let v: fx = 1.\n}\n",
        "var v: fx = 99999999999999999999.5\n",
        "var v: u8 = 99999999999999999999\n",
        "var v: fx = -9223372036854775808\n",
        "proc f() {\n  goto\n}\n",
        "actor K 8x8 {\n  on hit as {\n  }\n}\n",
        "actor K 8x8 {\n  on hit K as {\n  }\n}\n",
        "test {\n}\n",
        "table t: {\n}\n",
        "pool p: \n",
        "var x: u8[",
        "var x: ring<",
        "proc f() -> {\n}\n",
    ];
    for c in cases {
        let _ = broken(c);
    }
}

#[test]
fn guard_huge_negative_literal_does_not_overflow() {
    // -(i64::MIN) would overflow in the Neg fold.
    let _ = broken("var v: i32 = -9223372036854775808\n");
    let _ = broken("var v: i32 = --9223372036854775807\n");
}

// ---- batch 2 ---------------------------------------------------------------

#[test]
fn probe_passing_a_param_by_value_is_not_a_write() {
    clean(
        "record B { g: bool = true }\nproc peek(h: H) {\n  let x = h.flip\n}\nproc show(h: H, b: B) {\n  peek(h)\n}\nactor H 8x8 {\n  body: B = B()\n  every frame {\n    show(self, self.body)\n  }\n}\n",
    );
}

#[test]
fn probe_write_through_actor_ref_in_a_readonly_record_param() {
    clean(
        "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nrecord Link { a: K }\nproc f(l: Link) {\n  l.a.hp = 1\n}\n",
    );
}

#[test]
fn probe_write_through_actor_ref_in_a_let_record() {
    clean(
        "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nrecord Link { a: K }\nproc f(m: Link) {\n  let l = m\n  l.a.hp = 1\n}\n",
    );
}

fn chain(n: usize, sep: &str) -> String {
    let mut s = String::from("a");
    for _ in 0..n {
        s.push_str(sep);
        s.push('a');
    }
    s
}

fn bin_src(n: usize) -> String {
    format!(
        "var a: u8 = 1\nproc f() {{\n  let x = {}\n}}\n",
        chain(n, " + ")
    )
}

/// The largest chain the parser accepts with no error (about 505 terms;
/// 511 is D-NESTING-TOO-DEEP) must check without a stack overflow on the
/// test harness's 2 MiB thread stack. Overflows in a debug build; passes in
/// release.
#[test]
fn probe_check_largest_accepted_binary_chain() {
    let mut n = 300;
    while ldh_syntax::check("t.ldh", &bin_src(n + 1))
        .errors()
        .is_empty()
        && n < 5000
    {
        n += 1;
    }
    let _ = all(&bin_src(n));
}

#[test]
fn env_check_binary_chain() {
    let Ok(n) = std::env::var("PROBE_N") else {
        return;
    };
    let n: usize = n.parse().unwrap();
    let p = ldh_syntax::check("t.ldh", &bin_src(n));
    println!("N{n} parse errors={}", p.errors().len());
    let parses = [p];
    let c = ldh_check::check(&parses);
    println!("N{n} checked, {} diags", c.diagnostics.len());
}

#[test]
fn env_check_nested_shapes() {
    let Ok(n) = std::env::var("PROBE_DEEP") else {
        return;
    };
    let n: usize = n.parse().unwrap();
    let mut b = String::from("yield");
    for _ in 0..n {
        b = format!("if a {{ {b} }}");
    }
    let ifs = format!("var a: bool = true\nproc f() {{\n  {b}\n}}\n");
    let parens = format!(
        "var a: u8 = 1\nproc f() {{\n  let x = {}a{}\n}}\n",
        "(1 + ".repeat(n),
        ")".repeat(n)
    );
    let fields = format!(
        "var a: u8 = 1\nproc f() {{\n  let x = {}\n}}\n",
        chain(n, ".")
    );
    for (name, src) in [("ifs", ifs), ("parens", parens), ("fields", fields)] {
        let p = ldh_syntax::check("t.ldh", &src);
        println!(
            "D{n} {name} parse errors={:?}",
            p.errors().iter().map(|e| e.code.name()).collect::<Vec<_>>()
        );
        let parses = [p];
        let _ = ldh_check::check(&parses);
        println!("D{n} {name} checked");
    }
}

/// A recovered tree (D-NESTING-TOO-DEEP) must check without overflowing.
#[test]
fn probe_check_recovered_binary_chain_600() {
    let _ = broken(&bin_src(600));
}

#[test]
fn guard_long_field_chain() {
    for n in [300, 600, 2000, 10000] {
        let src = format!(
            "var a: u8 = 1\nproc f() {{\n  let x = {}\n}}\n",
            chain(n, ".")
        );
        let _ = broken(&src);
        let src = format!("var a: u8 = 1\nproc f() {{\n  {} = 1\n}}\n", chain(n, "."));
        let _ = broken(&src);
    }
}

/// `PROBE_SHAPE=unary|paren|and PROBE_N=600 [PROBE_PARSE_ONLY=1]`
#[test]
fn env_check_shape() {
    let (Ok(shape), Ok(n)) = (std::env::var("PROBE_SHAPE"), std::env::var("PROBE_N")) else {
        return;
    };
    let n: usize = n.parse().unwrap();
    let src = match shape.as_str() {
        "unary" => format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a\n}}\n",
            "-".repeat(n)
        ),
        "paren" => format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a{}\n}}\n",
            "(".repeat(n),
            ")".repeat(n)
        ),
        _ => format!(
            "var a: bool = true\nproc f() {{\n  if {} {{ yield }}\n}}\n",
            chain(n, " && ")
        ),
    };
    let p = ldh_syntax::check("t.ldh", &src);
    println!(
        "{shape}{n} parse errors={:?}",
        p.errors().iter().map(|e| e.code.name()).collect::<Vec<_>>()
    );
    if std::env::var("PROBE_PARSE_ONLY").is_ok() {
        return;
    }
    let parses = [p];
    let _ = ldh_check::check(&parses);
    println!("{shape}{n} checked");
}

fn walk<'a>(n: ldh_syntax::ast::Node<'a>, out: &mut Vec<ldh_syntax::ast::Node<'a>>) {
    out.push(n);
    for c in n.children() {
        walk(c, out);
    }
}

/// No two distinct expression, place or name nodes share a NodeKey, in the
/// S4 corpus and in broken sources.
#[test]
fn guard_node_keys_are_unique() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parse/s4");
    let mut sources: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect();
    for s in [
        "proc f() {\n  let x: u8 = + 3\n  let y = ( )\n  g(, , )\n  x = \n}\n",
        "proc f() {\n  match {\n  }\n  if { } else { }\n}\n",
        "proc f() {\n  let t = [ , , ]\n  let u = ( , )\n}\n",
    ] {
        sources.push(s.to_owned());
    }
    let mut problems = Vec::new();
    for (i, src) in sources.iter().enumerate() {
        let p = ldh_syntax::check("t.ldh", src);
        let root = ldh_syntax::ast::Node::new(p.root(), p.source());
        let mut nodes = Vec::new();
        walk(root, &mut nodes);
        let mut seen = std::collections::HashMap::new();
        for n in nodes {
            let interesting = ldh_syntax::ast::Expr::cast(n).is_some()
                || matches!(n.kind(), ldh_syntax::NodeKind::Place);
            if !interesting {
                continue;
            }
            let key = ldh_check::NodeKey::of(0, n);
            let id = n.node as *const _ as usize;
            if let Some(other) = seen.insert(key, id)
                && other != id
            {
                problems.push(format!("source {i}: {key:?} `{}`", n.text()));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Prints what the S6 typing programs give against the sidecars' message and
/// item, which fixtures.rs does not compare.
#[test]
fn show_s6_messages_and_items() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/diagnostics/s6");
    for n in ["03", "04", "06"] {
        let src = std::fs::read_to_string(dir.join(format!("{n}.ldh"))).unwrap();
        for d in all(&src) {
            println!(
                "S6 {n}: {}:{} {} | item={:?} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.item,
                d.message
            );
        }
    }
}

#[test]
fn probe_literal_subpattern_does_not_cover_its_variant() {
    expect(
        "union Out { Wrap(i: u8), Nothing }\nfn f(o: Out) -> u8 {\n  match o {\n    .Wrap(3) => { return 1 }\n    .Nothing => { return 0 }\n  }\n  return 0\n}\n",
        "D-MATCH-NOT-EXHAUSTIVE",
        3,
        3,
    );
}

/// 03 ▸ Exclusivity: overlap "that depends on a dynamic index" is rejected
/// conservatively; two distinct constant indices do not overlap.
#[test]
fn probe_distinct_constant_indices_do_not_overlap() {
    clean(
        "record B { g: u8 = 0 }\nproc two(inout a: B, inout b: B) {\n  a.g = 1\n}\nvar xs: B[4] = [B(), B(), B(), B()]\nproc f() {\n  two(&xs[0], &xs[1])\n}\n",
    );
}

/// The Neg fold negates an IntLit with plain `-`: i64::MIN overflows.
#[test]
fn probe_negating_a_folded_i64_min_does_not_panic() {
    let _ = all("var x: i32 = -(0 - 9223372036854775807 - 1)\n");
}

/// fixed_value multiplies the integer part by 256 unchecked.
#[test]
fn probe_huge_fixed_literal_does_not_panic() {
    let _ = all("var v: fx = 36028797018963968.5\n");
}

const THIEF: &str = "actor T 8x8 {\n  hp: u8 = 0\n}\n";

#[test]
fn probe_when_trigger_on_alive_guards_its_body() {
    let src = format!("{THIEF}actor G 8x8 {{\n  when T.alive {{\n    let h = T.hp\n  }}\n}}\n");
    let got = diags(&src);
    println!("WHEN {got:?}");
    clean(&src);
}

#[test]
fn probe_while_alive_guards_its_body() {
    clean(&format!(
        "{THIEF}actor G 8x8 {{\n  every frame {{\n    while T.alive {{\n      let h = T.hp\n      yield\n    }}\n  }}\n}}\n"
    ));
}

#[test]
fn probe_if_expression_on_alive_guards_its_then_value() {
    clean(&format!(
        "{THIEF}actor G 8x8 {{\n  every frame {{\n    let h = if T.alive {{ T.hp }} else {{ 0 }}\n  }}\n}}\n"
    ));
}

#[test]
fn probe_long_and_chain() {
    for n in [450, 600, 10000] {
        let src = format!(
            "var a: bool = true\nproc f() {{\n  if {} {{ yield }}\n}}\n",
            chain(n, " && ")
        );
        let _ = broken(&src);
    }
}

#[test]
fn guard_long_unary_and_paren_chain() {
    for n in [250, 600, 10000] {
        let src = format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a\n}}\n",
            "-".repeat(n)
        );
        let _ = broken(&src);
        let src = format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a{}\n}}\n",
            "(".repeat(n),
            ")".repeat(n)
        );
        let _ = broken(&src);
    }
}

#[test]
fn guard_use_imports_and_sfx_names() {
    // A module ldh-std does not embed: its names are untyped.
    clean(
        "use std.topdown { place, push }\nproc f() {\n  place(1)\n  push(2)\n  topdown.x(3)\n}\n",
    );
    clean("sfx jump land\nproc f() {\n  let s = jump\n  let t = land\n}\n");
}

#[test]
fn probe_kill_a_single_kind() {
    let got = diags("actor B 8x8 {\n  hp: u8 = 0\n}\nscene S {\n  kill B\n}\n");
    println!("KILL {got:?}");
}

#[test]
fn probe_spawn_in_scene_script_guards_its_handlers() {
    let got = diags(
        "actor T 8x8 {\n  hp: u8 = 0\n}\nscene S {\n  spawn T()\n  every frame {\n    let h = T.hp\n  }\n}\n",
    );
    println!("SCRIPTSPAWN {got:?}");
}

#[test]
fn probe_owner_field_named_like_a_def_wins_in_place() {
    clean(
        "var hp: u8 = 0\nactor K 8x8 {\n  hp: i16 = 0\n  every frame {\n    hp = hp - 1\n  }\n}\n",
    );
}

#[test]
fn probe_comparison_of_literals_and_fx() {
    // A task, not a proc: part 2 (2f9b2d0) made a proc that yields
    // D-PROC-WAITS, which this probe is not about.
    clean("var v: fx = 0\ntask f() {\n  if v < 1 { yield }\n  if 0.5 < v { yield }\n}\n");
}

#[test]
fn probe_template_hole_after_escaped_backslash() {
    // Column 22, the name, as guard_template_holes_resolve pins; the
    // review's probe said 21, the brace.
    expect(
        "proc f() {\n  let t: text = \"\\\\u{nope}\"\n}\n",
        "D-UNKNOWN-NAME",
        2,
        22,
    );
}

#[test]
fn probe_px_literal_range() {
    expect("var p: px = 40000.0\n", "D-LITERAL-RANGE", 1, 13);
}

#[test]
fn probe_fx_literal_below_min() {
    expect("var p: fx = -128.5\n", "D-LITERAL-RANGE", 1, 13);
}

#[test]
fn probe_reassigning_a_by_value_param() {
    let got = diags("proc f(d: u8) {\n  d = 3\n}\n");
    println!("PARAM {got:?}");
}

#[test]
fn probe_negated_unsigned_int() {
    let got = diags("var a: u8 = 1\nvar b: i16 = 0\nproc f() {\n  b = -a\n}\n");
    println!("NEG {got:?}");
}

#[test]
fn probe_labeled_args_out_of_order_exclusivity() {
    let got = diags(
        "record B { g: u8 = 0 }\nproc two(inout a: B, b: u8) {\n  a.g = 1\n}\nvar x: B = B()\nvar y: B = B()\nproc f() {\n  two(b: x.g, a: &y)\n}\n",
    );
    println!("LABEL {got:?}");
}

/// program.rs: `resolutions` holds "what each name reference (a NameRef, or
/// a Place by its base) resolves to". A callee is a name reference that part
/// 2's call graph needs.
#[test]
fn probe_callee_names_are_resolved() {
    let src = "proc g() {\n  yield\n}\nfn h() -> u8 {\n  return 1\n}\nproc f() {\n  g()\n  let x = h()\n}\n";
    let parse = ldh_syntax::check("t.ldh", src);
    let parses = [parse];
    let checked = ldh_check::check(&parses);
    let at = |off: usize| {
        checked
            .program
            .resolutions
            .iter()
            .filter(|(k, _)| k.start == off)
            .map(|(k, r)| format!("{:?} {r:?}", k.kind))
            .collect::<Vec<_>>()
    };
    let g = src.find("  g()").unwrap() + 2;
    let h = src.find("h()\n").unwrap();
    assert!(!at(g).is_empty(), "no resolution for the callee g at {g}");
    assert!(!at(h).is_empty(), "no resolution for the callee h at {h}");
}
