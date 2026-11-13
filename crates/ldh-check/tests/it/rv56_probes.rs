//! Review rv56's probes of 4edae70 (the D-INOUT-UNMARKED fix, the mixed-`if`
//! remedy beside a partner), 7aa7355 (`it` over a protocol in both
//! checkers) and 85b643a (the elaborator's member index). The elaborator's
//! verdict is read through `elaborated`, which runs it in both builds;
//! today's checker through `ldh_check::check`. A failing probe is
//! `#[ignore = "rv56 F<n>"]` (or `S<n>` for a suspected one); `rv56_ok_…`
//! probes record what was checked and held.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    [p]
}

/// The elaborator's verdict.
fn elab(src: &str) -> ProgramProbe {
    elaborated(&parse(src))
}

/// Today's checker's (and, under core-typing, the elaborator's) error codes.
fn today(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

// ---- D-INOUT-UNMARKED's fix (4edae70) ----

const SWAP: &str = "var x: u8 = 0\nvar xs: u8[4] = [0, 0, 0, 0]\nproc swap(inout a: u8, inout b: u8) {\n  let t = a\n  a = b\n  b = t\n}\n";

/// F1: 08 ▸ D-INOUT-UNMARKED is fixable where `&` makes the argument a
/// place `inout` takes, but a place passed beside itself gets the `&` too,
/// and the fixed call is D-EXCLUSIVITY (08: "two inout arguments may
/// alias"). The fix teaches a call the checker then refuses.
#[test]
#[ignore = "rv56 F1"]
fn rv56_inout_fix_is_not_offered_where_it_would_alias() {
    for (call, fixed) in [
        ("swap(&x, x)", "swap(&x, &x)"),
        ("swap(x, x)", "swap(&x, &x)"),
    ] {
        let src = format!("{SWAP}proc go() {{\n  {call}\n}}\n");
        let fixed_src = format!("{SWAP}proc go() {{\n  {fixed}\n}}\n");
        // The fixed program is refused as aliasing, by today's checker.
        let after = today(&fixed_src);
        assert!(
            after.iter().any(|d| d.starts_with("D-EXCLUSIVITY")),
            "control: {after:?}\n{fixed_src}"
        );
        let p = elab(&src);
        let with_fix: Vec<_> = p
            .diags
            .iter()
            .filter(|d| d.starts_with("D-INOUT-UNMARKED") && d.contains("fix: &"))
            .collect();
        assert!(
            with_fix.is_empty(),
            "a fix that aliases: {with_fix:?}\n{src}"
        );
    }
}

/// Control: the same call shape over two distinct places keeps the fix,
/// and the fixed call checks clean in both checkers.
#[test]
fn rv56_ok_inout_fix_over_two_places_checks() {
    let src = format!("var y: u8 = 0\n{SWAP}proc go() {{\n  swap(x, y)\n}}\n");
    let p = elab(&src);
    assert_eq!(
        p.diags.iter().filter(|d| d.contains("fix: &")).count(),
        2,
        "{p:?}"
    );
    let fixed = format!("var y: u8 = 0\n{SWAP}proc go() {{\n  swap(&x, &y)\n}}\n");
    assert!(today(&fixed).is_empty(), "{:?}", today(&fixed));
    let p = elab(&fixed);
    assert!(p.diags.is_empty() && p.defects.is_empty(), "{p:?}");
}

/// F1, second shape: an actor's field passed beside the actor itself (08 ▸
/// D-EXCLUSIVITY's second template, `animate(self, self.body)`) gets the
/// fix, and `hurt(self, &self.hp)` is then D-EXCLUSIVITY.
#[test]
#[ignore = "rv56 F1"]
fn rv56_inout_fix_beside_its_actor_is_not_offered() {
    let src = "actor Hero 8x8 {\n  hp: u8 = 3\n  every frame {\n    hurt(self, self.hp)\n  }\n}\nproc hurt(h: Hero, inout n: u8) {\n  h.hp = 0\n  n += 1\n}\n";
    let fixed = src.replace("hurt(self, self.hp)", "hurt(self, &self.hp)");
    let p = elab(src);
    let offered = p.diags.iter().any(|d| d.contains("fix: &"));
    let after = today(&fixed);
    let aliases = after.iter().any(|d| d.starts_with("D-EXCLUSIVITY"));
    eprintln!("offered {offered} | after fix {after:?} | {:?}", p.diags);
    assert!(
        !(offered && aliases),
        "fix offered, fixed call refused: {after:?}"
    );
}

/// Control: places nothing may write, or of another type, get no fix
/// (rv53 F1's cases, plus a pool slot's field and a `for` binder over
/// a table).
#[test]
fn rv56_ok_inout_fix_withheld_where_no_write_reaches() {
    let head = "record Spell { mp: u8 }\ntable spells: Spell (mp) {\n  FIRE: 4\n}\nactor Foe 8x8 {\n  hp: u8 = 1\n}\npool foes: Foe[4]\nvar wide: u16 = 0\nproc bump(inout n: u8) {\n  n += 1\n}\n";
    for body in [
        "  for s in spells {\n    bump(s.mp)\n  }\n",
        "  bump(wide)\n",
        "  bump(spells[0].mp)\n",
    ] {
        let src = format!("{head}proc go() {{\n{body}}}\n");
        let p = elab(&src);
        assert!(
            p.diags.iter().all(|d| !d.contains("fix: &")),
            "{:?}\n{src}",
            p.diags
        );
    }
}

// ---- the mixed-`if` remedy beside a partner (4edae70) ----

const RV40: &str = "var n: u8 = 0\nvar k: u16 = 0\nvar w: i16 = 0\nvar c: bool = false\n";

/// Applies the elaborator's remedy (`write <text>`) for its one
/// D-MIXED-TYPES, read from the probe's `CODE [primary] message | remedy`.
fn applied(src: &str) -> (Vec<String>, String) {
    let p = elab(src);
    let Some(d) = p.diags.iter().find(|d| d.starts_with("D-MIXED-TYPES [")) else {
        return (p.diags.clone(), src.to_owned());
    };
    let rest = &d["D-MIXED-TYPES [".len()..];
    let at = &rest[..rest.find("] ").expect("primary")];
    let r = &d[d.find(" | write ").expect("a write remedy") + " | write ".len()..];
    let written = r.split(" (interpreter").next().unwrap_or(r);
    (p.diags.clone(), src.replacen(at, written, 1))
}

/// F2: rv53 F4's fix records the partner only for an `if` on an operator's
/// right (operands.rs ▸ with_right, synth_beside) and in one built-in; an
/// `if` on the left, `(if c { w } else { k }) + n`, gets the old remedy,
/// a cast toward one value's type, and applied it is still refused beside
/// the `u8` partner. Same rule (Fifty-fourth round 10), other side.
#[test]
#[ignore = "rv56 F2"]
fn rv56_mixed_if_remedy_on_the_left_applied_checks() {
    for body in [
        "  w = (if c { w } else { k }) + n",
        "  let b = (if c { w } else { k }) == n",
    ] {
        let src = format!("{RV40}proc go() {{\n{body}\n}}\n");
        let (before, fixed) = applied(&src);
        assert_ne!(
            fixed, src,
            "no D-MIXED-TYPES with a remedy: {before:?}\n{src}"
        );
        let after = today(&fixed);
        let p = elab(&fixed);
        assert!(
            after.is_empty() && p.diags.is_empty(),
            "before {before:?}\nafter {after:?} / {:?}\n{fixed}",
            p.diags
        );
    }
}

/// Control: the right-hand shapes rv53 F4 named hold.
#[test]
fn rv56_ok_mixed_if_remedy_on_the_right_applied_checks() {
    let src = format!("{RV40}proc go() {{\n  w = n + (if c {{ w }} else {{ k }})\n}}\n");
    let (_, fixed) = applied(&src);
    assert_ne!(fixed, src);
    assert!(today(&fixed).is_empty(), "{:?}\n{fixed}", today(&fixed));
}

// ---- `it` over a protocol (7aa7355) ----

const PROTO: &str = "record C { x: u8 }\nprotocol G { cell: C }\nactor A: G 8x8 {\n  cell: C = C(x: 0)\n  hp: u8 = 1\n}\n";

/// Control: inside the predicate `it` has the protocol's fields and the
/// root Actor's (03:46, `pos frame flip pal visible anim`), in both
/// checkers.
#[test]
fn rv56_ok_it_over_a_protocol_has_root_actor_fields() {
    for pred in ["it.visible", "it.cell.x == 1 && it.visible"] {
        let src = format!("{PROTO}proc f() {{\n  let b = any(G, {pred})\n}}\n");
        assert!(today(&src).is_empty(), "{:?}\n{src}", today(&src));
        let p = elab(&src);
        assert!(p.diags.is_empty() && p.defects.is_empty(), "{p:?}\n{src}");
    }
}

/// Control: a field a conformer has but the protocol lacks is refused
/// through `it` in both checkers.
#[test]
fn rv56_ok_it_over_a_protocol_lacks_a_conformers_own_field() {
    let src = format!("{PROTO}proc f() {{\n  let b = any(G, it.hp == 1)\n}}\n");
    assert!(!today(&src).is_empty(), "{src}");
    let p = elab(&src);
    assert!(!p.diags.is_empty(), "{p:?}\n{src}");
}

/// F4: rulings ▸ (the untyped built-ins, line 805 of the rulings file) 1:
/// "`it` inside an `any`/`all` nested in another is refused". The
/// elaborator refuses it (D-AMBIGUOUS-NAME, builtin_names.rs:110), but
/// today's checker leaves a nested `it` untyped (builtins.rs:316-321) and
/// says nothing, and shadow mode drops the elaborator's D-AMBIGUOUS-NAME:
/// in both builds `ldh_check::check` gives no diagnostic and no typed AST,
/// even for `it.nope`, a field no element has.
#[test]
#[ignore = "rv56 F4"]
fn rv56_nested_it_is_refused_by_check() {
    for pred in ["it.nope == 1", "it.hp == 1"] {
        let src = format!(
            "{PROTO}actor B 8x8 {{\n  hp: u8 = 1\n}}\npool bs: B[2]\nproc f() {{\n  let b = any(G, any(bs, {pred}))\n}}\n"
        );
        let p = elab(&src);
        assert!(
            p.diags.iter().any(|d| d.starts_with("D-AMBIGUOUS-NAME")),
            "control: the elaborator refuses it {p:?}"
        );
        let parses = parse(&src);
        let c = ldh_check::check(&parses);
        assert!(
            !c.diagnostics.is_empty(),
            "no diagnostic, typed AST {}\n{src}",
            c.typed.is_some()
        );
    }
}

/// Control: `it` over a protocol-typed pool parameter (03 ▸ Pool
/// parameters) is the protocol's element in both checkers.
#[test]
fn rv56_ok_it_over_a_protocol_pool_parameter() {
    let ok =
        format!("{PROTO}fn f(into: pool G) -> bool {{\n  return any(into, it.cell.x == 1)\n}}\n");
    assert!(today(&ok).is_empty(), "{:?}\n{ok}", today(&ok));
    let p = elab(&ok);
    assert!(p.diags.is_empty() && p.defects.is_empty(), "{p:?}");
    let bad = ok.replace("it.cell.x == 1", "it.hp == 1");
    assert!(!elab(&bad).diags.is_empty(), "{bad}");
}

/// F5: 7aa7355 types `it` "as the pool's or protocol's element" in today's
/// checker only where the set is typed `Ty::Array(Kind|Protocol, None)`
/// (args.rs ▸ open_it); a pool parameter (03 ▸ Pool parameters, `into:
/// pool G`) is not, so `it` stays untyped there and `any(into, it.hp == 1)`
/// over a protocol lacking `hp` checks clean, while the elaborator refuses
/// it. Shadow mode then has an elaborator-only refusal today's checker
/// lacks. Also a kind-typed pool parameter (`pool A`, `it.nope`).
#[test]
#[ignore = "rv56 F5"]
fn rv56_it_over_a_pool_parameter_is_typed_in_todays_checker() {
    for (param, pred) in [("pool A", "it.nope == 1"), ("pool G", "it.hp == 1")] {
        let src =
            format!("{PROTO}fn f(into: {param}) -> bool {{\n  return any(into, {pred})\n}}\n");
        let p = elab(&src);
        let t = today(&src);
        assert!(
            !t.is_empty(),
            "today clean; elaborator {:?}\n{src}",
            p.diags
        );
    }
}

// ---- the member index (85b643a) ----

/// Control: a frame named twice resolves to its first index, a name both a
/// frame and an animation is the frame, and two sprites keep their own
/// indexes for one frame name.
#[test]
fn rv56_ok_member_index_first_wins() {
    let src = "sprite hero 8x8 from \"h.png\" (a, b, a, walk) {\n  walk: [a, b] every 8\n}\nsprite foe 8x8 from \"f.png\" (b, a)\nactor H 8x8 sprite hero {\n  frame = hero.a\n}\nactor F 8x8 sprite foe {\n  frame = foe.a\n}\nproc p() {\n  let w = hero.walk\n}\n";
    let parses = parse(src);
    let c = ldh_check::check(&parses);
    assert!(c.diagnostics.is_empty(), "{:?}", c.diagnostics);
    let dbg = format!("{:?}", c.typed.expect("typed"));
    let frames: Vec<&str> = dbg
        .match_indices("Frame { sprite: ")
        .map(|(i, _)| &dbg[i..i + 40])
        .collect();
    // hero.a is 0 (not 2), foe.a is 1, hero.walk the frame 3.
    assert!(
        frames.iter().any(|f| f.contains("frame: 0 }")),
        "{frames:#?}"
    );
    assert!(
        frames.iter().any(|f| f.contains("frame: 1 }")),
        "{frames:#?}"
    );
    assert!(
        frames.iter().any(|f| f.contains("frame: 3 }")),
        "{frames:#?}"
    );
    assert!(
        frames.iter().all(|f| !f.contains("frame: 2 }")),
        "{frames:#?}"
    );
}

/// F3 (low; a timing bound, so a red probe outside the pre-release
/// filter until fixed, then renamed `prerelease_…`): an animation is found by building and sorting
/// the sprite's whole animation list on every use (asset_members.rs ▸
/// sprite_member, stmt_forms.rs ▸ anim_names), the scan 85b643a removed for
/// frames: N uses of one of N animations cost N² log N. rulings ▸
/// Twenty-fifth round 5: checking time is linear in program size.
#[test]
#[ignore = "rv56 F3"]
fn rv56_an_animation_costs_no_scan_of_its_sprite() {
    let mk = |n: usize, anim: bool| {
        let mut s = String::from(
            "game G { target: dmg, edition: 1 }\nsprite hero 8x8 from \"h.png\" (f0, f1) {\n",
        );
        for i in 0..n {
            s.push_str(&format!("  a{i}: [f0, f1] every 8\n"));
        }
        s.push_str("}\nactor Hero 8x8 sprite hero {\n  every frame {\n");
        for _ in 0..n {
            if anim {
                s.push_str(&format!("    self.anim = hero.a{}\n", n - 1));
            } else {
                s.push_str("    frame = frame\n");
            }
        }
        s.push_str("  }\n}\n");
        s
    };
    let time = |src: &str| {
        let parses = parse(src);
        let t = std::time::Instant::now();
        let _ = elaborated(&parses);
        t.elapsed()
    };
    let best = |src: &str| (0..3).map(|_| time(src)).min().expect("three runs");
    let (a, b) = (best(&mk(3000, false)), best(&mk(3000, true)));
    eprintln!("control {a:?} anim {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 2.0, "{a:?} then {b:?}");
}
