//! Probes from the independent review rv14 of 3aeb0d0 (D-UNION-EQUALITY's
//! left-variant path, the one-node quiet payload mark, `let` keywords as
//! D-RESERVED-NAME, bare frames inside an actor, and the corpus rewrites).
//! Each states what it shows and which design text it contradicts; leaf
//! `zhP8OR` fixed them. Two stay `#[ignore]`d for leaf `Y4AjbJ`, which
//! types frames by their sprite and a menu's result as `Choice`; run them
//! with `cargo test -p ldh-check --test rv14_probes -- --ignored`.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message | remedy :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect()
}

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    checked(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

const HERO: &str = "game Drawing { target: dmg, edition: 1 }\nsprite hero 8x8 (stand, walk1) {\n  walk: [stand, walk1] every 8\n}\n";

const UNIONS: &str =
    "enum Mood { calm, angry }\nunion Act { Idle, Move(by: i8) }\nunion Two { One, Pair(n: u8) }\n";

// ---- bare frames -------------------------------------------------------------

/// `pose = stand` inside an actor drawn with `hero`, where `stand` is both
/// a frame of `hero` and a member of the enum `Pose`, the field's type.
/// Before 3aeb0d0 this was D-BARE-MEMBER with the fix `.stand`
/// (implicit.rs `bare_member`: a bare name that names nothing in scope).
/// Now `name_exists` finds the frame (expr.rs `name_exists` ▸
/// `own_sprite_look`), so D-BARE-MEMBER is skipped, and the frame is typed
/// Unknown, so the enum field silently takes a frame. 03 ▸ Asset handles
/// says a frame is "a value typed by its asset", never mixable with
/// another type; 03 ▸ Enums (rulings ▸ Twenty-fifth round 1) says a
/// member is written `.stand`. Either D-BARE-MEMBER or D-TYPE-MISMATCH
/// must stand; nothing does.
#[test]
fn a_frame_named_like_a_member_of_the_expected_enum_is_not_silently_taken() {
    let src = format!(
        "{HERO}enum Pose {{ stand, sit }}\nactor Hero 8x8 sprite hero {{\n  pose: Pose = .sit\n  every frame {{ pose = stand }}\n}}\n"
    );
    assert!(!checked(&src).is_empty(), "silent: {:#?}", all(&src));
}

/// `let n: u8 = stand` and `stand + 1` inside the actor: a frame where an
/// integer is wanted. 03 ▸ Asset handles: "a comparable value of its
/// tileset's type ... never a bare integer" for tile kinds, and frames are
/// "values typed by their asset" in the same sentence. The bare frame is
/// typed Unknown (expr.rs `def_name` returns None for it), which absorbs.
/// Not new in kind: the qualified `hero.stand` is Unknown too
/// (parts.rs `sprite_field`), so this probe is low; 03's Revision 34 says
/// "built in ldh-check" without saying the frame is untyped.
/// Left ignored for leaf `Y4AjbJ` (type frames by their sprite); 03 ▸
/// Asset handles, Revision 35, says a frame is untyped until then.
#[test]
#[ignore]
fn a_bare_frame_is_not_an_integer() {
    let src = format!(
        "{HERO}actor Hero 8x8 sprite hero {{\n  every frame {{\n    let n: u8 = stand\n  }}\n}}\n"
    );
    assert_eq!(of(&src, "D-TYPE-MISMATCH").len(), 1, "{:#?}", all(&src));
}

// ---- D-UNION-EQUALITY remedies -------------------------------------------------

/// `Act.Idle == m`, `m` a `Mood`: the remedy is `write m is .Idle`, and
/// `m is .Idle` is itself D-UNKNOWN-NAME (`Mood.Idle`), since the variant is
/// looked up in the union compared (Act) while the `is` test reads the
/// other side, of another type (union_eq.rs `union_equality`:
/// `variant_named(o, u)` with `u` the variant's union, `subject_text` the
/// other side). The twin `m == Act.Idle` says the same. 08 ▸
/// D-UNION-EQUALITY, Revision 38, fixed `a == .Nope` offering `a is .Nope`
/// "itself D-UNKNOWN-NAME"; the brief's bar: each remedy must itself be
/// legal code.
#[test]
fn a_remedy_never_tests_a_variant_the_subject_lacks() {
    for cmp in ["Act.Idle == m", "m == Act.Idle"] {
        let src = format!("{UNIONS}proc p(m: Mood) {{\n  if {cmp} {{ }}\n}}\n");
        let bad: Vec<String> = all(&src)
            .into_iter()
            .filter(|d| d.contains("m is .Idle"))
            .collect();
        assert!(bad.is_empty(), "{cmp}: {bad:#?}");
    }
}

/// Both sides variants: `Act.Idle == Act.Move` reports D-ARG-COUNT for the
/// bare payload variant `Act.Move` on the right, `Act.Move == Act.Idle`
/// does not (union_eq.rs `member_compared` types the right side with
/// `expr`, not quietly). The two spellings of one comparison should report
/// alike (08 ▸ D-UNION-EQUALITY: "the variant side says nothing more").
/// Low: comparing two variant literals is never useful; the remedy
/// offered, `write Act.Move is .Idle`, is also not legal code (a bare
/// payload variant as a value is D-ARG-COUNT, rulings ▸ Fortieth round 8).
#[test]
fn two_variant_literals_report_alike_in_either_order() {
    let count = |cmp: &str| {
        let src = format!("{UNIONS}proc p() {{\n  if {cmp} {{ }}\n}}\n");
        of(&src, "D-ARG-COUNT").len()
    };
    assert_eq!(count("Act.Idle == Act.Move"), count("Act.Move == Act.Idle"));
}

/// `c == back`, `c: Choice`: the remedy is `write c is .Variant`, a
/// placeholder; 04 ▸ Menus, Revision 36, names exactly this misspelling
/// (`if c == back`) and its replacement `if c is .Back`. 08's row allows
/// `.Variant` "where no variant is written", and `back` does name one. Low.
#[test]
fn c_eq_back_is_told_to_write_c_is_back() {
    let src = "proc p(c: Choice) {\n  if c == back {\n  }\n}\n";
    let d = of(src, "D-UNION-EQUALITY");
    assert_eq!(d.len(), 1, "{:#?}", all(src));
    assert!(
        d[0].remedy.as_deref().unwrap_or("").contains("c is .Back"),
        "{:#?}",
        all(src)
    );
}

// ---- the corpus ---------------------------------------------------------------

/// fixtures/parse/s4/round3-battle.ldh line 33 still reads `if act == back { return
/// Action.Back }`, `act` a menu's result (a `Choice`). 04 ▸ Menus, Revision
/// 36: "this read `if c == back`, which compares a union with `==`, refused
/// since rulings ▸ Fortieth round 2 as D-UNION-EQUALITY, and names `back`, a
/// reserved word". The commit rewrote the file's other comparisons of the
/// same `act` (the G7 lines just below) but left this one, and `ldh check`
/// passes it because `await menu [...]` is typed Unknown (shown by the
/// second half: `act == .Back` on a menu's result is silent too).
#[test]
fn the_corpus_compares_no_choice_with_eq() {
    let file = include_str!("../../../../fixtures/parse/s4/round3-battle.ldh");
    assert!(
        !file.contains("act == back"),
        "round3-battle.ldh still compares a Choice with =="
    );
}

/// The probe's second half, split off and left ignored for leaf `Y4AjbJ`,
/// which types a menu's result as `Choice`.
#[test]
#[ignore]
fn a_menus_result_compared_with_eq_is_d_union_equality() {
    let src = "task t() {\n  let act = await menu [\"A\", \"B\"]\n  if act == .Back {\n  }\n}\n";
    assert_eq!(of(src, "D-UNION-EQUALITY").len(), 1, "{:#?}", all(src));
}

// ---- cost -----------------------------------------------------------------------

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// A sprite of `n` frames and an actor that names its last frame bare `n`
/// times, against the same program writing `frame = frame`:
/// `own_sprite_look` (parts.rs) scans the sprite's frame list
/// (`sprite_looks`, a `Vec`) on each bare name, so the check costs
/// uses × frames. At n = 8000 the bare version took about 4× the control
/// (547 ms against 138 ms, debug build, Apple M1); with the uses alone
/// growing (2 frames, 4000 then 8000 uses) it is linear. rulings ▸
/// Twenty-fifth round 5: "Checking time is linear in program size".
/// Low: a real sprite has tens of frames, not thousands.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_bare_frame_costs_no_scan_of_its_sprite() {
    let mk = |n: usize, bare: bool| {
        let frames: Vec<String> = (0..n).map(|i| format!("f{i}")).collect();
        let mut s = format!(
            "game G {{ target: dmg, edition: 1 }}\nsprite hero 8x8 ({})\nactor Hero 8x8 sprite hero {{\n  every frame {{\n",
            frames.join(", ")
        );
        for _ in 0..n {
            if bare {
                s.push_str(&format!("    frame = f{}\n", n - 1));
            } else {
                s.push_str("    frame = frame\n");
            }
        }
        s.push_str("  }\n}\n");
        s
    };
    let best = |src: &str| (0..3).map(|_| time(src)).min().expect("three runs");
    let (a, b) = (best(&mk(8000, false)), best(&mk(8000, true)));
    eprintln!("control {a:?} bare {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 2.0, "{a:?} then {b:?}");
}
