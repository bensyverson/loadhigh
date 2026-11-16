//! Review rv127's probes of commit 98ee2afe (leaf `EAPOna`): D-FN-IMPURE
//! through defaults, D-LEGEND-SPAWN-SINGLE counted per kind, and
//! D-EXCLUSIVITY judged inside defaults.

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

/// Lines 1 to 10: a scene, a counter and a proc that bumps it.
const BASE: &str = "scene S {\n  level: u8 = 1\n  loop { yield }\n}\nstart S\nvar cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\n";

/// Lines 11 to 14: a proc that writes `cnt` and returns its argument.
const TAKE: &str = "proc take(x: u8) -> u8 {\n  cnt += 1\n  return x\n}\n";

fn shown(d: &[Diagnostic]) -> Vec<String> {
    d.iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn based(decls: &str) -> Vec<String> {
    shown(&diags_files(&[("t.ldh", &format!("{BASE}{decls}"))]))
}

fn with_code<'s>(v: &'s [String], code: &str) -> Vec<&'s str> {
    let tag = format!(" {code}: ");
    v.iter()
        .filter(|s| s.contains(&tag))
        .map(String::as_str)
        .collect()
}

// ---- Exclusivity inside defaults -----------------------------------------

/// A parameter's default passing a place its callee writes: once, at the
/// default, however many calls leave it out.
#[test]
fn rv127_exclusivity_in_a_parameter_default_is_reported_once() {
    let d = based(&format!(
        "{TAKE}proc p(c: u8 = take(cnt)) {{\n  cnt = c\n}}\nproc q() {{\n  p()\n  p()\n}}\n"
    ));
    let ex = with_code(&d, "D-EXCLUSIVITY");
    assert_eq!(ex.len(), 1, "{d:?}");
    assert!(ex[0].starts_with("15:16 "), "{d:?}");
}

/// A callee that writes the place only through a default it runs itself:
/// its closed facts carry the write, so the default passing the place is
/// refused.
#[test]
fn rv127_exclusivity_through_a_callees_own_default() {
    let d = based(
        "record W { a: u8 = bump() }\nproc mk(x: u8) -> u8 {\n  let w = W()\n  return x + w.a\n}\nrecord R { b: u8 = mk(cnt) }\n",
    );
    let ex = with_code(&d, "D-EXCLUSIVITY");
    assert_eq!(ex.len(), 1, "{d:?}");
}

/// A default passing a place nothing writes stays clean (no false
/// positive from judging defaults).
#[test]
fn rv127_a_default_reading_a_place_its_callee_only_reads_is_clean() {
    let d = based(
        "proc look(x: u8) -> u8 {\n  return x + cnt\n}\nrecord R { b: u8 = look(cnt) }\nproc mk() -> u8 {\n  let r = R()\n  return r.b\n}\n",
    );
    assert_eq!(d, Vec::<String>::new());
}

// ---- D-FN-IMPURE through defaults ----------------------------------------

/// A record default that calls a fn which itself runs a proc through a
/// default: the inner fn is refused; the outer fn, which only calls an
/// impure fn through a default, is not (impure_call reads the callee's
/// writes, and a proc that writes nothing leaves none). One report is
/// enough to refuse the program; recorded so a change is seen.
#[test]
fn rv127_a_default_calling_a_fn_impure_only_by_a_nonwriting_proc() {
    let d = based(
        "proc one() -> u8 {\n  return 1\n}\nrecord Q { a: u8 = one() }\nfn mkq() -> u8 {\n  return Q().a\n}\nrecord R { b: u8 = mkq() }\nfn mk() -> R {\n  return R()\n}\n",
    );
    let fi = with_code(&d, "D-FN-IMPURE");
    assert_eq!(fi.len(), 1, "{d:?}");
    assert!(fi[0].contains("fn mkq"), "{d:?}");
}

/// Nested defaults that reach only pure fns leave the building fn pure
/// (no false D-FN-IMPURE from default_impurity's worklist).
#[test]
fn rv127_a_record_built_with_its_defaults_in_a_fn_is_pure_when_they_are() {
    let d = based(
        "fn two() -> u8 {\n  return 2\n}\nrecord Q { a: u8 = two(), b: u8 = 3 }\nrecord R { q: Q = Q(), c: u8 = Q().a }\nfn mk() -> R {\n  return R()\n}\n",
    );
    assert_eq!(d, Vec::<String>::new());
}

// ---- 871be8d3: a slipped `while var` keeps its block ----------------------

/// The parser's diagnostics for `src`, by code name and line.
fn syntax(src: &str) -> Vec<String> {
    ldh_syntax::check("t.ldh", src)
        .errors()
        .iter()
        .map(|d| format!("{}:{}", d.code.name(), d.primary.line))
        .collect()
}

#[test]
fn rv127_a_slipped_while_keeps_its_block_and_its_nested_slips() {
    let body = |cond: &str| {
        format!(
            "proc p() {{\n  var n: u8 = 0\n  while {cond} {{\n    while var y = n max 2 {{\n      n += 1\n    }}\n    if var z = n {{\n      n += 1\n    }}\n  }}\n}}\n"
        )
    };
    for cond in [
        "var x = n max 3",
        "var x max 3",
        "var (a, b) = n max 3",
        "var x = f(n, [1, 2]) max 3",
    ] {
        let d = syntax(&body(cond));
        assert_eq!(
            d,
            [
                "D-VAR-IN-CONDITION:3",
                "D-VAR-IN-CONDITION:4",
                "D-VAR-IN-CONDITION:7"
            ],
            "{cond}"
        );
    }
}

// ---- D-LEGEND-SPAWN-SINGLE ----------------------------------------------

fn map(entry: &str, rows: &str, extra: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\nmap field cell 8 ram legend {{ '.': empty, '@': {entry} }} \"\"\"\n{rows}\"\"\"\nactor Dot 8x8 {{\n  hp: u8 = 1\n  wait 99\n}}\n{extra}scene S {{\n  map field\n  wait 99\n}}\nstart S\n"
    )
}

pub(super) fn remedy_pool(kind: &str) -> String {
    let src = map("empty spawn Dot", "@.@\n...\n", "").replace("Dot", kind);
    let d = diags_files(&[("t.ldh", &src)]);
    let remedy = d
        .iter()
        .find(|d| d.code.name() == "D-LEGEND-SPAWN-SINGLE")
        .and_then(|d| d.remedy.clone())
        .unwrap_or_default();
    let start = remedy.find("pool ").expect("a pool in the remedy") + 5;
    let end = start + remedy[start..].find(':').expect("a colon after the pool");
    remedy[start..end].to_owned()
}

/// The commit says the remedy's pool name is "a real plural"; a kind
/// ending in a consonant and `y` gets `ys` (`enemys`). Cosmetic: the name
/// is still a legal one a program may declare.
#[test]
fn rv127_f2_the_remedys_plural_of_a_y_kind() {
    assert_eq!(remedy_pool("Enemy"), "enemies");
}

/// The fix's siblings: `ies` only after a consonant, `es` after a hissing
/// ending, `s` otherwise, the first letter alone lowercased.
#[test]
fn rv127_fix_the_remedys_plurals_by_ending() {
    for (kind, pool) in [
        ("Spy", "spies"),
        ("BigEnemy", "bigEnemies"),
        ("Key", "keys"),
        ("Toy", "toys"),
        ("Guy", "guys"),
        ("Y", "ys"),
        ("K2y", "k2ys"),
        ("Boss", "bosses"),
        ("Box", "boxes"),
        ("Witch", "witches"),
        ("Fish", "fishes"),
        ("Buzz", "buzzes"),
        ("Dot", "dots"),
    ] {
        assert_eq!(remedy_pool(kind), pool, "{kind}");
    }
}

/// Two maps, each with one cell of the single kind: each map is its own
/// count (a scene shows one map), so neither is reported.
#[test]
fn rv127_one_cell_on_each_of_two_maps_is_clean() {
    let src = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\nmap a cell 8 ram legend { '.': empty, '@': empty spawn Dot } \"\"\"\n@..\n...\n\"\"\"\nmap b cell 8 ram legend { '.': empty, '&': empty spawn Dot } \"\"\"\n&..\n...\n\"\"\"\nactor Dot 8x8 {\n  hp: u8 = 1\n  wait 99\n}\nscene S {\n  map a\n  wait 99\n}\nscene T {\n  map b\n  wait 99\n}\nstart S\n";
    let d = shown(&diags_files(&[("t.ldh", src)]));
    assert_eq!(with_code(&d, "D-LEGEND-SPAWN-SINGLE"), Vec::<&str>::new());
}

/// Two kinds, each on two cells through two entries: one report per
/// kind, each at its own first entry.
#[test]
fn rv127_two_kinds_each_split_over_two_entries_report_once_each() {
    let src = map(
        "empty spawn Dot, '&': empty spawn Bot, '%': empty spawn Dot, '#': empty spawn Bot",
        "@&%\n#..\n",
        "actor Bot 8x8 {\n  wait 99\n}\n",
    );
    let d = shown(&diags_files(&[("t.ldh", &src)]));
    let l = with_code(&d, "D-LEGEND-SPAWN-SINGLE");
    assert_eq!(l.len(), 2, "{d:?}");
    assert!(
        l.iter()
            .any(|s| s.contains("'@'") && s.contains("Dot on 2")),
        "{d:?}"
    );
    assert!(
        l.iter()
            .any(|s| s.contains("'&'") && s.contains("Bot on 2")),
        "{d:?}"
    );
}
