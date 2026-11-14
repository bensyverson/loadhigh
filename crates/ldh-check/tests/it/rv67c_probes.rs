//! Review rv67c's probes of 4371f136, 0cb5ea5f, 1fc034b9, 61d3187a and
//! 8ee9740e. Each failing probe is marked `#[ignore = "rv67c F<n>: …"]`
//! so it is the fix's red test.

use ldh_check::core_lang::debug::elaborated;

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// Today's checker's diagnostics (all severities), each `CODE [text] message`.
fn today_all(src: &str) -> Vec<String> {
    ldh_check::check(&[parse(src)])
        .diagnostics
        .iter()
        .map(|d| {
            let at = src
                .get(d.primary.start..d.primary.end)
                .unwrap_or("?")
                .trim();
            format!("{} [{at}] {}", d.code.name(), d.message)
        })
        .collect()
}

fn today(src: &str) -> Vec<String> {
    today_all(src)
        .into_iter()
        .filter(|d| d.starts_with("D-"))
        .collect()
}

fn core(src: &str) -> Vec<String> {
    let p = elaborated(&[parse(src)]);
    p.diags
        .iter()
        .cloned()
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

fn codes(ds: &[String]) -> Vec<String> {
    ds.iter()
        .filter(|d| d.starts_with("D-"))
        .map(|d| d.split(' ').next().unwrap_or("").to_owned())
        .collect()
}

/// Both checkers give the same error codes, and at least one.
#[track_caller]
fn both_refuse_alike(src: &str) {
    let (t, c) = (today(src), core(src));
    assert!(
        !codes(&t).is_empty() && codes(&t) == codes(&c),
        "{src}\n  today: {t:?}\n  core:  {c:?}"
    );
}

fn scene(decls: &str, body: &str) -> String {
    format!("{decls}scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n")
}

// ---- F1: a ring's method on a receiver that is no scalar and no ring ------

/// 4371f136 made the elaborator refuse `v.push(1)` on every receiver that
/// is no ring (D-UNKNOWN-NAME `v2.push is not declared`), but today's
/// checker refuses it only on a scalar (ring_method.rs ▸
/// method_on_scalar_path), so a vector, an array, a record or an actor
/// receiver is accepted by `ldh check` with no typed AST.
#[test]
#[ignore = "rv67c F1: today's checker accepts a ring method on a v2, array, record or actor"]
fn a_ring_method_on_a_vector_array_record_or_actor_is_refused_in_both() {
    for src in [
        scene("var v: v2 = (1, 2)\n", "  v.push(1)"),
        scene("var hs: u8[3] = [0, 0, 0]\n", "  hs.push(1)"),
        scene(
            "record Pt {\n  a: u8\n}\nvar p: Pt = Pt(a: 1)\n",
            "  p.push(1)",
        ),
        "actor A 8x8 {\n  hp: u8 = 1\n  self.push(1)\n}\nscene S {\n  loop { yield }\n}\nstart S\n"
            .to_owned(),
    ] {
        both_refuse_alike(&src);
    }
}

// ---- F2: a named stream's rand, typed in the elaborator only -------------

/// `bag.rand(a, b)` is typed as `rand(a, b)` in the elaborator (4371f136),
/// but today's checker reads it as no type: a result put in a `bool` or
/// bounds past the place are refused for `rand` and accepted for
/// `bag.rand`.
#[test]
#[ignore = "rv67c F2: today's checker does not type bag.rand as it types rand"]
fn a_streams_rand_is_typed_as_rand_in_both() {
    let rng = "rng bag seeded 7\nvar b: bool = false\nvar x: u8 = 0\n";
    for (plain, stream) in [
        ("  b = rand(0, 3)", "  b = bag.rand(0, 3)"),
        ("  x = rand(0, 300)", "  x = bag.rand(0, 300)"),
    ] {
        let p = scene(rng, plain);
        let s = scene(rng, stream);
        assert_eq!(
            codes(&today(&p)),
            codes(&today(&s)),
            "{s}\n  plain: {:?}\n  stream: {:?}",
            today(&p),
            today(&s)
        );
        both_refuse_alike(&s);
    }
}

// ---- F3: an rng's name anywhere but before `.rand` -------------------------

/// An `rng`'s name is no value and has no member but `rand`; today's
/// checker accepts both forms silently and the elaborator gives defects,
/// so `ldh check` passes a program with no typed AST.
#[test]
#[ignore = "kVipam: today's checker accepts an rng as a value or with another member; the cut-over replaces it with the elaborator, which refuses them"]
fn an_rng_as_a_value_or_another_member_is_refused() {
    let rng = "rng bag seeded 7\nvar x: u8 = 0\n";
    for body in ["  x = bag.push(0, 9)", "  let b = bag\n  x = b.rand(0, 9)"] {
        let s = scene(rng, body);
        assert!(!today(&s).is_empty(), "{s}\n  core: {:?}", core(&s));
    }
}

/// The elaborator's half of F3: an rng's name is no value (D-TYPE-AS-VALUE,
/// as a module's is), a member but `rand` is D-UNKNOWN-NAME, and
/// `bag.rand(…)` as a statement is refused as `rand(…)` there is.
#[test]
fn an_rng_as_a_value_or_another_member_is_refused_by_the_elaborator() {
    let rng = "rng bag seeded 7\nvar x: u8 = 0\nvar b2: bool = false\nproc bump(inout n: u8) {\n  n += 1\n}\n";
    for (body, code) in [
        ("  x = bag.push(0, 9)", "D-UNKNOWN-NAME"),
        ("  bag.push(0, 9)", "D-UNKNOWN-NAME"),
        ("  x = bag.seed", "D-UNKNOWN-NAME"),
        ("  let b = bag\n  x = b.rand(0, 9)", "D-TYPE-AS-VALUE"),
        ("  x = bag", "D-TYPE-AS-VALUE"),
        ("  b2 = bag == bag", "D-TYPE-AS-VALUE"),
        ("  for v in bag {\n    x = v\n  }", "D-TYPE-AS-VALUE"),
        ("  bag = 1", "D-TYPE-AS-VALUE"),
        ("  bag.rand = 1", "D-TYPE-AS-VALUE"),
        ("  x = bag.rand", "D-TYPE-AS-VALUE"),
        ("  x = bag[0]", "D-TYPE-AS-VALUE"),
        ("  bump(&bag)", "D-TYPE-AS-VALUE"),
        ("  text \"{bag}\" at (0, 0)", "D-TYPE-AS-VALUE"),
        ("  emit E(bag)", "D-TYPE-AS-VALUE"),
    ] {
        elaborator_refuses(&scene(rng, body), code);
    }
    let alone = |call: &str| codes(&core(&scene(rng, &format!("  {call}"))));
    let plain = alone("rand(0, 3)");
    assert!(!plain.is_empty(), "rand(0, 3) as a statement is refused");
    assert_eq!(alone("bag.rand(0, 3)"), plain);
}

/// The elaborator refuses `src` with `code` and meets no defect.
#[track_caller]
fn elaborator_refuses(src: &str, code: &str) {
    let c = core(src);
    assert!(
        codes(&c).iter().any(|c| c == code) && !c.iter().any(|d| d.starts_with("DEFECT")),
        "wanted {code} and no defect:\n{src}\n  core: {c:?}"
    );
}

// ---- F4: a raster indexed or read through anything but its bare name -----

const ROAD: &str =
    "var x: u8 = 0\nvar c: bool = false\nraster road scroll.x {\n  lines 0..144: 0\n}\n";

/// Rulings ▸ Seventy-ninth round 1: a raster cannot be indexed, in both
/// checkers. Today's checker refuses only a bare name before `[`
/// (typed_index.rs), so `(road)[0]` is accepted there while the
/// elaborator refuses it.
#[test]
#[ignore = "rv67c F4: today's checker accepts (road)[0]"]
fn a_raster_in_parentheses_indexed_is_refused_in_both() {
    both_refuse_alike(&format!("{ROAD}proc p() {{\n  x = (road)[0]\n}}\n"));
}

/// A raster's name read as a value (`let r = road`, then `r[0]`; `for v in
/// road`; `road.len`; an `if` of rasters) is accepted by today's checker
/// with no diagnostic; the elaborator gives defects, so no typed AST.
#[test]
#[ignore = "kVipam: today's checker accepts a raster read as a value; the cut-over replaces it with the elaborator, which refuses it"]
fn a_raster_read_as_a_value_is_refused() {
    for body in [
        "  let r = road\n  x = r[0]",
        "  for v in road {\n    x = v\n  }",
        "  x = road.len",
        "  x = (if c { road } else { road })[0]",
    ] {
        let s = format!("{ROAD}proc p() {{\n{body}\n}}\n");
        assert!(!today(&s).is_empty(), "{s}\n  core: {:?}", core(&s));
    }
}

/// The elaborator's half of F4's value reads (rulings ▸ Seventy-ninth
/// round 1: a band holds no values): a raster's name read or written as a
/// value is D-TYPE-AS-VALUE at the name, a member of it D-UNKNOWN-NAME; an
/// index of it stays D-TYPE-MISMATCH (raster_index.rs).
#[test]
fn a_raster_read_as_a_value_is_refused_by_the_elaborator() {
    for (body, code) in [
        ("  let r = road\n  x = r[0]", "D-TYPE-AS-VALUE"),
        ("  for v in road {\n    x = v\n  }", "D-TYPE-AS-VALUE"),
        ("  x = road.len", "D-UNKNOWN-NAME"),
        ("  x = (if c { road } else { road })[0]", "D-TYPE-AS-VALUE"),
        ("  c = road == road", "D-TYPE-AS-VALUE"),
        ("  road = 1", "D-TYPE-AS-VALUE"),
        ("  road.len = 1", "D-UNKNOWN-NAME"),
        ("  x = road[0]", "D-TYPE-MISMATCH"),
        ("  bump(&road)", "D-TYPE-AS-VALUE"),
        ("  road.push(1)", "D-UNKNOWN-NAME"),
        ("  x = road.size()", "D-UNKNOWN-NAME"),
    ] {
        let bump = "proc bump(inout n: u8) {\n  n += 1\n}\n";
        elaborator_refuses(&format!("{ROAD}{bump}proc p() {{\n{body}\n}}\n"), code);
    }
}

// ---- F5: a pool's member assigned ------------------------------------------

/// `rocks.first` (1fc034b9) and `rocks.count` read the pool; assigning
/// either is accepted by today's checker and a defect in the elaborator.
#[test]
#[ignore = "kVipam: today's checker accepts assigning pool.first or pool.count; the cut-over replaces it with the elaborator, which refuses it"]
fn assigning_a_pools_member_is_refused() {
    let pools = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";
    for body in ["  rocks.first = none", "  rocks.count = 1"] {
        let s = format!("{pools}proc p() {{\n{body}\n}}\n");
        assert!(!today(&s).is_empty(), "{s}\n  core: {:?}", core(&s));
    }
}

/// The elaborator's half of F5: `pool.first` and `pool.count` are read-only
/// built-ins, so a write to either, by assignment, compound assignment or
/// `inout`, is D-BUILTIN-READONLY, worded as `ticks`'s is; a pool has no
/// other member (D-UNKNOWN-NAME).
#[test]
fn assigning_a_pools_member_is_refused_by_the_elaborator() {
    let pools = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\nproc bump(inout n: u8) {\n  n += 1\n}\n";
    for (body, code) in [
        ("  rocks.first = none", "D-BUILTIN-READONLY"),
        ("  rocks.count = 1", "D-BUILTIN-READONLY"),
        ("  rocks.count += 1", "D-BUILTIN-READONLY"),
        ("  bump(&rocks.count)", "D-BUILTIN-READONLY"),
        ("  rocks.hp = 1", "D-UNKNOWN-NAME"),
        ("  let n: u8 = rocks.hp", "D-UNKNOWN-NAME"),
    ] {
        elaborator_refuses(&format!("{pools}proc p() {{\n{body}\n}}\n"), code);
    }
    // A pool parameter, of a kind or of a protocol, as the pool itself.
    for ty in ["Rock", "Actor"] {
        for (body, code) in [
            ("  into.count = 1", "D-BUILTIN-READONLY"),
            ("  into.first = none", "D-BUILTIN-READONLY"),
            ("  bump(&into.count)", "D-BUILTIN-READONLY"),
            ("  into.hp = 1", "D-UNKNOWN-NAME"),
        ] {
            elaborator_refuses(
                &format!("{pools}proc p(into: pool {ty}) {{\n{body}\n}}\n"),
                code,
            );
        }
    }
}

// ---- F7: a pool passed to a std fn through a qualified call ---------------

/// 0cb5ea5f: a pool passed only to a `fn` adds no kind a scene can show
/// and no pool that can hold members (04 §7 Revision 141). parts_shared.rs
/// ▸ reads_only finds the callee only as a bare NameRef, so
/// `shmup.nearest(talls, …)`, a `fn`, counts `talls`: Tall is judged
/// against Boss's keep and refused, while the same call imported
/// unqualified is clean.
#[test]
fn a_pool_passed_to_a_qualified_std_fn_is_not_shown() {
    let decls = "sprite boss 32x32 (a)\nsprite tall 88x48 (a)\nactor Boss 32x32 sprite boss {}\nactor Tall 88x48 sprite tall {}\npool bosses: Boss[5]\npool talls: Tall[1]\n";
    let body = "  sprites cycle keep Boss\n  spawn Boss() in bosses else { return }\n";
    let imported = format!(
        "game T {{ target: dmg, edition: 1 }}\nuse std.shmup {{ nearest }}\n{decls}scene Stage {{\n{body}  let n = nearest(talls, (0, 0))\n}}\nstart Stage\n"
    );
    let qualified = format!(
        "game T {{ target: dmg, edition: 1 }}\nuse std.shmup\n{decls}scene Stage {{\n{body}  let n = shmup.nearest(talls, (0, 0))\n}}\nstart Stage\n"
    );
    assert_eq!(today(&imported), Vec::<String>::new(), "{imported}");
    assert_eq!(today(&qualified), Vec::<String>::new(), "{qualified}");
}

/// The fix's reach: a qualified std `proc` may spawn into the pool it is
/// passed, so `let k = shmup.pulse(talls, …)` still counts `talls`, as the same
/// call imported does.
#[test]
fn a_pool_passed_to_a_qualified_std_proc_is_still_shown() {
    let decls = "sprite boss 32x32 (a)\nsprite tall 88x48 (a)\nactor Boss 32x32 sprite boss {}\nactor Tall 88x48 sprite tall {}\npool bosses: Boss[5]\npool talls: Tall[1]\n";
    let body = "  sprites cycle keep Boss\n  spawn Boss() in bosses else { return }\n";
    for (uses, call) in [
        ("use std.shmup { pulse }", "let k = pulse"),
        ("use std.shmup", "let k = shmup.pulse"),
        ("use std.shmup", "shmup.pulse"),
    ] {
        let s = format!(
            "game T {{ target: dmg, edition: 1 }}\n{uses}\n{decls}scene Stage {{\n{body}  {call}(talls, (0, 0), 8)\n}}\nstart Stage\n"
        );
        assert_eq!(codes(&today(&s)), ["D-CYCLE-ACTOR-TOO-BIG"], "{s}");
    }
}

/// F7's call as a statement: the callee is a place, `shmup.nearest`, not
/// an expression, and is no more shown for it.
#[test]
fn a_pool_passed_to_a_qualified_std_fn_in_a_call_statement_is_not_shown() {
    let decls = "sprite boss 32x32 (a)\nsprite tall 88x48 (a)\nactor Boss 32x32 sprite boss {}\nactor Tall 88x48 sprite tall {}\npool bosses: Boss[5]\npool talls: Tall[1]\n";
    let body = "  sprites cycle keep Boss\n  spawn Boss() in bosses else { return }\n";
    let s = format!(
        "game T {{ target: dmg, edition: 1 }}\nuse std.shmup\n{decls}scene Stage {{\n{body}  shmup.nearest(talls, (0, 0))\n}}\nstart Stage\n"
    );
    assert_eq!(today(&s), Vec::<String>::new(), "{s}");
}

// ---- F8: a pool in parentheses inside an emitted pair -----------------------

/// 0cb5ea5f reads a pool inside a pair at any depth of pairs, but today's
/// checker (pool_param.rs ▸ pair_pools) takes a bare name only, while the
/// elaborator's tree has no parentheses: `emit E(((rocks), 1))` is
/// D-ANNOTATION-NEEDED in today's checker and D-POOL-TYPE-PLACE in the
/// elaborator.
#[test]
#[ignore = "rv67c F8: the checkers disagree on a parenthesized pool inside an emitted pair"]
fn a_parenthesized_pool_inside_an_emitted_pair_is_refused_alike() {
    let s = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\nscene S {\n  on E(r) {\n    yield\n  }\n  loop { yield }\n}\nproc q() {\n  emit E(((rocks), 1))\n}\n";
    both_refuse_alike(s);
}
