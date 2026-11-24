//! std.shmup, embedded (leaf 1Kvtb8): 05-kernel-shmup ▸ The kernel's
//! members are typed, so a game that calls them checks and yields a typed
//! AST, and a wrong call to one is refused.

const SPIKE: &str = include_str!("../../../../fixtures/parse/s4/shmup.ldh");
const EXAMPLE: &str = include_str!("../../../../fixtures/parse/design/05-kernel-shmup.L22.ldh");

const HEAD: &str = "game T { target: dmg, edition: 1 }
use std.shmup { Projectile }
actor Shot: Projectile 8x8 { vel: vel2 = (0, 0) }
actor Rock 8x8 { hp: u8 = 1 }
pool shots: Shot[4] recycle
pool rocks: Rock[2]
";

/// `src`'s diagnostics as `(code, line, message)`, and whether it yields
/// a typed AST.
fn checked(src: &str) -> (Vec<(String, u32, String)>, bool) {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let c = ldh_check::check(&parses);
    let found = c
        .diagnostics
        .iter()
        .filter(|d| d.code.name() != "W-TEXT-NO-FONT")
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
        .collect();
    (found, c.runnable().is_some())
}

fn diags(src: &str) -> Vec<(String, u32, String)> {
    checked(src).0
}

/// [`HEAD`] and a scene whose body is `body`.
fn game(body: &str) -> String {
    format!("{HEAD}scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n")
}

fn has(got: &[(String, u32, String)], code: &str, line: u32, text: &str) {
    assert!(
        got.iter()
            .any(|(c, l, m)| c == code && *l == line && m.contains(text)),
        "want {code} at :{line} naming {text:?}, got {got:#?}"
    );
}

#[test]
fn the_s4_shmup_is_refused_only_for_its_undefined_oam_observer() {
    // Test H6's `oam.drawn_within` (spike s4's gap G42) is refused until a
    // drawn-object observable is designed (rulings ▸ Eightieth round 1); without those two lines the
    // whole game checks and types.
    assert!(SPIKE.contains("use std.shmup\n"));
    let (found, typed) = checked(SPIKE);
    let codes: Vec<(&str, u32)> = found.iter().map(|(c, l, _)| (c.as_str(), *l)).collect();
    assert_eq!(codes, [("D-UNKNOWN-NAME", 359), ("D-UNKNOWN-NAME", 361)]);
    assert!(!typed, "oam.drawn_within typed");
    let observer = "  expect all(ebullets, oam.drawn_within(it, 2))";
    assert_eq!(SPIKE.matches(observer).count(), 2);
    let (found, typed) = checked(&SPIKE.replace(observer, ""));
    assert_eq!(found, []);
    assert!(typed, "not runnable");
}

#[test]
fn the_parts_example_game_types_once_its_excerpt_declares_what_it_leaves_out() {
    // 05-kernel-shmup ▸ What it looks like in a game is an excerpt: no
    // `shoot_sfx`, `darts` or `sky`. With those declared, its `use
    // std.shmup { Projectile }`, `shmup.Gun` table, `&ward` and patterns
    // check and type.
    let rest = "sfx shoot_sfx\nactor Dart 16x16 { }\npool darts: Dart[5]\ntiles stars (space)\nmap sky cell 8 legend { '.': space } \"\"\"\n....\n\"\"\"\nstart Stage\n";
    let (found, typed) = checked(&format!("{EXAMPLE}{rest}"));
    assert_eq!(found, []);
    assert!(typed, "not runnable");
}

#[test]
fn a_game_calling_the_kernels_steps_is_clean_and_typed() {
    let src = game(
        "  shmup.aimed(shots, (8, 8), (80, 80), 1.5)\n  shmup.advance(shots)\n  let n = shmup.fan(shots, (8, 8), 192, 3, 10, 2)\n  if n > 0 { shmup.orbit(rocks, (40, 40), 16, 0) }\n  await shmup.stream(rocks, (24, -16), (24, 0), 2, 20)",
    );
    let (found, typed) = checked(&src);
    assert_eq!(found, []);
    assert!(typed, "not runnable");
}

#[test]
fn a_kernel_step_given_an_argument_of_the_wrong_type_is_refused() {
    let got = diags(&game("  shmup.aimed(shots, true, (80, 80), 1.5)"));
    has(&got, "D-TYPE-MISMATCH", 8, "argument from of shmup.aimed");
}

#[test]
fn a_pool_whose_kind_is_no_projectile_is_refused_by_advance() {
    // Rock does not conform to Projectile (03 ▸ Pool parameters).
    let got = diags(&game("  shmup.advance(rocks)"));
    has(&got, "D-TYPE-MISMATCH", 8, "argument into of shmup.advance");
}

#[test]
fn a_kernel_record_read_through_its_type_is_typed() {
    let got = diags(&game("  let s: bool = shmup.Shield()"));
    has(&got, "D-TYPE-MISMATCH", 8, "shmup.Shield");
}

#[test]
fn a_member_std_shmup_does_not_declare_is_unknown() {
    let got = diags(&game("  shmup.coast(shots)"));
    has(&got, "D-UNKNOWN-NAME", 8, "coast");
}
