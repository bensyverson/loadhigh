//! Review rv69's findings fixed (leaves `6s7Ybl`, `ikye36`), beyond its
//! probes (rv69_probes.rs): the pool-member worklist keeps the member set
//! the fixed point found (F1); a cast remedy parenthesizes by the operand
//! as written (F2).

use ldh_check::core_lang::debug::elaborated;

use super::rv66b_fixes::both_say;

// ---- F1: the members of a pool Actor callee, found by a worklist -------

const HERO: &str = "actor Hero 8x8 {\n  hp: u8 = 1\n}\nvar top: Actor? = none\n";

/// Whether a `Hero` held across a wait after calling `zap` with `body`
/// (passed `bs`, a pool of `Ball`) is reported: true when `zap` kills an
/// `Actor` that is not a member of its `pool Actor` parameter.
fn hero_held(body: &str) -> bool {
    let src = format!(
        "{HERO}proc zap(xs: pool Actor, a: Actor, i: u8) {{\n{body}\n}}\ntask t(h: Hero, a: Actor) {{\n  zap(bs, a, 0)\n  wait 1\n  n = h.hp\n}}\n"
    );
    let (today, _) = both_say(&src);
    today
        .iter()
        .any(|d| d.starts_with("D-REF-ACROSS-WAIT h: Hero"))
}

/// A chain of aliases of a member, in any order of binding, is a member.
#[test]
fn an_alias_chain_of_a_member_kills_only_the_pools_passed() {
    for body in [
        "  let m = xs[i] else { return }\n  let c = m\n  let d = c\n  let e = d\n  kill e",
        "  for b in xs {\n    let c = b\n    let d = c\n    kill d\n  }",
        "  if let m = xs.first {\n    let c = m\n    let d = c\n    kill d\n  }",
    ] {
        assert!(!hero_held(body), "{body}");
    }
}

/// An alias chain is no member when any link has another binding that
/// is no member, when its head is no member, or when the value is a
/// member only on some paths (`??`, `if`): review rv69's sound cases.
#[test]
fn an_alias_chain_with_a_link_not_a_member_kills_every_kind() {
    let body = "  let m = a\n  let c = m\n  let d = c\n  kill d";
    assert!(hero_held(body), "{body}");
}

/// A value that is a member only on some paths (`??`, `if`) is no
/// member. The cut-over (Revision 61's side tables) lost both: the
/// elaborator left a `pool Actor` subscript untyped, so the kill's value
/// was Unknown and killed no kind (leaf `nGXwvM`). The `if` form's value
/// is an `Actor?`, so its kill is D-OPTIONAL-UNCHECKED too, and the third
/// body unwraps it.
#[test]
fn a_member_on_some_paths_only_kills_every_kind() {
    for body in [
        "  let m = xs[i] ?? a\n  let c = m\n  kill c",
        "  let m = if i == 0 { xs[0] } else { a }\n  let c = m\n  kill c",
        "  let m = if i == 0 { xs[0] } else { a }\n  if let c = m {\n    kill c\n  }",
    ] {
        assert!(hero_held(body), "{body}");
    }
}

/// A link bound twice (`let c = m`, then `if let c = top`) is refused as
/// D-SHADOWS-LOCAL; since the cut-over that one error is the program's
/// only report there, so the kill's reach is not observable through it.
#[test]
fn a_link_bound_twice_is_refused_as_a_shadow() {
    let src = format!(
        "{HERO}proc zap(xs: pool Actor, i: u8) {{\n  let m = xs[i] else {{ return }}\n  let c = m\n  kill c\n  if let c = top {{\n    n = 1\n  }}\n}}\n"
    );
    let (today, _) = both_say(&src);
    assert!(
        today.iter().any(|d| d.starts_with("D-SHADOWS-LOCAL")),
        "{today:?}"
    );
}

// ---- F2: a cast remedy parenthesizes by the operand as written ---------

/// The remedy of the elaborator's one diagnostic for `let y = {e}`.
fn cast_remedy(e: &str) -> String {
    let src = format!("enum E {{ a, b }}\nproc g(i: u8) {{\n  let y = {e}\n}}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let diags = elaborated(&[p]).diags;
    assert_eq!(diags.len(), 1, "{e}\n{diags:#?}");
    diags[0].split_once(" | ").expect("a remedy").1.to_owned()
}

/// A compound operand the elaborator folds to a constant is pasted in
/// parentheses, as one it does not fold is: the remedy decides by the
/// operand's syntax, not its folded node. Each was pasted bare, which
/// still parsed as meant, since every operator that folds binds tighter
/// than `!=`; no refused cast's remedy pasted a folded operand where
/// that changed the parse (rv69 F2's probe, retired).
#[test]
fn a_folded_compound_operand_is_pasted_in_parentheses() {
    for (e, want) in [
        ("(1 + 2) as bool", "compare it, (1 + 2) != 0"),
        ("(1 << 2) as bool", "compare it, (1 << 2) != 0"),
        ("(1 as fx) as bool", "compare it, (1 as fx) != 0"),
        ("(-1) as bool", "compare it, (-1) != 0"),
        ("(i + 1) as bool", "compare it, (i + 1) != 0"),
        ("(min(1, 2)) as bool", "compare it, min(1, 2) != 0"),
        ("(i as E) as bool", "as an integer, ((i as E) as u8) != 0"),
        ("(E.a) as bool", "as an integer, (E.a as u8) != 0"),
    ] {
        let r = cast_remedy(e);
        assert!(r.ends_with(want), "{e}\n{r}");
    }
}

// ---- F3: the hidden-pool remedy names only a pool of the kind ----------

const ROCKS: &str = "actor Mortal 8x8 {\n  hp: u8 = 0\n}\nactor Rock 8x8 {\n  hp: u8 = 0\n}\npool mortals: Rock[3]\n";

/// The elaborator's one diagnostic for `src`.
fn one(src: &str) -> String {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    let e = elaborated(&[p]);
    assert!(e.defects.is_empty(), "defects: {:?}\n{src}", e.defects);
    assert_eq!(e.diags.len(), 1, "{:?}\n{src}", e.diags);
    e.diags[0].clone()
}

/// A local, a parameter or a field that hides a pool of another kind is
/// no pool this spawn could reach by renaming it: the remedy is the one
/// it gives where nothing is hidden, naming a pool of the kind if one is
/// declared, else saying to declare one.
#[test]
fn a_name_hiding_a_pool_of_another_kind_gets_the_unhidden_remedy() {
    for (pools, tail) in [
        (
            "pool ms: Mortal[3]\n",
            "| spawn Mortal(…) in ms, a pool of Mortal",
        ),
        (
            "",
            "| spawn Mortal(…) in a pool of Mortal: declare pool NAME: Mortal[N], or take into: pool Mortal",
        ),
    ] {
        for body in [
            "scene K {\n  let mortals: u8 = 3\n  spawn Mortal() in mortals\n}\n",
            "proc f(mortals: u8) {\n  spawn Mortal() in mortals\n}\n",
            "actor Boss 8x8 {\n  mortals: u8 = 0\n  every frame {\n    spawn Mortal() in mortals\n  }\n}\n",
        ] {
            let d = one(&format!("{ROCKS}{pools}{body}"));
            assert!(d.ends_with(tail), "{body}{d}");
        }
    }
}

// ---- F4: a compound write through an optional is one report ------------

const BALL: &str = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\nactor F 8x8 {\n  us: Ball[2]\n  ms: Ball?[2]\n}\npool rocks: Ball[3]\n";

/// Each compound write through an optional is the one report the plain
/// write gives, at the optional, in both checkers (leaf `ikye36`).
#[test]
fn a_compound_write_through_an_optional_is_reported_once_at_the_optional() {
    for (body, want) in [
        (
            "proc a(g: Ball) {\n  g.mate.hp += 1\n}\n",
            "D-OPTIONAL-UNCHECKED [g.mate] g.mate may be none",
        ),
        (
            "proc a(g: F) {\n  g.ms[1].hp -= 1\n}\n",
            "D-OPTIONAL-UNCHECKED [g.ms[1]] g.ms[1] may be none",
        ),
        (
            "proc a(g: F) {\n  g.us[1].mate.hp += 1\n}\n",
            "D-OPTIONAL-UNCHECKED [g.us[1].mate] g.us[1].mate may be none",
        ),
        (
            "proc a(t: Ball?) {\n  t.hp += 1\n}\n",
            "D-OPTIONAL-UNCHECKED [t] t may be none",
        ),
        (
            "proc a() {\n  rocks.first.hp += 1\n}\n",
            "D-OPTIONAL-UNCHECKED [rocks.first] rocks.first may be none",
        ),
        (
            "proc a(g: Ball) {\n  g.mate.hp += g.hp * 2\n}\n",
            "D-OPTIONAL-UNCHECKED [g.mate] g.mate may be none",
        ),
    ] {
        let src = format!("{BALL}{body}");
        let d = one(&src);
        assert!(d.starts_with(want), "{body}{d}");
        // The plain write gives the same report, in each checker (its
        // remedy may quote the statement as written). Today's checker
        // accepts both forms through `rocks.first`, a difference the
        // cut-over settles.
        let plain = format!(
            "{BALL}{}",
            body.replacen(" += ", " = ", 1).replacen(" -= ", " = ", 1)
        );
        let report = |d: &str| d.split_once(" | ").map_or(d, |(r, _)| r).to_owned();
        assert_eq!(report(&one(&plain)), report(&d), "the elaborator, {body}");
        assert_eq!(
            today_codes(&src),
            today_codes(&plain),
            "today's checker\n{body}"
        );
    }
}

fn today_codes(src: &str) -> Vec<&'static str> {
    let p = ldh_syntax::check("t.ldh", src);
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .map(|d| d.code.name())
        .collect()
}

/// The right side of a refused compound write is still judged alone: its
/// own read through an optional is a second report, at that optional.
#[test]
fn a_refused_compound_writes_right_side_is_still_judged() {
    let src = format!("{BALL}proc a(g: Ball, k: Ball) {{\n  g.mate.hp += k.mate.hp\n}}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    let mut diags = elaborated(&[p]).diags;
    diags.sort();
    assert_eq!(diags.len(), 2, "{diags:#?}");
    assert!(
        diags[0].starts_with("D-OPTIONAL-UNCHECKED [g.mate] "),
        "{diags:#?}"
    );
    assert!(
        diags[1].starts_with("D-OPTIONAL-UNCHECKED [k.mate] "),
        "{diags:#?}"
    );
}
