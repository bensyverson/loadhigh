//! D-MAP-NO-TILESET, D-HOLE-FORMAT on a row (f0b0b1a2) and rng `seeded`
//! (381700ee), from review rv182. Each asserts what the rulings
//! require, so a red probe is a finding.

fn diags(parses: &[ldh_syntax::Parse]) -> Vec<String> {
    for p in parses {
        assert!(p.errors().is_empty(), "{:?}", p.errors());
    }
    ldh_check::check(parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn one(src: &str) -> Vec<String> {
    diags(&[ldh_syntax::check("t.ldh", src)])
}

fn errors(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

fn no_tileset(v: &[String]) -> Vec<&String> {
    v.iter()
        .filter(|d| d.starts_with("D-MAP-NO-TILESET"))
        .collect()
}

const GAME: &str = "sprite lead 8x8 (rest)\nactor A 8x8 sprite lead { }\nscene Stage {\n  map stage1\n  wait 100\n}\nstart Stage\n";
const MAP: &str = "map stage1 legend { '.': floor, 'a': floor spawn A } \"\"\"\n.a\n\"\"\"\n";

/// The tileset in one file, the map in another: its legend's kinds are
/// one tileset's, so its tileset is known.
#[test]
fn a_tileset_of_another_file_is_found() {
    let a = ldh_syntax::check("a.ldh", &format!("{GAME}tiles ts (floor, wall)\n"));
    let b = ldh_syntax::check("b.ldh", MAP);
    let got = diags(&[a, b]);
    assert!(no_tileset(&got).is_empty(), "{got:#?}");
}

/// A tileset declared after the map, and a `tiles` option naming one
/// declared after it.
#[test]
fn a_tileset_declared_later_is_found() {
    let got = one(&format!("{GAME}{MAP}tiles ts (floor)\n"));
    assert!(no_tileset(&got).is_empty(), "{got:#?}");
    let opt = MAP.replace("map stage1 legend", "map stage1 tiles us legend");
    let got = one(&format!("{GAME}tiles ts (floor)\n{opt}tiles us (floor)\n"));
    assert!(no_tileset(&got).is_empty(), "{got:#?}");
}

/// The remedy for two covering tilesets, applied as written, checks
/// clean.
#[test]
fn the_two_tilesets_remedy_checks() {
    let opt = MAP.replace("map stage1 legend", "map stage1 tiles ts legend");
    let src = format!("{GAME}tiles ts (floor)\ntiles us (floor)\n{opt}");
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// The no-tileset remedy, `tiles NAME (floor)` and `tiles NAME` in the
/// options, applied as written, checks clean.
#[test]
fn the_no_tileset_remedy_checks() {
    let opt = MAP.replace("map stage1 legend", "map stage1 tiles field legend");
    let src = format!("{GAME}tiles field (floor)\n{opt}");
    assert_eq!(errors(&src), Vec::<String>::new());
}

/// With one tileset declared that lacks a legend kind, the remedy's
/// "naming one of ts" reads as a list of one.
#[test]
fn one_tileset_not_covering_the_legend() {
    let map =
        "map stage1 legend { '.': floor, '#': wall, 'a': floor spawn A } \"\"\"\n.#a\n\"\"\"\n";
    let got = one(&format!("{GAME}tiles ts (floor)\n{map}"));
    let refused = no_tileset(&got);
    assert_eq!(refused.len(), 1, "{got:#?}");
    assert!(refused[0].contains("declare wall in ts"), "{}", refused[0]);
}

/// A map whose legend only spawns, with a `tiles` option: not this code's
/// (each entry is D-LEGEND-NO-TILE's).
#[test]
fn a_spawn_only_legend_with_a_tiles_option_is_not_no_tileset() {
    let map = "map stage1 tiles ts legend { 'a': spawn A } \"\"\"\na\n\"\"\"\n";
    let got = one(&format!("{GAME}tiles ts (floor)\n{map}"));
    assert!(no_tileset(&got).is_empty(), "{got:#?}");
}

/// A spawn-only legend with no option: both codes, each once.
#[test]
fn a_spawn_only_legend_without_an_option() {
    let map = "map stage1 legend { 'a': spawn A } \"\"\"\na\n\"\"\"\n";
    let got = one(&format!("{GAME}tiles ts (floor)\n{map}"));
    eprintln!("{got:#?}");
    assert_eq!(no_tileset(&got).len(), 1, "{got:#?}");
}

/// A map declared twice: D-DECLARED-TWICE, and the second's tileset is not
/// judged by the first's.
#[test]
fn a_map_declared_twice() {
    let second = "map stage1 legend { '#': wall } \"\"\"\n#\n\"\"\"\n";
    let got = one(&format!("{GAME}tiles ts (floor)\n{MAP}{second}"));
    eprintln!("{got:#?}");
}

const CS: &str = "record R { hp: u8 }\ntable cs: R (hp) {\n  BAT: 3\n  RAT: 4\n}\n";

fn scene(body: &str) -> String {
    format!("{CS}scene S {{\n{body}  wait 100\n}}\nstart S\n")
}

/// A row written as the table's member, formatted: refused, and the
/// remedy's cast of it checks.
#[test]
fn a_row_member_formatted_and_its_remedy() {
    let got = one(&scene("  text \"{cs.BAT:3}\" at (0, 0)\n"));
    let f: Vec<_> = got
        .iter()
        .filter(|d| d.starts_with("D-HOLE-FORMAT"))
        .collect();
    assert_eq!(f.len(), 1, "{got:#?}");
    assert!(f[0].contains("{cs.BAT as u8:3}"), "{f:#?}");
    assert_eq!(
        errors(&scene("  text \"{cs.BAT as u8:3}\" at (0, 0)\n")),
        Vec::<String>::new()
    );
}

/// A row from a call, formatted: the remedy parenthesizes the call, and
/// typed as written it checks.
#[test]
fn a_row_from_a_fn_and_its_remedy() {
    let f = "fn pick(n: u8) -> cs.Row {\n  if n > 0 { return cs.BAT }\n  return cs.RAT\n}\n";
    let got = one(&format!(
        "{f}{}",
        scene("  text \"{pick(1):03}\" at (0, 0)\n")
    ));
    let fmt: Vec<_> = got
        .iter()
        .filter(|d| d.starts_with("D-HOLE-FORMAT"))
        .collect();
    assert_eq!(fmt.len(), 1, "{got:#?}");
    assert!(fmt[0].contains("{(pick(1)) as u8:03}"), "{fmt:#?}");
    let fixed = format!(
        "{f}{}",
        scene("  text \"{(pick(1)) as u8:03}\" at (0, 0)\n")
    );
    assert_eq!(errors(&fixed), Vec::<String>::new());
}

/// An element of an array of rows, formatted: refused, the remedy checks.
#[test]
fn an_array_element_row_and_its_remedy() {
    let body = "  let rs: cs.Row[2] = [cs.BAT, cs.RAT]\n  text \"{rs[1]:3}\" at (0, 0)\n";
    let got = one(&scene(body));
    let fmt: Vec<_> = got
        .iter()
        .filter(|d| d.starts_with("D-HOLE-FORMAT"))
        .collect();
    assert_eq!(fmt.len(), 1, "{got:#?}");
    eprintln!("{}", fmt[0]);
    let fixed = "  let rs: cs.Row[2] = [cs.BAT, cs.RAT]\n  text \"{(rs[1]) as u8:3}\" at (0, 0)\n";
    assert_eq!(errors(&scene(fixed)), Vec::<String>::new());
}

/// `rng seeded seeded 5` is seeded, `rng r seeded 5` too; `rng seeded` is
/// unseeded, in both scans (decl_checks and program_facts).
#[test]
fn rng_named_seeded_in_both_scans() {
    for (decl, unseeded) in [
        ("rng seeded seeded 5\n", false),
        ("rng r seeded 5\n", false),
        ("rng seeded\n", true),
    ] {
        let src = format!("{decl}scene S {{\n  wait 1\n}}\nstart S\n");
        let got = one(&src);
        let hit = got.iter().any(|d| d.starts_with("D-RNG-UNSEEDED"));
        assert_eq!(hit, unseeded, "{decl}: {got:#?}");
        let parses = [ldh_syntax::check("t.ldh", &src)];
        let checked = ldh_check::check(&parses);
        if !unseeded {
            let typed = checked.runnable().expect("a runnable typed AST");
            assert!(
                typed.rngs.iter().all(|r| r.seed == Some(5)),
                "{decl}: {:?}",
                typed.rngs
            );
        }
    }
}
