//! Review rv62's findings, fixed in both checkers (leaf `Qkj0AH`), beyond
//! the reviewer's probes (rv62_probes.rs): `use` per file reaching the
//! elaborator's written types, a map legend's kinds against its tileset,
//! a tile kind or frame compared with another type, a test's `sav` and
//! `screen` paths decoded, the missing-use fix's place and count, and a
//! test's seed past a `u16`.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};
use ldh_diag::Diagnostic;

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

fn today_diags(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    ldh_check::check(&parses(files))
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect()
}

/// Today's checker's errors, each `file:line CODE message | remedy`.
fn today(files: &[(&str, &str)]) -> Vec<String> {
    today_diags(files)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {} | {}",
                d.primary.file,
                d.primary.line,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Today's checker's errors, each `CODE message | remedy`.
fn today_bare(files: &[(&str, &str)]) -> Vec<String> {
    today_diags(files)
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

fn probe(files: &[(&str, &str)]) -> ProgramProbe {
    elaborated(&parses(files))
}

/// The elaborator's own errors as `CODE message | remedy`, the resolver's
/// and desugarer's as `CODE message`, its defects marked `DEFECT`.
fn core(files: &[(&str, &str)]) -> Vec<String> {
    let p = probe(files);
    p.diags
        .iter()
        .map(|d| match d.split_once(" [") {
            Some((code, rest)) => {
                let rest = rest.split_once("] ").map_or(rest, |(_, r)| r);
                format!("{code} {rest}")
            }
            None => d.clone(),
        })
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

#[track_caller]
fn clean(files: &[(&str, &str)]) {
    assert_eq!(today(files), Vec::<String>::new(), "today: {files:?}");
    assert_eq!(core(files), Vec::<String>::new(), "core: {files:?}");
}

const SOUND_USED: &str = "use std.sound\nvar k: u8 = sound.P1\n";
const SOUND_UNKNOWN: &str = "D-UNKNOWN-NAME sound is not declared \
     | add use std.sound to this file: a use reaches only its own file";

// ---- F1: the elaborator's written types see the file's own uses ----------

#[test]
fn a_module_type_without_its_use_is_refused_at_every_declaration() {
    for b in [
        "var e: sound.Env\n",
        "fn f(e: sound.Env) -> u8 { return e.level }\n",
        "fn g() -> sound.Voice { return .pulse1 }\n",
        "record R { e: sound.Env }\n",
        "actor A 8x8 { e: sound.Env }\n",
        "scene S { e: sound.Env }\n",
        "proc p() {\n  let e: sound.Env = sound.Env()\n}\n",
        "proc p(x: u8) {\n  let v = x as sound.Voice\n}\n",
    ] {
        let files = [("a.ldh", SOUND_USED), ("b.ldh", b)];
        let c = core(&files);
        // The elaborator's own carries its fix too, printed after the remedy.
        assert!(
            c.iter().any(|d| d.starts_with(SOUND_UNKNOWN)),
            "core: {c:?}\n{b}"
        );
        assert!(
            c.iter()
                .all(|d| d.starts_with("D-UNKNOWN-NAME sound is not declared")),
            "core: {c:?}\n{b}"
        );
        let t = today(&files);
        assert!(
            !t.is_empty() && t.iter().all(|d| d.contains("sound is not declared")),
            "today: {t:?}\n{b}"
        );
    }
}

#[test]
fn a_module_type_with_its_own_use_checks_in_both() {
    clean(&[
        ("a.ldh", SOUND_USED),
        (
            "b.ldh",
            "use std.sound\nfn f(e: sound.Env) -> u8 { return e.level }\nrecord R { e: sound.Env }\n",
        ),
    ]);
    clean(&[
        ("a.ldh", "use std.sound { Env }\nvar e: Env\n"),
        (
            "b.ldh",
            "use std.sound { Env }\nfn f(x: Env) -> u8 { return x.level }\n",
        ),
    ]);
}

#[test]
fn a_type_no_declaration_gives_is_unknown_not_a_defect() {
    // One file: the program's own symbols lack it too.
    for src in [
        "fn f(e: Foo) -> u8 { return 1 }\n",
        "var e: Foo\n",
        "record R { e: Foo }\n",
    ] {
        let files = [("t.ldh", src)];
        // A type's nearest names are types, the built-in `bool` among
        // them (08 Revision 1063, leaf `8nOxFM`).
        assert_eq!(
            today(&files),
            [
                "t.ldh:1 D-UNKNOWN-NAME Foo is not declared; nearest: bool | declare it, or fix the spelling"
            ],
            "{src}"
        );
        assert_eq!(
            core(&files),
            ["D-UNKNOWN-NAME Foo is not declared; nearest: bool | declare it, or fix the spelling"],
            "{src}"
        );
    }
}

// ---- F2: a legend's kinds are its map's tileset's ---------------------

const SETS: &str = "tiles forest (grass, tree)\ntiles cave (rock, mud)\n";

fn map(options: &str, legend: &str) -> String {
    format!("{SETS}map lv cell 8 ram{options} legend {{ {legend} }} \"\"\"\n.\n\"\"\"\n")
}

#[test]
fn a_legend_kind_of_another_tileset_is_unknown_in_the_maps_tileset() {
    let src = map(" tiles forest", "'.': rock");
    let files = [("t.ldh", src.as_str())];
    let want = "D-UNKNOWN-NAME forest.rock is not declared | declare it, or fix the spelling";
    assert_eq!(today_bare(&files), [want]);
    assert_eq!(core(&files), [want]);
}

#[test]
fn a_legend_kind_near_one_of_the_tilesets_names_it() {
    let src = map(" tiles forest", "'.': gras");
    let files = [("t.ldh", src.as_str())];
    let want = "D-UNKNOWN-NAME forest.gras is not declared; nearest: forest.grass \
                | declare it, or fix the spelling";
    assert_eq!(today_bare(&files), [want]);
    assert_eq!(core(&files), [want]);
}

#[test]
fn a_legend_kind_no_tileset_declares_is_unknown_in_the_maps_tileset() {
    let src = map(" tiles forest", "'.': lava");
    let files = [("t.ldh", src.as_str())];
    let want = "D-UNKNOWN-NAME forest.lava is not declared | declare it, or fix the spelling";
    assert_eq!(today_bare(&files), [want], "{src}");
    assert_eq!(core(&files), [want], "{src}");
}

#[test]
fn a_legend_without_the_option_names_its_tileset_or_none() {
    // A map whose legend's kinds no one tileset declares (none does, or two
    // do), and one in a program of no tileset, were bare maps (03 Revision
    // 122); since question 891 (b) each is refused, D-MAP-NO-TILESET.
    let none = map("", "'.': lava");
    let files = [("t.ldh", none.as_str())];
    let want = "D-MAP-NO-TILESET map lv has no known tileset: no one tileset declares every kind of its legend (lava) | write tiles NAME in the map's options, naming one of cave or forest, or declare every kind in one tileset";
    assert_eq!(today_bare(&files), [want], "{none}");
    assert_eq!(core(&files), [want], "{none}");
    let bare = "map lv cell 8 ram legend { '.': empty } \"\"\"\n.\n\"\"\"\n";
    let files = [("t.ldh", bare)];
    let want = "D-MAP-NO-TILESET map lv has no known tileset: no tileset declares empty, its legend's first kind | declare a tileset of the legend's kinds, tiles NAME (empty), and write tiles NAME in the map's options";
    assert_eq!(today_bare(&files), [want], "{bare}");
    assert_eq!(core(&files), [want], "{bare}");
}

#[test]
fn legends_of_the_maps_own_tileset_check() {
    clean(&[("t.ldh", &map(" tiles forest", "'.': grass, ',': tree"))]);
    clean(&[("t.ldh", &map("", "'.': rock, ',': mud"))]);
    // A spawn's and a point's kind is the tileset's too (a point names one
    // since rulings ▸ Eighty-third round 1, leaf c5GAGs).
    clean(&[(
        "t.ldh",
        &format!(
            "actor Hero 8x8 {{ }}\n{}",
            map(
                " tiles cave",
                "'.': rock, '@': mud spawn Hero, 'p': rock point exit_pt"
            )
        ),
    )]);
}

#[test]
fn a_legend_of_two_tilesets_kinds_without_the_option_is_refused() {
    // Was a bare map (03 Revision 122); question 891 (b) refuses it.
    let src = map("", "'.': rock, ',': grass");
    let files = [("t.ldh", src.as_str())];
    let want = "D-MAP-NO-TILESET map lv has no known tileset: no one tileset declares every kind of its legend (rock, grass) | write tiles NAME in the map's options, naming one of cave or forest, or declare every kind in one tileset";
    assert_eq!(today_bare(&files), [want], "{src}");
    assert_eq!(core(&files), [want], "{src}");
}

#[test]
fn a_tiles_option_naming_no_tileset_is_reported_once() {
    // The option's own D-UNKNOWN-NAME; its legend is not judged against
    // a tileset the map does not have.
    let src = map(" tiles forst", "'.': grass");
    let files = [("t.ldh", src.as_str())];
    assert_eq!(
        today_bare(&files),
        ["D-UNKNOWN-NAME forst is not declared; nearest: forest | declare it, or fix the spelling"]
    );
}

#[test]
fn a_legend_kind_across_files_is_judged_against_its_tileset() {
    let files = [
        ("a.ldh", SETS),
        (
            "b.ldh",
            "map lv cell 8 ram tiles forest legend { '.': rock } \"\"\"\n.\n\"\"\"\n",
        ),
    ];
    let want =
        "b.ldh:1 D-UNKNOWN-NAME forest.rock is not declared | declare it, or fix the spelling";
    assert_eq!(today(&files), [want]);
    assert_eq!(core(&files).len(), 1, "{:?}", core(&files));
}

// ---- F3: a tile kind or a frame beside another type ---------------------

#[test]
fn a_tile_kind_or_frame_compared_with_another_type_is_refused_alike() {
    let decls = "tiles forest (grass, tree)\nmap lv cell 8 ram tiles forest legend { '.': grass } \"\"\"\n.\n\"\"\"\nsprite hero 8x8 (a, b) {\n  run: [a, b] every 8\n}\n";
    for (e, want) in [
        (
            "forest.grass == 0",
            "D-TYPE-MISMATCH expected forest.Tile in operand of ==, found u8 (0) \
             | == takes no forest.Tile with u8: compare two values of one type",
        ),
        (
            "forest.grass != lv",
            "D-TYPE-MISMATCH expected forest.Tile in operand of !=, found forest.Map (lv) \
             | != takes no forest.Tile with forest.Map: compare two values of one type",
        ),
        (
            "forest.grass == hero.a",
            "D-TYPE-MISMATCH expected forest.Tile in operand of ==, found frame of hero (hero.a) \
             | == takes no forest.Tile with frame of hero: compare two values of one type",
        ),
        (
            "hero.a == 0",
            "D-TYPE-MISMATCH expected frame of hero in operand of ==, found u8 (0) \
             | == takes no frame of hero with u8: compare two values of one type",
        ),
        (
            "hero.a == hero.run",
            "D-TYPE-MISMATCH expected frame of hero in operand of ==, found animation of hero (hero.run) \
             | == takes no frame of hero with animation of hero: compare two values of one type",
        ),
        (
            "true != forest.tree",
            "D-TYPE-MISMATCH expected bool in operand of !=, found forest.Tile (forest.tree) \
             | != takes no bool with forest.Tile: compare two values of one type",
        ),
    ] {
        let src = format!("{decls}fn f() -> bool {{ return {e} }}\n");
        let files = [("t.ldh", src.as_str())];
        assert_eq!(today_bare(&files), [want], "today: {e}");
        assert_eq!(core(&files), [want], "core: {e}");
    }
}

#[test]
fn tile_kinds_and_frames_of_one_asset_still_compare() {
    let decls = "tiles forest (grass, tree)\nsprite hero 8x8 (a, b)\n";
    for e in ["forest.grass == forest.tree", "hero.a != hero.b"] {
        clean(&[(
            "t.ldh",
            &format!("{decls}fn f() -> bool {{ return {e} }}\n"),
        )]);
    }
}

// ---- F4: a test's paths are decoded --------------------------------------

#[test]
fn a_screen_path_decodes_its_escapes() {
    let t = super::core_elab_stmts::typed(
        "scene Play { }\ntest T \"t\" in Play {\n  screen \"shots\\\\a\\\".png\"\n}",
    );
    assert!(t.contains("screen \"shots\\\\a\\\".png\""), "{t}");
}

#[test]
fn a_sav_path_decodes_a_unicode_escape_and_braces() {
    let t = super::core_elab_stmts::typed(
        "test T \"t\" {\n  sav \"\\u{41}\\{b\\}.sav\"\n  power_cycle\n}",
    );
    assert!(t.contains("sav \"A{b}.sav\""), "{t}");
}

// ---- S1, S2: the missing-use fix -----------------------------------------

fn fixes(files: &[(&str, &str)]) -> Vec<(usize, String)> {
    today_diags(files)
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|f| (f.span.start, f.replacement.clone()))
        .collect()
}

#[test]
fn the_use_goes_after_the_files_last_use() {
    let b = "// head\nuse std.hw.gb.reg\n\nvar q: u8 = sound.P2\n";
    let at = "// head\nuse std.hw.gb.reg\n".len();
    assert_eq!(
        fixes(&[("a.ldh", SOUND_USED), ("b.ldh", b)]),
        [(at, "use std.sound\n".to_owned())]
    );
}

#[test]
fn the_use_goes_after_the_game_manifest_with_a_blank_line() {
    let b = "// the header\ngame G { target: dmg, edition: 1 }\n\nvar q: u8 = sound.P2\n";
    let at = "// the header\ngame G { target: dmg, edition: 1 }\n".len();
    let files = [("a.ldh", SOUND_USED), ("b.ldh", b)];
    assert_eq!(fixes(&files), [(at, "\nuse std.sound\n".to_owned())]);
}

#[test]
fn the_use_goes_after_a_header_comment_set_apart() {
    let b = "// the header\n// more\n\nvar q: u8 = sound.P2\n";
    let at = "// the header\n// more\n\n".len();
    assert_eq!(
        fixes(&[("a.ldh", SOUND_USED), ("b.ldh", b)]),
        [(at, "use std.sound\n".to_owned())]
    );
}

#[test]
fn the_use_stays_above_a_comment_on_the_first_declaration() {
    // A comment touching the first declaration is that declaration's.
    let b = "\n// the q\nvar q: u8 = sound.P2\n";
    assert_eq!(
        fixes(&[("a.ldh", SOUND_USED), ("b.ldh", b)]),
        [(1, "use std.sound\n".to_owned())]
    );
}

#[test]
fn the_use_after_a_last_line_with_no_newline_starts_one() {
    let b = "proc q() {\n  let x = sound.P2\n}\nuse std.hw.gb.reg";
    assert_eq!(
        fixes(&[("a.ldh", SOUND_USED), ("b.ldh", b)]),
        [(b.len(), "\nuse std.sound\n".to_owned())]
    );
}

#[test]
fn two_missing_uses_in_one_file_give_one_fix_each() {
    let a = "use std.sound\nuse std.hw.gb.reg\nvar k: u8 = sound.P1\n";
    let b = "proc q() {\n  reg.scx = sound.P2\n  reg.scy = sound.P1\n}\n";
    let mut f = fixes(&[("a.ldh", a), ("b.ldh", b)]);
    f.sort();
    assert_eq!(
        f,
        [
            (0, "use std.hw.gb.reg\n".to_owned()),
            (0, "use std.sound\n".to_owned())
        ]
    );
}

#[test]
fn every_naming_keeps_the_remedy() {
    let b = "proc q() {\n  let x = sound.P2\n  let y = sound.P1\n}\n";
    let t = today(&[("a.ldh", SOUND_USED), ("b.ldh", b)]);
    assert_eq!(
        t,
        [
            format!("b.ldh:2 {SOUND_UNKNOWN}"),
            format!("b.ldh:3 {SOUND_UNKNOWN}")
        ]
    );
}

// ---- S3: a test's seed is a u16 --------------------------------------------

const SEED_RANGE: &str =
    "D-LITERAL-RANGE 70000 does not fit u16 (max 65535) in seed | write a seed from 1 to 65535";

#[test]
fn a_seed_past_a_u16_is_refused_by_both() {
    let files = [("t.ldh", "test T \"t\" {\n  seed 70000\n  tick 1\n}\n")];
    assert_eq!(today(&files), [format!("t.ldh:2 {SEED_RANGE}")]);
    assert_eq!(core(&files), [SEED_RANGE]);
    let d = &today_diags(&files)[0];
    assert_eq!(d.item.as_deref(), Some("test T"));
}

#[test]
fn the_largest_seed_checks() {
    clean(&[("t.ldh", "test T \"t\" {\n  seed 65535\n  tick 1\n}\n")]);
}
