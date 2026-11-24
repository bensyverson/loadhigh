//! `rand` makes whole numbers: into a `px` or an `fx` place, or between two
//! fixed-point bounds, it is refused (04 §6 ▸ `rand`, Revision 1760), since
//! neither executor runs a fixed-point `rand`. The remedy keeps the draw in
//! an integer local and converts that.

use ldh_diag::Diagnostic;

const HEAD: &str = "game T { target: dmg, edition: 1 }
var v: px = 0
var f: fx = 0
var lo: u8 = 4
var hi: u8 = 9
var plo: px = 4
var phi: px = 9
var xs: px[2] = [0, 0]
record R { x: px, n: u8 }
fn take(p: px) -> px { return p }
rng bag seeded 7
enum Mood { calm, mad }
";

fn check(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// The diagnostics of `lines` as one scene's body.
fn scene(lines: &str) -> Vec<Diagnostic> {
    let body: String = lines.lines().map(|l| format!("  {l}\n")).collect();
    check(&format!(
        "{HEAD}scene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n"
    ))
}

fn codes(d: &[Diagnostic]) -> Vec<&str> {
    d.iter().map(|d| d.code.name()).collect()
}

fn only_mismatch(lines: &str) -> Diagnostic {
    let d = scene(lines);
    let mismatches: Vec<&Diagnostic> = d
        .iter()
        .filter(|d| d.code.name() == "D-TYPE-MISMATCH")
        .collect();
    assert_eq!(mismatches.len(), 1, "{lines}: {d:#?}");
    mismatches[0].clone()
}

#[test]
fn rand_into_a_typed_px_local_is_refused_and_teaches_the_cast() {
    let d = scene("let x: px = rand(40, 104)");
    assert_eq!(codes(&d), ["D-TYPE-MISMATCH"], "{d:#?}");
    assert_eq!(
        d[0].message,
        "expected px in local x, found u8 (rand(40, 104))"
    );
    let remedy = d[0].remedy.clone().unwrap();
    assert!(remedy.contains("let r: u8 = rand(40, 104)"), "{remedy}");
    assert!(remedy.contains("r as px"), "{remedy}");
    assert!(
        d[0].fixes.is_empty(),
        "no fix: the hoist is the user's to write"
    );
}

#[test]
fn rand_into_an_fx_local_is_refused_alike() {
    let d = only_mismatch("let x: fx = rand(1, 2)");
    assert_eq!(d.message, "expected fx in local x, found u8 (rand(1, 2))");
    assert!(d.remedy.unwrap().contains("r as fx"));
}

#[test]
fn the_bounds_decide_the_integer_type_the_remedy_names() {
    let d = only_mismatch("let x: px = rand(0, 300)");
    assert_eq!(
        d.message,
        "expected px in local x, found u16 (rand(0, 300))"
    );
    assert!(d.remedy.unwrap().contains("let r: u16 = rand(0, 300)"));
    let d = only_mismatch("let x: px = rand(-3, 3)");
    assert_eq!(d.message, "expected px in local x, found i8 (rand(-3, 3))");
}

#[test]
fn every_place_a_px_is_expected_refuses_rand() {
    for (name, lines) in [
        ("assignment", "v = rand(40, 104)"),
        ("compound assignment", "v += rand(1, 5)"),
        ("array cell", "xs[0] = rand(1, 5)"),
        ("an fx var", "f = rand(1, 5)"),
        ("operand", "v = v + rand(1, 5)"),
        ("beside a px", "let c = v * rand(1, 5)"),
        ("record field", "let r = R(x: rand(1, 5), n: 1)"),
        ("argument", "let t = take(rand(1, 5))"),
        ("array element", "let a: px[2] = [rand(1, 5), 0]"),
        ("stream", "let x: px = bag.rand(1, 5)"),
    ] {
        let d = scene(lines);
        assert!(
            d.iter()
                .any(|d| d.code.name() == "D-TYPE-MISMATCH" || d.code.name() == "D-MIXED-TYPES"),
            "{name} `{lines}`: {d:#?}"
        );
        assert!(
            d.iter().all(|d| !d.message.contains("found px")),
            "{name}: {d:#?}"
        );
    }
}

#[test]
fn a_return_of_rand_in_a_px_proc_is_refused() {
    let d = check(&format!(
        "{HEAD}proc roll() -> px {{ return rand(1, 5) }}\nscene S {{ loop {{ yield }} }}\nstart S\n"
    ));
    assert!(codes(&d).contains(&"D-TYPE-MISMATCH"), "{d:#?}");
}

#[test]
fn a_hoist_never_declares_a_px_rand() {
    // D-PROC-IN-EXPRESSION's fix writes the draw in a local; that local
    // must be an integer, or the fix would be the refusal again.
    let d = scene("let r = R(x: rand(1, 5), n: 1)");
    let hoist = d
        .iter()
        .find(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .expect("hoist");
    let text = hoist
        .fixes
        .iter()
        .map(|e| e.replacement.clone())
        .collect::<String>();
    assert!(text.contains(": u8 = rand(1, 5)"), "{text}");
    assert!(!text.contains("px"), "{text}");
}

#[test]
fn px_bounds_are_refused_at_the_bound() {
    for lines in [
        "let q = rand(plo, phi)",
        "let q = rand(0, phi)",
        "let x: px = rand(plo, phi)",
        "let x: u8 = rand(plo, phi)",
    ] {
        let d = only_mismatch(lines);
        assert!(
            d.message.starts_with("expected an integer in argument"),
            "{lines}: {}",
            d.message
        );
        assert!(d.remedy.unwrap().contains("round("), "{lines}");
    }
}

#[test]
fn what_still_checks() {
    for lines in [
        "let x: u8 = rand(40, 104)",
        "let x: u16 = rand(4, 8)",
        "let x: i8 = rand(-3, 3)",
        "let x = rand(lo, hi)",
        "let x: u8 = rand(lo, hi)",
        "let x: u8 = bag.rand(1, 5)",
        "let r: u8 = rand(40, 104)\nv = r as px",
        "let r: u8 = rand(1, 5)\nlet x: px = r as px\nlet y: fx = r as fx",
        "let r: u8 = rand(1, 5)\nv = v + (r as px)",
        "let r = rand(-1, 1)\nlet z: u8 = rand(lo, 200)",
    ] {
        let d = scene(lines);
        assert!(d.is_empty(), "{lines}: {d:#?}");
    }
}

#[test]
fn a_draw_into_a_type_an_as_converts_to_names_the_local_not_an_as_beside_the_call() {
    // `write rand(lo, hi) as Mood` was the remedy: an `as` beside a proc
    // call, which D-PROC-IN-EXPRESSION refuses.
    let d = only_mismatch("let x: Mood = rand(lo, hi)");
    assert_eq!(
        d.message,
        "expected Mood in local x, found u8 (rand(lo, hi))"
    );
    let remedy = d.remedy.unwrap();
    assert!(remedy.contains("let r: u8 = rand(lo, hi)"), "{remedy}");
    assert!(remedy.contains("r as Mood"), "{remedy}");
    assert!(d.fixes.is_empty());
}
