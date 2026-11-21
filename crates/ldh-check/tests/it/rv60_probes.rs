//! Review rv60's probes of 85bc6a1 (remedies through lexer tokens) and
//! 0affd34 (GameMaps, `none` into plain places, `-d`, `reg` without its
//! use). Today's checker through `ldh_check::check`, the elaborator through
//! `elaborated`. A failing probe is `#[ignore = "rv60 F<n>: …"]` (`S<n>`
//! for a suspected one).

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's errors, as `CODE :line message | remedy`.
fn today_files(files: &[(&str, &str)]) -> Vec<String> {
    ldh_check::check(&parses(files))
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn today(src: &str) -> Vec<String> {
    today_files(&[("t.ldh", src)])
}

fn elab_files(files: &[(&str, &str)]) -> ProgramProbe {
    elaborated(&parses(files))
}

/// The elaborator's errors, then the desugarer's and resolver's, then its
/// defects marked `DEFECT`.
fn core_files(files: &[(&str, &str)]) -> Vec<String> {
    let p = elab_files(files);
    p.diags
        .into_iter()
        .chain(p.earlier)
        .chain(p.defects.into_iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

fn core(src: &str) -> Vec<String> {
    core_files(&[("t.ldh", src)])
}

#[track_caller]
fn has_code(d: &[String], code: &str) {
    assert!(
        d.iter().any(|x| x.starts_with(code)),
        "wanted {code}: {d:?}"
    );
}

/// Accepted by both checkers: no error, no elaborator defect.
#[track_caller]
fn clean_files(files: &[(&str, &str)]) {
    assert_eq!(today_files(files), Vec::<String>::new(), "today: {files:?}");
    assert_eq!(core_files(files), Vec::<String>::new(), "core: {files:?}");
}

#[track_caller]
fn clean(src: &str) {
    clean_files(&[("t.ldh", src)]);
}

const TWO: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 ram tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 ram tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
";

/// `fn f(a: i8, b: i16) -> i16 { return EXPR }`.
fn mixed_fn(e: &str) -> String {
    format!("fn f(a: i8, b: i16) -> i16 {{\n  return {e}\n}}\n")
}

/// The expression a D-MIXED-TYPES remedy `… | write X` offers, from each
/// checker, with the result of putting it in place of `e`: the program's
/// parse errors and both checkers' diagnostics.
fn followed(e: &str) -> Vec<(String, String, Vec<String>)> {
    let src = mixed_fn(e);
    let mut out = Vec::new();
    for (who, d) in [("today", today(&src)), ("core", core(&src))] {
        for x in d {
            let Some((_, w)) = x.split_once(" | write ") else {
                continue;
            };
            // The elaborator's line ends with the fix, which writes the same.
            let w = w.split(" fix: ").next().unwrap_or(w);
            let fixed = mixed_fn(w);
            let p = ldh_syntax::check("t.ldh", &fixed);
            let after = if p.errors().is_empty() {
                let mut v = today(&fixed);
                v.extend(core(&fixed));
                v
            } else {
                vec![format!("PARSE {:?}", p.errors()[0].message)]
            };
            out.push((who.to_owned(), w.to_owned(), after));
        }
    }
    out
}

/// Each remedy, followed literally, gives a program both checkers accept.
#[track_caller]
fn remedy_holds(e: &str) {
    let f = followed(e);
    assert!(!f.is_empty(), "no remedy for {e}");
    for (who, w, after) in f {
        assert!(
            after.is_empty(),
            "{who}'s remedy for `{e}` is `{w}`: {after:?}"
        );
    }
}

/// What held: casts under a minus, in parentheses, across a line break
/// after an operator, and a folded cast, followed literally, check.
#[test]
fn rv60_ok_remedies_hold() {
    for e in [
        "-a + b",
        "-(-a) + b",
        "((a)) + b",
        "(1 as i8) + b",
        "(a +\n a) - b",
        "(-a - (a)) + b",
        "b + -(a)",
        "b + (-a)",
        "b + (a+%a)",
        "b + ((a) + (1 as i8))",
        "b + (a as i8 + 1)",
    ] {
        remedy_holds(e);
    }
}

/// Two tilesets and a map of each, alone in one file.
const SETS_AND_MAPS: &str = TWO;
const SETS: &str = "tiles forest (grass, tree)\ntiles cave (rock, mud)\n";

/// F1: a tileset's kind written in a file other than the tileset's, into
/// a map of another tileset. tiles.rs reads a tileset's kinds only in the
/// file that declares it, so `forest.grass` in b.ldh is Unknown to today's
/// checker and the call checks clean; the elaborator, which reads every
/// file's kinds (asset_members.rs ▸ with_assets), refuses it.
#[test]
fn rv60_kind_from_another_file_into_the_wrong_map_is_refused_today() {
    for use_site in [
        "proc p() {\n  settile(level2, 0, 0, forest.grass)\n}\n",
        "proc p() {\n  if tile_at(level2, 0, 0) == forest.grass { }\n}\n",
        "var k: cave.Tile = cave.rock\nproc p() {\n  k = forest.grass\n}\n",
    ] {
        let files = [("a.ldh", SETS_AND_MAPS), ("b.ldh", use_site)];
        has_code(&core_files(&files), "D-TYPE-MISMATCH");
        has_code(&today_files(&files), "D-TYPE-MISMATCH");
    }
}

/// F2: a map declared in a file other than its tileset's. TileIndex reads
/// a map's tileset from its own file's tilesets, so today's checker types
/// it Unknown (several tilesets) and accepts any kind; the elaborator
/// types it a bare `map` and refuses even the right kind, as a defect
/// ("a bare map reaching tile_at or settile"). With `tiles cave` written
/// on the map the tileset is named outright, and still neither types it.
#[test]
fn rv60_map_in_another_file_than_its_tileset() {
    let explicit = "map lvb cell 8 ram tiles cave legend { '.': rock } \"\"\"\n.\n\"\"\"\n";
    let inferred = "map lvb cell 8 ram legend { '.': rock } \"\"\"\n.\n\"\"\"\n";
    let mut failures = Vec::new();
    // The right map, kind and handle type: the elaborator refuses each,
    // `p(lvb)` as D-TYPE-MISMATCH `expected cave.Map …, found map (lvb)`.
    for map in [explicit, inferred] {
        for body in [
            "proc p() {\n  settile(lvb, 0, 0, cave.rock)\n}\n",
            "proc p(m: cave.Map) { }\nproc q() {\n  p(lvb)\n}\n",
        ] {
            let a = format!("{SETS}{body}");
            let files = [("a.ldh", a.as_str()), ("b.ldh", map)];
            let (t, c) = (today_files(&files), core_files(&files));
            if !t.is_empty() || !c.is_empty() {
                failures.push(format!(
                    "right refused: {files:?}\n today {t:?}\n core {c:?}"
                ));
            }
        }
    }
    // The wrong kind, written beside the tileset: today's checker accepts
    // it for the map whose tileset its legend names.
    for map in [explicit, inferred] {
        let a = format!("{SETS}proc p() {{\n  settile(lvb, 0, 0, forest.grass)\n}}\n");
        let files = [("a.ldh", a.as_str()), ("b.ldh", map)];
        let (t, c) = (today_files(&files), core_files(&files));
        if !t.iter().any(|x| x.starts_with("D-TYPE-MISMATCH"))
            || !c.iter().any(|x| x.starts_with("D-TYPE-MISMATCH"))
        {
            failures.push(format!(
                "wrong accepted: {files:?}\n today {t:?}\n core {c:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// F2, the cause, in one file: a map's `tiles NAME` option was never read.
/// tiles.rs ▸ TileIndex::build looked for the word `tiles` in
/// `item.item_words()`, the item's own tokens, but the parser puts each
/// option in a `MapOpt` node of its own (ldh-syntax parser/assets.rs), so
/// only legend inference typed a map. (This said `tiles` is a keyword that
/// `words()` drops; it lexes as an `Ident`, and the node was the cause.)
/// Where two tilesets share the legend's kinds, `map … tiles cave` was
/// Unknown to today's checker (a cave map passed as a `forest.Map`) and a
/// bare `map` to the elaborator.
#[test]
fn rv60_explicit_tiles_option_types_the_map() {
    let sets = "tiles forest (grass, rock)\ntiles cave (rock, grass)\nmap lvx cell 8 ram tiles cave legend { '.': rock } \"\"\"\n.\n\"\"\"\n";
    let wrong = format!("{sets}proc p(m: forest.Map) {{ }}\nproc q() {{\n  p(lvx)\n}}\n");
    has_code(&today(&wrong), "D-TYPE-MISMATCH");
    has_code(&core(&wrong), "D-TYPE-MISMATCH");
    clean(&format!(
        "{sets}proc p(m: cave.Map) {{ }}\nproc q() {{\n  p(lvx)\n  settile(lvx, 0, 0, cave.rock)\n}}\n"
    ));
}

/// F5, one file: a map whose legend's kinds two tilesets both declare has
/// no known tileset. Today's checker typed it Unknown (map_types.rs ▸
/// map_name_ty) and accepted `tile_at` on it; the elaborator typed it a
/// bare `map` (tile_calls.rs ▸ map_named falls back to map_handle(None))
/// and refused it as a defect. Both now read it as a bare `map` (03 ▸
/// Asset handles, Revision 122): `tile_at` on it is today's checker's
/// D-TILE-AT-TILESETS, which the elaborator leaves to it with no defect,
/// and it goes into no `T.Map` place. The two checkers' lines are printed
/// differently, so their codes are compared.
#[test]
fn rv60_map_of_no_known_tileset_agrees() {
    let codes = |d: Vec<String>| -> Vec<String> {
        d.iter()
            .map(|x| x.split_whitespace().next().unwrap_or("").to_owned())
            .collect()
    };
    let sets = "tiles forest (grass, rock)\ntiles cave (rock, grass)\nmap lvx cell 8 ram legend { '.': rock } \"\"\"\n.\n\"\"\"\n";
    let at = format!("{sets}proc p() {{\n  let k = tile_at(lvx, 0, 0)\n}}\n");
    // Question 891 (b): the map itself is refused as well (D-MAP-NO-TILESET).
    assert_eq!(
        codes(today(&at)),
        ["D-MAP-NO-TILESET", "D-TILE-AT-TILESETS"],
        "{at}"
    );
    assert_eq!(codes(core(&at)), ["D-MAP-NO-TILESET"], "{at}");
    let into = format!("{sets}proc q(m: cave.Map) {{ }}\nproc p() {{\n  q(lvx)\n}}\n");
    assert_eq!(
        codes(today(&into)),
        ["D-MAP-NO-TILESET", "D-TYPE-MISMATCH"],
        "{into}"
    );
    assert_eq!(
        codes(core(&into)),
        ["D-MAP-NO-TILESET", "D-TYPE-MISMATCH"],
        "{into}"
    );
    // A scene's `map LET[i]` whose `let` is no array of maps is refused
    // at the setting: the elaborator's D-TYPE-MISMATCH, the checker's
    // since the cut-over (leaf kVipam), where today's walk read the map as
    // any tileset's and gave D-TILE-AT-TILESETS at `tile_at`.
    let scene = format!(
        "{sets}let XS = [1, 2]\nscene S {{\n  map XS[0]\n  every frame {{\n    let k = tile_at(map, 0, 0)\n  }}\n}}\n"
    );
    let t = today(&scene);
    assert!(
        t.iter()
            .any(|d| d.starts_with("D-TYPE-MISMATCH :8 expected map in setting map")),
        "{scene}: today {t:?}"
    );
    let c = core(&scene);
    assert!(!c.iter().any(|x| x.starts_with("DEFECT")), "{scene}: {c:?}");
}

/// F3: `none` as a compound assignment's operand. `x += none` never
/// reached check_mismatch in today's checker, so it checked clean; both
/// checkers refuse it now (mismatch.rs ▸ compound_none; rv60_fixes.rs
/// holds the words), and the elaborator's `p += none` is a mismatch, no
/// longer D-ANNOTATION-NEEDED.
#[test]
fn rv60_compound_none_is_refused_today() {
    for (decl, stmt) in [
        ("var x: u8 = 0", "x += none"),
        ("var x: u8 = 0", "x |= none"),
        ("var x: u8 = 0", "x +%= none"),
        ("var p: v2 = (0, 0)", "p += none"),
    ] {
        let src = format!("{decl}\nproc q() {{\n  {stmt}\n}}\n");
        has_code(&core(&src), "D-TYPE-MISMATCH");
        has_code(&today(&src), "D-");
    }
}

/// What held: `none` into a plain place is refused in the same words by
/// both checkers through a record argument, a field default, an array
/// element, a vector component, a return, an argument, a local, a global,
/// a parameter default, an `if` value, a Dir, a bool, an element, a field
/// and a component store; and accepted into every optional place.
#[test]
fn rv60_ok_none_places() {
    let act = "actor A 8x8 {\n  hp: u8 = 1\n}\n";
    for src in [
        "record R { x: u8 }\nproc p() {\n  let r = R(x: none)\n}\n".to_owned(),
        "actor B 8x8 {\n  x: u8 = none\n}\n".to_owned(),
        "var a: u8[2] = [1, none]\n".to_owned(),
        "var p: v2 = (none, 0)\n".to_owned(),
        "fn f() -> u8 {\n  return none\n}\n".to_owned(),
        "proc q(x: u8) { }\nproc p() {\n  q(none)\n}\n".to_owned(),
        "proc p() {\n  let y: u8 = none\n}\n".to_owned(),
        "var x: u8 = none\n".to_owned(),
        "proc p(x: u8 = none) { }\n".to_owned(),
        "var x: u8 = 0\nproc p(c: bool) {\n  x = if c { none } else { 1 }\n}\n".to_owned(),
        "var d: Dir = .up\nproc p() {\n  d = none\n}\n".to_owned(),
        "var a: u8[2] = [1, 2]\nproc p() {\n  a[0] = none\n}\n".to_owned(),
        "record R { x: u8 }\nvar r: R = R(x: 1)\nproc p() {\n  r.x = none\n}\n".to_owned(),
        "var p: v2 = (0, 0)\nproc q() {\n  p.x = none\n}\n".to_owned(),
    ] {
        let t = today(&src);
        let c = core(&src);
        assert_eq!(t.len(), 1, "{t:?}\n{src}");
        assert_eq!(c.len(), 1, "{c:?}\n{src}");
        assert!(t[0].contains("found none (none)"), "{t:?}");
        let tm = t[0].split_once(' ').unwrap().1.split_once(' ').unwrap().1;
        assert!(c[0].ends_with(tm), "{c:?} vs {t:?}");
    }
    for src in [
        format!("{act}record R {{ a: A? }}\nproc p() {{\n  let r = R(a: none)\n}}\n"),
        format!("{act}var o: A? = none\nproc p() {{\n  o = none\n}}\n"),
        "var d: Dir? = none\nproc p() {\n  d = none\n}\n".to_owned(),
        format!("{act}var arr: A?[2] = [none, none]\nproc p() {{\n  arr[1] = none\n}}\n"),
        format!("{act}fn f() -> A? {{\n  return none\n}}\n"),
        format!("{act}proc q(x: A?) {{ }}\nproc p() {{\n  q(none)\n}}\n"),
        format!("{act}proc q(x: A? = none) {{ }}\n"),
        format!(
            "{act}var o: A? = none\nproc p(c: bool, h: A) {{\n  o = if c {{ none }} else {{ h }}\n}}\n"
        ),
        format!("{act}actor B 8x8 {{\n  t: A? = none\n}}\nproc p(b: B) {{\n  b.t = none\n}}\n"),
        "var d: Dir? = none\nproc p(c: bool) {\n  d = if c { none } else { .up }\n}\n".to_owned(),
    ] {
        clean(&src);
    }
}

/// F4: a used module's name read as a value. After `use std.hw.gb.reg`,
/// today's checker accepted `k = reg` into a `u8` (and `q(reg)`, and the
/// same of `sound`), and the elaborator recorded a defect ("not yet
/// elaborated: the name reg"); both refuse it now as D-TYPE-AS-VALUE
/// (std_modules.rs ▸ module_as_value; rv60_fixes.rs holds the words).
#[test]
fn rv60_module_name_as_a_value_is_refused() {
    for src in [
        "use std.hw.gb.reg\nvar k: u8 = 0\nproc p() {\n  k = reg\n}\n",
        "use std.hw.gb.reg\nproc q(x: u8) { }\nproc p() {\n  q(reg)\n}\n",
        "use std.hw.gb.reg\nproc p() {\n  let r = reg\n}\n",
        "use std.sound\nvar k: u8 = 0\nproc p() {\n  k = sound\n}\n",
    ] {
        let t = today(src);
        let c = core(src);
        assert!(!t.is_empty(), "today accepts:\n{src}");
        assert!(
            c.iter().any(|x| x.starts_with("D-")),
            "elaborator: {c:?}\n{src}"
        );
    }
}

/// What held: a vector compound's remedy, where it writes a statement,
/// gives one both checkers accept, and both checkers word it alike.
#[test]
fn rv60_ok_vector_compound_remedies() {
    let decls = "var vel: vel2 = (0, 0)\nvar pos: v2 = (0, 0)\n";
    let wrap = |s: &str| format!("{decls}proc t(p: px, f: fx) {{\n  {s}\n}}\n");
    let mut seen = 0;
    for stmt in [
        "vel += vel * p",
        "vel += p * vel",
        "vel -= vel * p",
        "vel += (vel * p)",
        "vel += vel *% p",
        "vel += pos",
        "vel -= pos",
    ] {
        let src = wrap(stmt);
        let (t, c) = (today(&src), core(&src));
        let tr: Vec<_> = t.iter().map(|x| x.rsplit(" | ").next().unwrap()).collect();
        let cr: Vec<_> = c.iter().map(|x| x.rsplit(" | ").next().unwrap()).collect();
        assert_eq!(tr, cr, "{stmt}");
        for r in tr {
            let Some(w) = r.strip_prefix("write ") else {
                continue;
            };
            let w = w.trim_end_matches(" (interpreter-checked)");
            let fixed = wrap(w);
            assert!(
                today(&fixed).is_empty() && core(&fixed).is_empty(),
                "{stmt} -> {w}"
            );
            seen += 1;
        }
    }
    assert!(seen > 0);
}

/// What held: `reg` without its use is D-UNKNOWN-NAME in both checkers,
/// read, written, compound, inout, compared and qualified; with it, a
/// register is a `u8` place; a program's own `var reg` needs no use; and
/// `-d` is a `v2` in both checkers (refused into a `Dir`, a `u8` and a
/// `vel2`, accepted into a `v2` scaled, parenthesized and compound).
#[test]
fn rv60_ok_reg_and_minus_dir() {
    for src in [
        "proc p() {\n  let x: u8 = reg.ly\n}\n",
        "proc bump(inout x: u8) {\n  x += 1\n}\nproc p() {\n  bump(&reg.scx)\n}\n",
        "proc p() {\n  let r = reg\n}\n",
        "proc p() {\n  if reg.ly == 0 { }\n}\n",
        "proc p() {\n  reg.scx += 1\n}\n",
    ] {
        has_code(&today(src), "D-UNKNOWN-NAME");
        has_code(&core(src), "D-UNKNOWN-NAME");
    }
    let q = "proc p() {\n  std.hw.gb.reg.scx = 1\n}\n";
    has_code(&today(q), "D-UNKNOWN-NAME");
    clean("var reg: u8 = 0\nproc p() {\n  reg = 1\n}\n");
    clean("use std.hw.gb.reg\nproc p() {\n  reg.lyc += 1\n  reg.scx = reg.scy\n}\n");
    clean(
        "var facing: Dir = .up\nvar pos: v2 = (0, 0)\nproc p() {\n  pos = -facing * 2\n  pos = -(facing)\n  pos += -facing\n}\n",
    );
    for (decl, stmt, want) in [
        ("var e: Dir = .up", "e = -facing", "found v2 (-facing)"),
        ("var n: u8 = 0", "n = -facing", "found v2 (-facing)"),
        ("var v: vel2 = (0, 0)", "v = -facing", "found v2 (-facing)"),
    ] {
        let src = format!("var facing: Dir = .up\n{decl}\nproc p() {{\n  {stmt}\n}}\n");
        let (t, c) = (today(&src), core(&src));
        assert!(t.len() == 1 && t[0].contains(want), "{t:?}");
        assert!(c.len() == 1 && c[0].contains(want), "{c:?}");
    }
}

/// What held: across files, a map, a local holding one, an `if` of one
/// tileset's maps, a `let` array's element, a scene's map (named or a
/// `let` array's element) and a record field all carry their tileset
/// into a parameter of another, and are refused in both checkers; a
/// `let` array of two tilesets reaching `tile_at` is D-TILE-AT-TILESETS.
#[test]
fn rv60_ok_cross_file_handles() {
    let a = format!(
        "{TWO}let LEVELS = [level1, level2]\nlet FOR = [level1, level1]\nscene Lv {{\n  map level1\n}}\nscene St {{\n  stage: u8 = 0\n  map FOR[stage]\n}}\nrecord R {{ m: cave.Map }}\n"
    );
    for b in [
        "proc q(m: cave.Map) { }\nproc p() {\n  q(level1)\n}\n",
        "proc q(m: cave.Map) { }\nproc p() {\n  let m = level1\n  q(m)\n}\n",
        "proc q(m: cave.Map) { }\nproc p(c: bool) {\n  q(if c { level1 } else { level1 })\n}\n",
        "proc q(m: cave.Map) { }\nproc p(i: u8) {\n  q(FOR[i])\n}\n",
        "proc q(m: cave.Map) { }\nproc p() {\n  q(Lv.map)\n}\n",
        "proc q(m: cave.Map) { }\nproc p() {\n  q(St.map)\n}\n",
        "proc p() {\n  let r = R(m: level1)\n}\n",
        "var ms: cave.Map[2] = FOR\n",
    ] {
        let files = [("a.ldh", a.as_str()), ("b.ldh", b)];
        has_code(&today_files(&files), "D-TYPE-MISMATCH");
        has_code(&core_files(&files), "D-TYPE-MISMATCH");
    }
    let files = [
        ("a.ldh", a.as_str()),
        (
            "b.ldh",
            "proc p(i: u8) {\n  let k = tile_at(LEVELS[i], 0, 0)\n}\n",
        ),
    ];
    has_code(&today_files(&files), "D-TILE-AT-TILESETS");
    clean_files(&[
        ("a.ldh", a.as_str()),
        (
            "b.ldh",
            "proc q(m: forest.Map) { }\nproc p(i: u8) {\n  q(FOR[i])\n  q(Lv.map)\n  q(St.map)\n  let k = props_at(LEVELS[i], 0, 0)\n}\nscene Q {\n  map level2\n  every frame {\n    let k = tile_at(map, 0, 0)\n    settile(map, 0, 0, k)\n  }\n}\n",
        ),
    ]);
}
