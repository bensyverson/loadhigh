//! Review rv69's probes of 6e7cb0d4, be37bde9 and 0fa4b66f: each is
//! ignored and fails under `--include-ignored` while its finding stands.

use std::time::{Duration, Instant};

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn time(src: &str) -> Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..2)
        .map(|_| {
            let t = Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("two runs")
}

fn probe(src: &str) -> ProgramProbe {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    elaborated(&[p])
}

/// Today's checker's diagnostics, as `CODE message`.
fn today(src: &str) -> Vec<String> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

// ---- F1: pool_members.rs ▸ member_locals is cubic on an alias chain -----

/// A callee whose body is a chain of `links` lets, each an alias of the
/// one before, the first a member of the `pool Actor` parameter (or, with
/// `pool` false, an element of a plain array).
fn alias_chain(links: usize, pool: bool) -> String {
    let param = if pool {
        "xs: pool Actor"
    } else {
        "xs: Actor[2]"
    };
    let first = if pool {
        "  let v0 = xs[0] else { return }\n"
    } else {
        "  let v0 = xs[0]\n"
    };
    let mut s = format!("proc zap({param}) {{\n{first}");
    for k in 1..=links {
        s.push_str(&format!("  let v{k} = v{}\n", k - 1));
    }
    s.push_str(&format!("  kill v{links}\n}}\n"));
    s
}

/// Each round of member_locals's fixed point scans every binding for
/// every name, and an alias chain adds one name per round: cubic in the
/// chain's length. Eight times the links must take within 16x, as the
/// other linearity probes allow (measured 2026-11-13, debug build: 36 ms
/// then 7.9 s, 215x; the same 1200-link chain is 46 ms in a callee with
/// no `pool Actor`, and 59 ms when its head is no member).
#[test]
#[ignore = "rv69 F1: pool_members member_locals is cubic on an alias chain"]
fn rv69_f1_alias_chain_in_a_pool_of_actor_callee_is_linear() {
    let (a, b) = (
        time(&alias_chain(150, true)),
        time(&alias_chain(1200, true)),
    );
    let (c, d) = (
        time(&alias_chain(150, false)),
        time(&alias_chain(1200, false)),
    );
    // The same chain in the same callee, its head not a member: one round.
    let other = alias_chain(1200, true).replace("let v0 = xs[0] else { return }", "let v0 = a");
    let e = time(&other.replace("xs: pool Actor", "xs: pool Actor, a: Actor"));
    eprintln!(
        "pool: small {a:?} large {b:?}; no pool: small {c:?} large {d:?}; head not a member {e:?}"
    );
    let a = a.max(Duration::from_millis(1));
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}

// ---- F2: a cast remedy pastes a folded constant unparenthesized ---------

/// cast_refusals.rs ▸ pasted parenthesizes by the typed node's kind, but
/// the elaborator folds `1 == 2` to a `Const`, so the remedy writes
/// `(1 == 2 as u8) as fx`, which parses as `1 == (2 as u8)`: still a
/// bool, still refused.
#[test]
#[ignore = "rv69 F2: a cast remedy for a folded compound operand does not type"]
fn rv69_f2_cast_remedy_of_a_constant_comparison_types() {
    let p = probe("proc g() {\n  let y = (1 == 2) as fx\n}\n");
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    let d = &p.diags[0];
    let (_, remedy) = d.split_once(" | ").expect("a remedy");
    let written = remedy.rsplit_once("write ").expect("written code").1;
    let followed = probe(&format!("proc g() {{\n  let y = {written}\n}}\n"));
    assert!(
        followed.diags.is_empty() && followed.defects.is_empty(),
        "{d}\nfollowed: {:?}",
        followed.diags
    );
}

// ---- F3: the hidden-pool remedy names a pool of another kind ------------

/// spawns.rs ▸ pool_hidden_by checks only that a pool of the name is
/// declared, not that it holds the kind spawned: renaming the local, as
/// the remedy says, gives a spawn of a Mortal into a pool of Rock.
#[test]
#[ignore = "rv69 F3: the hidden-pool remedy points at a pool of another kind"]
fn rv69_f3_hidden_pool_remedy_followed_types() {
    let head = "actor Mortal 8x8 {\n  hp: u8 = 0\n}\nactor Rock 8x8 {\n  hp: u8 = 0\n}\npool mortals: Rock[3]\npool ms: Mortal[3]\n";
    let p = probe(&format!(
        "{head}scene K {{\n  let mortals: u8 = 3\n  spawn Mortal() in mortals\n}}\n"
    ));
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    let d = &p.diags[0];
    if d.contains("rename the local to spawn into the pool") {
        let renamed = probe(&format!(
            "{head}scene K {{\n  let other: u8 = 3\n  spawn Mortal() in mortals\n}}\n"
        ));
        assert!(
            renamed.diags.is_empty(),
            "{d}\nrenamed: {:?}",
            renamed.diags
        );
    }
}

// ---- F4: a compound write through an optional is two reports ------------

/// The elaborator reports `g.mate.hp += 1` twice: once at `g.mate`, and
/// again at `g.mate.hp`, calling it a `Ball?` (it is a u8), with a remedy
/// `if let t = g.mate.hp`. Today's checker reports it once. `=` is once
/// in both (rv68b_fixes.rs).
#[test]
#[ignore = "rv69 F4: the elaborator reports a compound write through an optional twice"]
fn rv69_f4_compound_write_through_an_optional_is_one_report() {
    let ball = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\nactor F 8x8 {\n  us: Ball[2]\n  ms: Ball?[2]\n}\n";
    for body in [
        "proc a(g: Ball) {\n  g.mate.hp += 1\n}\n",
        "proc a(g: F) {\n  g.ms[1].hp -= 1\n}\n",
        "proc a(g: F) {\n  g.us[1].mate.hp += 1\n}\n",
    ] {
        let p = probe(&format!("{ball}{body}"));
        assert_eq!(p.diags.len(), 1, "{body}{:#?}", p.diags);
    }
}

// ---- F5: a local bound from a chain through an unwrapped name -----------

/// 0fa4b66f judges a chain through a subscript after an unwrapped name
/// where it is read, but today's typing leaves `f.ms` and `f.us[0]`
/// Unknown inside `if let f`, so a local bound from one is Unknown and a
/// read through it goes unjudged: today's checker accepts each, the
/// elaborator refuses each with D-OPTIONAL-UNCHECKED.
#[test]
#[ignore = "rv69 F5: today's checker accepts a read through a local bound from an unwrapped chain"]
fn rv69_f5_a_local_from_an_unwrapped_chain_is_judged() {
    let head = "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\nactor F 8x8 {\n  us: Ball[2]\n  ms: Ball?[2]\n}\nvar n: u8 = 0\n";
    for body in [
        "    for b in f.ms {\n      n = b.hp\n    }\n",
        "    let m = f.us[0]\n    n = m.mate.hp\n",
        "    let m = f.ms\n    n = m[0].hp\n",
    ] {
        let src = format!("{head}proc a(f: F?) {{\n  if let f {{\n{body}  }}\n}}\n");
        let elab = probe(&src).diags;
        assert!(
            elab.len() == 1 && elab[0].starts_with("D-OPTIONAL-UNCHECKED"),
            "the elaborator\n{src}{elab:#?}"
        );
        let t = today(&src);
        assert!(
            t.len() == 1 && t[0].starts_with("D-OPTIONAL-UNCHECKED"),
            "today's checker\n{src}{t:#?}"
        );
    }
}
