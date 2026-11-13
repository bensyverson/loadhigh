//! Review rv62's probes: map ==, registers, map tilesets, test statements,
//! `use` per file and write-only registers (2309f03 to c96cb74).

use ldh_check::core_lang::debug::elaborated;

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's errors, each `file:line CODE message`.
fn today(files: &[(&str, &str)]) -> Vec<String> {
    ldh_check::check(&parses(files))
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| {
            format!(
                "{}:{} {} {}",
                d.primary.file,
                d.primary.line,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

/// The elaborator's, resolver's and desugarer's errors, and its defects.
fn core(files: &[(&str, &str)]) -> Vec<String> {
    let p = elaborated(&parses(files));
    p.diags
        .iter()
        .cloned()
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

const SOUND_USED: &str = "use std.sound\nvar k: u8 = sound.P1\n";

/// F1: a written type naming a module in a file without that `use` is
/// D-UNKNOWN-NAME in today's checker and clean in the elaborator: its
/// types are resolved against the program's symbols, not the file's own
/// view (use_scope.rs reaches only the resolver).
#[test]
#[ignore = "rv62 F1: the elaborator accepts sound.Env as a type in a file without use std.sound"]
fn rv62_f1_module_type_without_use_is_refused_by_both() {
    for b in [
        "var e: sound.Env\n",
        "fn f(e: sound.Env) -> u8 { return e.level }\n",
        "record R { e: sound.Env }\n",
        "fn q(x: u8) -> sound.Voice {\n  return x as sound.Voice\n}\n",
    ] {
        let files = [("a.ldh", SOUND_USED), ("b.ldh", b)];
        let t = today(&files);
        assert!(
            !t.is_empty()
                && t.iter()
                    .all(|d| d.contains("D-UNKNOWN-NAME sound is not declared")),
            "today: {t:?}\n{b}"
        );
        let c = core(&files);
        assert!(
            c.iter()
                .any(|d| d.contains("D-UNKNOWN-NAME") && d.contains("sound is not declared")),
            "core: {c:?}\n{b}"
        );
    }
}

/// F1, the brought form: `use std.sound { Env }` in a.ldh; b.ldh's `Env`
/// as a type.
#[test]
#[ignore = "rv62 F1: the elaborator accepts a brought Env as a type in a file without its use"]
fn rv62_f1_brought_type_without_use_is_refused_by_both() {
    let files = [
        ("a.ldh", "use std.sound { Env }\nvar e: Env\n"),
        ("b.ldh", "fn f(x: Env) -> u8 { return x.level }\n"),
    ];
    assert_eq!(
        today(&files),
        ["b.ldh:1 D-UNKNOWN-NAME Env is not declared"]
    );
    let c = core(&files);
    assert!(
        c.iter()
            .any(|d| d.contains("D-UNKNOWN-NAME") && d.contains("Env is not declared")),
        "core: {c:?}"
    );
}

const SETS: &str = "tiles forest (grass, tree)\ntiles cave (rock, mud)\n";

/// F2: a map whose `tiles forest` option disagrees with its legend (`rock`
/// is cave's) is a forest.Map in both checkers and nothing refuses the
/// legend's kind, though 09 ▸ Tile-kind properties says "the checker
/// rejects a kind from another tileset in a map's legend". Before 0098448
/// the legend decided, so this map was a cave.Map.
#[test]
#[ignore = "rv62 F2: a legend kind of another tileset than the map's tiles option is accepted"]
fn rv62_f2_legend_kind_of_another_tileset_is_refused() {
    let src = format!(
        "{SETS}map lv cell 8 ram tiles forest legend {{ '.': rock }} \"\"\"\n.\n\"\"\"\nproc walk(m: forest.Map) {{ }}\nproc p() {{\n  walk(lv)\n}}\n"
    );
    let files = [("t.ldh", src.as_str())];
    assert!(!today(&files).is_empty(), "today accepts {src}");
    assert!(!core(&files).is_empty(), "core accepts {src}");
}

/// F2, the kind no tileset declares: `'.': lava` is no tile kind at all.
#[test]
#[ignore = "rv62 F2: a legend kind no tileset declares is accepted"]
fn rv62_f2_legend_kind_of_no_tileset_is_refused() {
    let src =
        format!("{SETS}map lv cell 8 ram tiles forest legend {{ '.': lava }} \"\"\"\n.\n\"\"\"\n");
    let files = [("t.ldh", src.as_str())];
    assert!(!today(&files).is_empty(), "today accepts {src}");
}

/// F3: a tile kind (or a frame) compared with a value of another type is
/// accepted by today's checker, which leaves Tile, Frame and Anim to
/// compared_operands (operator_rows.rs ▸ unequal's `elsewhere`), which
/// judges only two of one kind; the elaborator refuses each.
#[test]
#[ignore = "rv62 F3: today's checker accepts forest.grass == 0, != lv, == hero.a; the elaborator refuses"]
fn rv62_f3_tile_compared_with_another_type_agrees() {
    let map = "map lv cell 8 ram tiles forest legend { '.': grass } \"\"\"\n.\n\"\"\"\nsprite hero 8x8 (a)\n";
    let mut differ = Vec::new();
    for e in [
        "forest.grass == 0",
        "forest.grass != lv",
        "forest.grass == hero.a",
        "hero.a == 0",
    ] {
        let src = format!("tiles forest (grass, tree)\n{map}fn f() -> bool {{ return {e} }}\n");
        let files = [("t.ldh", src.as_str())];
        let (t, c) = (today(&files), core(&files));
        if t.is_empty() != c.is_empty() {
            differ.push(format!("{e}\n  today: {t:?}\n  core: {c:?}"));
        }
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// F4: `sav`'s path keeps its escapes undecoded: `"dir\\one.sav"` is the
/// path `dir\one.sav`, but token_string only trims the quotes.
#[test]
#[ignore = "rv62 F4: sav's path keeps its backslash escapes undecoded"]
fn rv62_f4_sav_path_decodes_escapes() {
    let t =
        super::core_elab_stmts::typed("test T \"t\" {\n  sav \"dir\\\\one.sav\"\n  power_cycle\n}");
    // Debug-printed, the one backslash shows as two.
    assert!(t.contains("sav \"dir\\\\one.sav\""), "{t}");
}

/// F4: a path ending in an escaped quote loses it.
#[test]
#[ignore = "rv62 F4: sav's path drops an escaped closing quote"]
fn rv62_f4_sav_path_keeps_an_escaped_quote() {
    let t = super::core_elab_stmts::typed("test T \"t\" {\n  sav \"a\\\"\"\n  power_cycle\n}");
    assert!(t.contains("sav \"a\\\"\""), "{t}");
}

/// SUSPECTED S1: the missing-use fix is inserted at byte 0, above a file's
/// leading comment and its `game` manifest, where the corpus writes its
/// `use` lines after both.
#[test]
#[ignore = "rv62 S1: the missing-use fix lands above the file's header comment and game manifest"]
fn rv62_s1_missing_use_fix_lands_after_the_header() {
    let b = "// the header\ngame G { target: dmg, edition: 1 }\n\nvar q: u8 = sound.P2\n";
    let parses = parses(&[("a.ldh", SOUND_USED), ("b.ldh", b)]);
    let d = ldh_check::check(&parses).diagnostics;
    let fix = &d[0].fixes[0];
    assert!(fix.span.start > 0, "inserted at {}", fix.span.start);
}

/// SUSPECTED S2: each naming of the missing module carries the same
/// insertion, so applying a file's fixes together writes the `use` twice.
#[test]
#[ignore = "rv62 S2: two namings of a missing module give two identical use insertions"]
fn rv62_s2_one_insertion_per_missing_use() {
    let b = "proc q() {\n  let x = sound.P2\n  let y = sound.P1\n}\n";
    let parses = parses(&[("a.ldh", SOUND_USED), ("b.ldh", b)]);
    let d = ldh_check::check(&parses).diagnostics;
    let inserts: usize = d.iter().map(|d| d.fixes.len()).sum();
    assert_eq!(inserts, 1, "{d:?}");
}

/// SUSPECTED S3: a seed past a u16 is accepted by today's checker (it
/// reads no seed) and is an elaborator defect, not a diagnostic, though
/// part 12 Revision 31 makes the seed a u16 literal.
#[test]
#[ignore = "rv62 S3: seed 70000 is accepted by today's checker"]
fn rv62_s3_seed_past_a_u16_is_refused() {
    let files = [("t.ldh", "test T \"t\" {\n  seed 70000\n  tick 1\n}\n")];
    assert!(!today(&files).is_empty());
}
