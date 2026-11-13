//! Review rv53's probes of e4bfa84, 6043dbd, ec3b9e9 and cceba39 (table
//! values, tile kinds, protocol pools, sprite parts, D-INOUT-UNMARKED,
//! exact fixed-point folds, shifts, and the shadow test gating). Probes that
//! need the elaborator's verdict through `ldh_check::check` run under
//! `--features ldh-check/core-typing` and are vacuous without it (each says
//! so). A failing probe is `#[ignore = "rv53 F<n>: …"]` (or `S<n>` for a
//! suspected one); `rv53_ok_…` probes record what was checked and held.

use super::shadow::CORE_TYPING;

fn check(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    ldh_check::check(&parses).diagnostics
}

/// Every diagnostic's code and line, the parser's included.
fn codes(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    let mut out: Vec<String> = parse
        .errors()
        .iter()
        .map(|d| format!("{}@{}", d.code.name(), d.primary.line))
        .collect();
    out.extend(
        check(src)
            .iter()
            .map(|d| format!("{}@{}", d.code.name(), d.primary.line)),
    );
    out
}

/// `src` with every fix of every diagnostic of `code` applied (offsets from
/// the end, so earlier edits keep their places).
fn fixed(src: &str, code: &str) -> String {
    let mut edits: Vec<ldh_diag::Edit> = check(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .flat_map(|d| d.fixes)
        .collect();
    assert!(!edits.is_empty(), "no fix for {code}:\n{src}");
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

const BUMP: &str = "proc bump(inout n: u8) {\n  n += 1\n}\n";

// ---- D-INOUT-UNMARKED (6043dbd) ----

/// F1: 08 ▸ D-INOUT-UNMARKED is fixable "when the argument is a variable,
/// field or element", but the fix is offered for any name: a `let`, a
/// top-level `let`, a by-value parameter, a `for` binder. Each fixed program
/// is refused (D-LET-REASSIGNED, D-PARAM-READONLY). The same holds for a ROM
/// row's field and a place of another type. Fixed (leaf aEbFwx): the fix is
/// offered only where the place may be written and has the parameter's
/// type; elsewhere the code stands with a remedy and no fix. (The probe
/// first applied the fix and asked for a clean program; with no fix
/// offered there is nothing to apply, so it now asks for none.)
#[test]
fn rv53_red_inout_fix_on_a_constant_name_checks() {
    if !CORE_TYPING {
        return;
    }
    for body in [
        "  let k: u8 = 1\n  bump(k)\n",
        "  bump(K)\n",
        "  bump(v)\n",
        "  for i in 0..3 {\n    bump(i)\n  }\n",
        "  bump(w)\n",
        "  bump(spells.FIRE.mp)\n",
        "  let s = spells[0]\n  bump(s.mp)\n",
    ] {
        let src = format!(
            "let K: u8 = 3\nvar w: u16 = 0\nrecord Spell {{ mp: u8 }}\ntable spells: Spell (mp) {{\n  FIRE: 4\n}}\n{BUMP}proc go(v: u8) {{\n{body}}}\n"
        );
        let ds = check(&src);
        let unmarked: Vec<_> = ds
            .iter()
            .filter(|d| d.code.name() == "D-INOUT-UNMARKED")
            .collect();
        assert_eq!(unmarked.len(), 1, "{src}\n{ds:#?}");
        assert!(unmarked[0].fixes.is_empty(), "{src}\n{:#?}", unmarked[0]);
        assert!(unmarked[0].remedy.is_some(), "{src}");
    }
}

/// F2: a parenthesized argument `bump((x))` gets its `&` inside the
/// parentheses, `bump((&x))`, which is D-SYNTAX. Fixed (leaf aEbFwx): `&`
/// takes a name (`&(x)` is D-SYNTAX too), so the fix writes the place again
/// without its parentheses, `bump(&x)`.
#[test]
fn rv53_red_inout_fix_inside_parentheses_parses() {
    if !CORE_TYPING {
        return;
    }
    for arg in ["(x)", "((x))", "(r).a", "(r.a)", "xs[(1)]", "(xs)[1]"] {
        let src = format!(
            "record R {{ a: u8 = 0 }}\nvar r: R = R()\nvar xs: u8[4] = [0, 0, 0, 0]\nvar x: u8 = 0\n{BUMP}proc go() {{\n  bump({arg})\n}}\n"
        );
        let after = fixed(&src, "D-INOUT-UNMARKED");
        assert_eq!(codes(&after), Vec::<String>::new(), "{after}");
    }
}

#[test]
fn rv53_ok_inout_fix_on_a_var_field_element_and_label_checks() {
    if !CORE_TYPING {
        return;
    }
    for arg in ["x", "r.a", "xs[1]", "n: x"] {
        let src = format!(
            "record R {{ a: u8 = 0 }}\nvar r: R = R()\nvar xs: u8[4] = [0, 0, 0, 0]\nvar x: u8 = 0\n{BUMP}proc go() {{\n  bump({arg})\n}}\n"
        );
        assert_eq!(codes(&src), ["D-INOUT-UNMARKED@9"], "{src}");
        let after = fixed(&src, "D-INOUT-UNMARKED");
        assert_eq!(codes(&after), Vec::<String>::new(), "{after}");
    }
}

// ---- the elaborator's own verdict (core_lang::debug), feature-free ----

/// The elaborator's diagnostics' codes, its defects, and whether it gave a
/// typed AST, over `src` after core_elab_stmts' DECLS (x: u8, w: u16, f:
/// fx, ok: bool).
fn elab(src: &str) -> (Vec<String>, Vec<String>, bool) {
    let p = super::core_elab_stmts::probe(src);
    let codes = p
        .diags
        .iter()
        .map(|d| d.split(' ').next().unwrap_or("").to_owned())
        .collect();
    (codes, p.defects, p.program.is_some())
}

/// The elaborator refuses `src` with `code`.
#[track_caller]
fn refuses(src: &str, code: &str) {
    let (codes, defects, typed) = elab(src);
    assert!(
        codes.iter().any(|c| c == code) && !typed,
        "wanted {code}; got {codes:?}, defects {defects:?}, typed {typed}\n{src}"
    );
}

/// The elaborator types `src` with no diagnostic and no defect.
#[track_caller]
fn accepts(src: &str) {
    let (codes, defects, typed) = elab(src);
    assert!(
        codes.is_empty() && defects.is_empty() && typed,
        "wanted a typed AST; got {codes:?}, defects {defects:?}\n{src}"
    );
}

const SPELLS: &str = "record Spell { name: text, mp: u8 }\ntable spells: Spell (name, mp) {\n  FIRE: \"FIRE\" 4\n  HEAL: \"HEAL\" 3\n}\ntable other: Spell (name, mp) {\n  A: \"A\" 1\n  B: \"B\" 2\n}\n";

// ---- table values (e4bfa84) ----

#[test]
fn rv53_ok_a_local_or_parameter_array_takes_any_row() {
    // 11-answered 332 (a): "a field or local array (which has no typed
    // index) ... stay[s] clean".
    accepts(&format!(
        "{SPELLS}fn g(r: other.Row) -> u8 {{\n  let t = spells\n  return t[r].mp\n}}"
    ));
    accepts(&format!(
        "{SPELLS}fn g(xs: Spell[2], r: other.Row) -> u8 {{\n  return xs[r].mp\n}}"
    ));
}

#[test]
fn rv53_probe_where_another_tables_row_is_caught() {
    for (body, what) in [
        (
            "fn g(r: other.Row) -> u8 {\n  return spells[r].mp\n}",
            "return",
        ),
        (
            "fn g(r: other.Row) -> u8 {\n  let y = spells[r].mp\n  return y\n}",
            "let",
        ),
        ("proc g(r: other.Row) {\n  x = spells[r].mp\n}", "assign"),
        ("proc g(r: other.Row) {\n  let s = spells[r]\n}", "let row"),
    ] {
        let (codes, defects, typed) = elab(&format!("{SPELLS}{body}"));
        eprintln!("{what}: {codes:?} {defects:?} {typed}");
    }
    let one = "record Spell { name: text, mp: u8 }\ntable spells: Spell (name, mp) {\n  FIRE: \"FIRE\" 4\n  HEAL: \"HEAL\" 3\n}\ntable other: Spell (name, mp) {\n  A: \"A\" 1\n}\n";
    for body in [
        "fn g(r: other.Row) -> u8 {\n  return spells[r].mp\n}",
        "fn cost(r: other.Row) -> u8 {\n  return spells[r].mp\n}",
    ] {
        let p = super::core_elab_stmts::probe(&format!("{one}{body}"));
        eprintln!("one-row: {:?} {:?} {:?}", p.diags, p.defects, p.program);
    }
    let p = super::core_elab_stmts::probe(&format!(
        "{SPELLS}fn cost(r: other.Row) -> u8 {{\n  return spells[r].mp\n}}"
    ));
    eprintln!("two-row: {:?} {:?} {:?}", p.diags, p.defects, p.program);
}

#[test]
fn rv53_ok_an_arrays_index_of_another_array() {
    refuses(
        &format!("{SPELLS}var arr: u8[2]\nfn g(r: spells.Row) -> u8 {{\n  return arr[r]\n}}"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
fn rv53_ok_another_tables_row_from_a_pair_binder() {
    refuses(
        &format!("{SPELLS}proc g() {{\n  for (k, s) in other {{\n    x = spells[k].mp\n  }}\n}}"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
fn rv53_probe_if_index_verdicts() {
    for body in [
        "fn g(r: other.Row) -> u8 {\n  return spells[if ok { r } else { r }].mp\n}",
        "fn g(r: other.Row, s: spells.Row) -> u8 {\n  return spells[if ok { r } else { s }].mp\n}",
        "fn g(r: other.Row, s: spells.Row) -> u8 {\n  let y = if ok { r } else { s }\n  return 0\n}",
        "var small: u8[2]\nvar big: u8[3]\nfn g(i: small.Index, j: big.Index) -> u8 {\n  return big[if ok { i } else { j }]\n}",
    ] {
        let (codes, defects, typed) = elab(&format!("{SPELLS}{body}"));
        eprintln!("ifidx: {codes:?} {defects:?} {typed}");
    }
}

/// S1 (suspected; not new in these commits): an `if` whose arms are a row
/// of another table and the table's own row indexes the table cleanly in
/// both checkers, as `big[if ok { i } else { j }]` with `i: small.Index`
/// does and `let y = if ok { r } else { s }` does; with both arms the other
/// table's row it is refused. The arms meet as integers (a row "is an
/// integer to every number rule"), so the subscript sees a plain integer;
/// whether 332's D-TYPE-MISMATCH should see through that join is unruled.
/// Fixed (leaf aEbFwx): rows of two tables are an `if` of two types (part
/// 12 ▸ An `if` expression), D-TYPE-MISMATCH at the second value.
#[test]
fn rv53_suspected_another_tables_row_in_an_if_index() {
    refuses(
        &format!(
            "{SPELLS}fn g(r: other.Row, s: spells.Row) -> u8 {{\n  return spells[if ok {{ r }} else {{ s }}].mp\n}}"
        ),
        "D-TYPE-MISMATCH",
    );
}

#[test]
fn rv53_ok_another_tables_row_in_a_compound_write() {
    refuses(
        &format!("{SPELLS}proc g(r: other.Row) {{\n  x += spells[r].mp\n}}"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
fn rv53_ok_a_table_value_is_not_another_length() {
    refuses(
        &format!(
            "{SPELLS}fn total(xs: Spell[3]) -> u8 {{\n  return xs[0].mp\n}}\nfn g() -> u8 {{\n  return total(spells)\n}}"
        ),
        "D-TYPE-MISMATCH",
    );
}

// ---- tile kinds (e4bfa84) ----

const LEVEL: &str = "tiles level_tiles (empty, wall, door_open)\ntiles other_tiles (rock)\nmap level cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\nmap cave cell 8 ram legend { '.': rock } \"\"\"\n..\n\"\"\"\n";

#[test]
fn rv53_ok_tile_kinds_do_not_cross_tilesets() {
    refuses(
        &format!("{LEVEL}fn g() -> bool {{\n  return tile_at(level, 1, 1) == other_tiles.rock\n}}"),
        "D-TYPE-MISMATCH",
    );
    refuses(
        &format!(
            "{LEVEL}proc g() {{\n  let k = tile_at(level, 1, 1)\n  settile(cave, 0, 0, k)\n}}"
        ),
        "D-TYPE-MISMATCH",
    );
}

// ---- protocol pools (e4bfa84) ----

const SHOTS: &str = "protocol Projectile { vel: vel2 }\nprotocol Hittable { hp: u8 }\nactor Shot: Projectile 8x8 {\n  vel: vel2 = (0, 0)\n}\nactor Rock: Hittable 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\npool rocks: Rock[2]\n";

#[test]
fn rv53_ok_protocol_pools_pass_on_only_to_actor() {
    refuses(
        &format!(
            "{SHOTS}proc b(into: pool Hittable) {{\n}}\nproc a(into: pool Projectile) {{\n  b(into)\n}}"
        ),
        "D-TYPE-MISMATCH",
    );
    refuses(
        &format!(
            "{SHOTS}proc b(into: pool Projectile) {{\n}}\nproc a(into: pool Actor) {{\n  b(into)\n}}"
        ),
        "D-TYPE-MISMATCH",
    );
    refuses(
        &format!(
            "{SHOTS}proc b(into: pool Shot) {{\n}}\nproc a(into: pool Projectile) {{\n  b(into)\n}}"
        ),
        "D-TYPE-MISMATCH",
    );
    accepts(&format!(
        "{SHOTS}proc b(into: pool Actor) {{\n}}\nproc a(into: pool Projectile) {{\n  b(into)\n}}\nproc t() {{\n  a(shots)\n}}"
    ));
}

#[test]
fn rv53_ok_a_protocol_pools_member_has_only_the_protocols_fields() {
    let (codes, defects, typed) = elab(&format!(
        "{SHOTS}proc a(into: pool Projectile) {{\n  for b in into {{\n    x = b.hp\n  }}\n}}"
    ));
    assert!(
        !typed && (!codes.is_empty() || !defects.is_empty()),
        "{codes:?} {defects:?}"
    );
    assert!(!codes.is_empty(), "only a defect refuses it: {defects:?}");
}

/// S2 (suspected; a documented gap, 03 Revision 108: "`spawn P(…) in into`
/// is not built there yet"): a kind spawned into a pool parameter whose
/// kind or protocol it is not (`spawn Rock() in into` with `into: pool
/// Shot`, or `pool Projectile` that Rock does not conform to) checks clean
/// in both checkers; 03 ▸ Pool parameters spawns only `P(…)` there. The
/// elaborator calls it "a spawn into a name that is no pool", an error
/// reported elsewhere, though nothing reports it. Fixed (leaf aEbFwx):
/// D-TYPE-MISMATCH at the kind.
#[test]
fn rv53_suspected_spawn_into_a_pool_parameter_of_another_kind() {
    for param in ["pool Shot", "pool Projectile"] {
        let src = format!("{SHOTS}proc fire(into: {param}) {{\n  spawn Rock() in into\n}}\n");
        refuses(&src, "D-TYPE-MISMATCH");
    }
}

// ---- sprite parts (e4bfa84) ----

const LEAD: &str = "sprite lead 32x32 from \"lead.png\" (rest, sing)\n  part who (froggy, mimi, moss)\n  part trick from \"t.png\" (plain, shades)\nsprite rear 32x32 from \"rear.png\" (rest)\n  part who (froggy, mimi, moss)\n";

#[test]
fn rv53_ok_a_part_takes_only_its_own_enum() {
    refuses(
        &format!("{LEAD}proc g() {{\n  lead.who = lead.trick\n}}"),
        "D-TYPE-MISMATCH",
    );
    refuses(
        &format!("{LEAD}proc g(n: u8) {{\n  lead.who = n as lead.Trick\n}}"),
        "D-TYPE-MISMATCH",
    );
    refuses(
        &format!("{LEAD}proc g() {{\n  lead.who = rear.who\n}}"),
        "D-TYPE-MISMATCH",
    );
    refuses(
        &format!("{LEAD}proc g() {{\n  lead.trick = .mimi\n}}"),
        "D-UNKNOWN-NAME",
    );
}

// ---- the mixed-if remedy (cceba39, operands_arms.rs) ----

const RV40: &str = "var f: fx = 1.5\nvar p: px = 2.0\nvar n: u8 = 0\nvar k: u16 = 0\nvar w: i16 = 0\nvar c: bool = false\n";

#[test]
fn rv53_probe_mixed_if_remedy_applied() {
    if !CORE_TYPING {
        return;
    }
    for body in [
        "  w = n + (if c { w } else { k })",
        "  w = clamp(n, 0, if c { w } else { k })",
        "  w += if c { n } else { k }",
        "  k = if c { n } else { k }",
        "  let y = if c { w } else { k }",
    ] {
        let src = format!("{RV40}proc go() {{\n{body}\n}}\n");
        let ds = check(&src);
        let Some(d) = ds.iter().find(|d| d.code.name() == "D-MIXED-TYPES") else {
            eprintln!("remedy: {body:?} => no D-MIXED-TYPES: {:?}", codes(&src));
            continue;
        };
        let r = d.remedy.clone().unwrap_or_default();
        let written = r.strip_prefix("write ").unwrap_or(&r);
        let written = written.split(" (").next().unwrap_or(written);
        let at = &src[d.primary.start..d.primary.end];
        let applied = src.replacen(at, written, 1);
        eprintln!(
            "remedy: {body:?} at {at:?} => {r:?} => {:?}",
            codes(&applied)
        );
    }
}

/// F4: rv40::f4_the_if_operand_remedy_applied_checks_clean, under
/// core-typing since cceba39, asserts only that no diagnostic spans the
/// rewritten `if`; the program with the remedy applied is still refused
/// (`w = n + (if c { w as i32 } else { k as i32 })` is D-MIXED-TYPES: `n`
/// is a `u8` beside an `i32`, and an `i32` into `i16` `w`). The test no
/// longer tests its title, and the remedy, applied, does not check. Fixed
/// (leaf aEbFwx): beside an integer partner the remedy casts the values to
/// the partner's type, which the `if` then meets (Fifty-fourth round 10).
#[test]
fn rv53_red_mixed_if_remedy_applied_checks_clean() {
    if !CORE_TYPING {
        return;
    }
    for body in [
        "  w = n + (if c { w } else { k })",
        "  w = clamp(n, 0, if c { w } else { k })",
        "  w += if c { n } else { k }",
    ] {
        let src = format!("{RV40}proc go() {{\n{body}\n}}\n");
        let ds = check(&src);
        assert_eq!(ds.len(), 1, "{src}\n{ds:#?}");
        let r = ds[0].remedy.clone().unwrap_or_default();
        let written = r.strip_prefix("write ").unwrap_or(&r);
        let written = written.split(" (").next().unwrap_or(written);
        let at = &src[ds[0].primary.start..ds[0].primary.end];
        let applied = src.replacen(at, written, 1);
        assert_eq!(codes(&applied), Vec::<String>::new(), "{applied}");
    }
}

// ---- exact fixed-point constants (ec3b9e9) ----

/// F5: an untyped fixed-point constant whose exact value is past `px`
/// (`let H = A * 100000`, 50000, with `A = 0.5`) is "a part dropped with no
/// diagnostic", a checker defect: the elaborator gives no typed AST and no
/// diagnostic, so `ldh_check::check` under core-typing reports nothing and
/// gives no typed AST, even where every use holds the value (`H / 4` is
/// 12500 into `px`). 04:82 and rulings ▸ Fifty-sixth round 2 judge such a
/// constant at its uses only (core_folds_shifts.rs ▸
/// an_untyped_fixed_constant_past_fx_is_no_error_at_its_declaration); its
/// declaration may not fail quietly (rulings ▸ Fifty-eighth round 1).
/// Fixed (leaf aEbFwx): the declaration is a `px` with no stored value.
#[test]
fn rv53_red_fixed_constant_past_px_is_no_silent_defect() {
    for src in [
        "let A = 0.5\nlet H = A * 100000\nvar r: px = H / 4\n",
        "let A = 0.5\nlet H = A * 100000\n",
        "let H = 40000.0\n",
    ] {
        let p = super::core_elab_stmts::probe(src);
        assert!(p.defects.is_empty(), "{src}: {:?}", p.defects);
        assert!(
            p.program.is_some() || !p.diags.is_empty(),
            "{src}: no typed AST and no diagnostic"
        );
    }
}

#[test]
fn rv53_probe_fixed_constant_past_px() {
    for src in [
        "let H = 40000.0\n",
        "let H = 40000.0\nvar r: px = H / 2\n",
        "let A = 0.5\nlet H = A * 100000\n",
        "let A = 0.5\nlet H = A * 100000\nvar r: px = H / 4\n",
        "let H = 200.0\n",
        "var r: px = 0.5 * 100000 / 4\n",
        "var r: px = 40000.0 / 2\n",
    ] {
        let p = super::core_elab_stmts::probe(src);
        eprintln!(
            "pastpx: {src:?} => diags {:?} defects {:?} typed {} earlier {:?}",
            p.diags,
            p.defects,
            p.program.is_some(),
            p.earlier
        );
        eprintln!("pastpx-check: {:?}", codes(src));
    }
}

#[test]
fn rv53_probe_fixed_fold_verdicts() {
    for src in [
        "let E = 100.0 + 100.0\nvar y5: fx = E\n",
        "var y5: fx = 100.0 + 100.0\n",
        "let E = 100.0 + 100.0\nproc g() {\n  f = E\n}\n",
        "proc g() {\n  f = 100.0 + 100.0\n}\n",
        "let D = 1.0 / 3\nproc g() {\n  f = D\n}\n",
        "proc g() {\n  f = 1.0 / 3\n}\n",
        "let C = 0.1 * 10\nproc g() {\n  f = C\n}\n",
        "proc g() {\n  f = 0.1 * 10\n}\n",
        "let A = 0.0\nlet C = A * 3 + 200\nvar r: fx = C\n",
    ] {
        let p = super::core_elab_stmts::probe(src);
        eprintln!(
            "fold: {src:?} => {:?} {:?} earlier {:?}",
            p.diags, p.defects, p.earlier
        );
    }
    for src in [
        "let C = 0.1 * 10\nproc g() {\n  f = C\n}\n",
        "proc g() {\n  f = 0.1 * 10\n}\n",
        "let D = 1.0 / 3\nproc g() {\n  f = D\n}\n",
        "proc g() {\n  f = 1.0 / 3\n}\n",
    ] {
        let p = super::core_elab_stmts::probe(src);
        let prog = p.program.unwrap_or_default();
        let line = prog
            .lines()
            .filter(|l| l.contains("f = "))
            .collect::<Vec<_>>();
        eprintln!("ast: {src:?} => {line:?}");
    }
}
