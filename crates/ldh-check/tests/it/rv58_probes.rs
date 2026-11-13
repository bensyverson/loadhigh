//! Review rv58's probes of 4b13fff (typed map handles), 7795b03 (the
//! Sixty-seventh round's std rulings) and 08a496f (a compound store's
//! code). Today's checker through `ldh_check::check`, the elaborator through
//! `elaborated`, which runs it in both builds. A failing probe is
//! `#[ignore = "rv58 F<n>"]` (`S<n>` for a suspected one); `rv58_ok_…`
//! probes record what was checked and held.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's errors (with the elaborator's judges under shadow
/// mode), as `CODE :line message | remedy`.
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

fn elab(src: &str) -> ProgramProbe {
    elaborated(&parses(&[("t.ldh", src)]))
}

/// The elaborator's errors, then the desugarer's and resolver's.
fn core(src: &str) -> Vec<String> {
    let p = elab(src);
    p.diags.into_iter().chain(p.earlier).collect()
}

/// Accepted by both checkers: no error from either, no elaborator defect.
#[track_caller]
fn clean(src: &str) {
    let p = elab(src);
    assert!(
        p.old_clean,
        "today's checker refused:\n{src}\n{:?}",
        today(src)
    );
    assert!(p.diags.is_empty(), "elaborator: {:?}\n{src}", p.diags);
    assert!(p.earlier.is_empty(), "earlier: {:?}\n{src}", p.earlier);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
}

#[track_caller]
fn has_code(d: &[String], code: &str) {
    assert!(
        d.iter().any(|x| x.starts_with(code)),
        "wanted {code}: {d:?}"
    );
}

/// Two tilesets, a map of each, and a second forest map; the body starts
/// on line 12.
const TWO: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 ram tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 ram tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
map level3 cell 8 ram tiles forest legend { '.': tree } \"\"\"
.
\"\"\"
";

const ONE: &str = "tiles ts (empty, wall)
map lv cell 8 ram legend { '.': empty, '#': wall } \"\"\"
.#
\"\"\"
";

fn two(body: &str) -> String {
    format!("{TWO}{body}")
}

fn one(body: &str) -> String {
    format!("{ONE}{body}")
}

// ---- typed map handles (4b13fff) -------------------------------------------

/// F1: `settile` with labeled arguments. tiles.rs ▸ handle_tileset finds
/// the handle by its label `m`, but settile_tile still reads the tile as
/// the fourth argument written (`args.get(3)`), so a correct call whose
/// labels are not in parameter order is refused, blaming the handle:
/// `expected cave.Tile in argument tile of settile, found cave.Map (m)`.
/// The elaborator accepts it.
#[test]
fn rv58_labeled_settile_is_not_refused() {
    for call in [
        "settile(x: 0, y: 0, tile: cave.rock, m: m)",
        "settile(tile: cave.rock, x: 0, y: 0, m: m)",
    ] {
        clean(&two(&format!("proc p(m: cave.Map) {{\n  {call}\n}}\n")));
    }
}

/// F1, the other side: the wrong kind given by label is blamed on the
/// handle, not on the kind.
#[test]
fn rv58_labeled_settile_blames_the_tile() {
    let d = today(&two(
        "proc p(m: cave.Map) {\n  settile(x: 0, y: 0, tile: forest.grass, m: m)\n}\n",
    ));
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].contains("found forest.Tile (forest.grass)"), "{d:?}");
}

/// F2: an `if` of two tilesets' maps. map_types.rs's doc says two handles
/// meet "as an array literal's elements or an `if`'s two values do", and
/// 03 says two handles meet as a bare `map`. Today's checker types the
/// `if` Unknown (expr.rs ▸ if_value, chain_misuse::branches), so neither
/// the meet nor D-TILE-AT-TILESETS happens: a forest kind written into a
/// map that may be a cave map checks clean.
#[test]
fn rv58_if_of_two_tilesets_reaching_settile_is_refused_today() {
    let src = two(
        "proc p(c: bool) {\n  let m = if c { level1 } else { level2 }\n  settile(m, 0, 0, forest.grass)\n}\n",
    );
    let d = today(&src);
    assert!(!d.is_empty(), "accepted:\n{src}");
}

/// F2, the elaborator's side: it refuses the `if` itself
/// (`expected forest.Map in else value of if, found cave.Map`), though
/// it meets an array literal's elements as a bare `map`, so a correct
/// program that only reads properties is refused.
#[test]
fn rv58_if_of_two_tilesets_meets_as_bare_map_in_the_elaborator() {
    clean(&two(
        "proc p(c: bool) {\n  let m = if c { level1 } else { level2 }\n  let q = props_at(m, 0, 0)\n}\n",
    ));
}

/// Control for F2: the same pair as a local array literal is clean in
/// both.
#[test]
fn rv58_ok_array_literal_of_two_tilesets_meets() {
    clean(&two(
        "proc p(i: u8) {\n  let ms = [level1, level2]\n  let q = props_at(ms[i], 0, 0)\n}\n",
    ));
}

/// F3: the deleted flow analysis followed handles across files
/// (tile_flow.rs ▸ Facts::collect read every file's scenes and arrays);
/// today's checker reads only the file being checked (map_types.rs ▸
/// scene_map_ty, map_array_ty), so `Level.map` and `LEVELS[i]` from a
/// scene or `let` in another file are Unknown and D-TILE-AT-TILESETS no
/// longer fires. 03 Revision 117 says every case the analysis refused is
/// still refused. The elaborator refuses (a defect: no judge's rule).
#[test]
fn rv58_bare_map_from_another_file_reaching_tile_at_is_refused() {
    let a = two(
        "let LEVELS = [level1, level2]\nscene Level {\n  stage: u8 = 0\n  map LEVELS[stage]\n}\n",
    );
    for use_site in [
        "proc p() {\n  let k = tile_at(Level.map, 0, 0)\n}\n",
        "proc p(i: u8) {\n  let k = tile_at(LEVELS[i], 0, 0)\n}\n",
    ] {
        let files = [("a.ldh", a.as_str()), ("b.ldh", use_site)];
        let d = today_files(&files);
        has_code(&d, "D-TILE-AT-TILESETS");
    }
}

/// Control for F3: the same uses in the scene's own file are refused.
#[test]
fn rv58_ok_bare_map_in_the_same_file_reaching_tile_at_is_refused() {
    let src = two(
        "let LEVELS = [level1, level2]\nscene Level {\n  stage: u8 = 0\n  map LEVELS[stage]\n}\nproc p(i: u8) {\n  let k = tile_at(Level.map, 0, 0)\n  let j = tile_at(LEVELS[i], 0, 0)\n}\n",
    );
    let d = today(&src);
    assert_eq!(
        d.iter()
            .filter(|x| x.starts_with("D-TILE-AT-TILESETS"))
            .count(),
        2,
        "{d:?}"
    );
}

/// F5: `T.Map?` and `T.Tile?`. typed_index.rs only types a non-optional
/// path, so the optional resolves to `Optional(Unknown)` (symbols.rs ▸
/// resolve_type admits Unknown), no D-OPTIONAL-VALUE, and a forest map
/// stored in a `cave.Map?` checks clean. The elaborator cannot say the
/// type (a defect) and refuses `none` there as D-ANNOTATION-NEEDED.
#[test]
fn rv58_optional_map_handle_is_refused_or_typed() {
    for src in [
        two("var o: cave.Map? = level1\n"),
        two("proc q(o: cave.Map?) { }\nproc p() {\n  q(level1)\n}\n"),
        two("var o: cave.Tile? = forest.grass\n"),
    ] {
        assert!(!today(&src).is_empty(), "accepted:\n{src}");
    }
}

/// S1: equality between a bare `map` and a map in a program of several
/// tilesets. Both checkers refused `m == level1`, `== takes no map with
/// forest.Map`; rulings ▸ Sixty-eighth round 1: map handles compare with
/// `==` and `!=` whatever their tilesets, by identity.
#[test]
fn rv58_bare_map_compares_with_a_map() {
    clean(&two("proc p(m: map) {\n  if m == level1 { }\n}\n"));
    clean(&two(
        "let LEVELS = [level1, level2]\nscene S {\n  stage: u8 = 0\n  map LEVELS[stage]\n  every frame {\n    if map == level2 { }\n  }\n}\n",
    ));
}

/// Sixty-eighth round 1: two typed handles of two tilesets compare too,
/// under `==` and `!=`, and so does a scene's `map` with a `let` array's
/// element.
#[test]
fn rv58_maps_of_two_tilesets_compare() {
    clean(&two(
        "proc p(a: forest.Map, b: cave.Map) {\n  if a == b { }\n  if a != level2 { }\n  if level1 != b { }\n}\n",
    ));
    clean(&two(
        "let LEVELS = [level1, level2]\nscene S {\n  map level1\n  every frame {\n    if map != LEVELS[1] { }\n  }\n}\n",
    ));
}

/// Only `==` and `!=`: an ordering on map handles stays refused by both
/// checkers, of one tileset or of two, saying so rather than asking for a
/// number on both sides.
#[test]
fn rv58_maps_take_no_ordering() {
    for (body, remedy) in [
        (
            "proc p(a: forest.Map, b: cave.Map) {\n  if a < b { }\n}\n",
            "| forest.Map takes == and != only",
        ),
        (
            "proc p(m: map) {\n  if m >= level1 { }\n}\n",
            "| map takes == and != only",
        ),
        (
            "proc p(a: forest.Map) {\n  if a > level3 { }\n}\n",
            "| forest.Map takes == and != only",
        ),
    ] {
        let src = two(body);
        for d in [today(&src), core(&src)] {
            has_code(&d, "D-TYPE-MISMATCH");
            assert!(d.iter().any(|x| x.ends_with(remedy)), "{remedy}: {d:?}");
        }
    }
}

/// What held: a map of another tileset where a `T.Map` is required is
/// refused, in the same words, by both checkers, through a record, a
/// field, an array element, a return, a default, a scene's map, a `let`
/// array's element and a local; a bare `map` is refused there too.
#[test]
fn rv58_ok_wrong_tileset_refused_in_every_position() {
    for (body, found) in [
        (
            "record R { m: cave.Map }\nproc p() {\n  let r = R(m: level1)\n}\n",
            "forest.Map (level1)",
        ),
        (
            "actor A 8x8 {\n  m: cave.Map = level1\n}\n",
            "forest.Map (level1)",
        ),
        ("var a: cave.Map[1] = [level1]\n", "forest.Map (level1)"),
        (
            "proc p(ms: cave.Map[2]) { }\nproc q() {\n  p([level2, level1])\n}\n",
            "forest.Map (level1)",
        ),
        (
            "fn f() -> cave.Map {\n  return level1\n}\n",
            "forest.Map (level1)",
        ),
        ("proc p(m: cave.Map = level1) { }\n", "forest.Map (level1)"),
        (
            "scene S {\n  map level1\n}\nproc q(m: cave.Map) { }\nproc r() {\n  q(S.map)\n}\n",
            "forest.Map (S.map)",
        ),
        (
            "let LEVELS = [level1, level3]\nproc q(m: cave.Map) { }\nproc r(i: u8) {\n  q(LEVELS[i])\n}\n",
            "forest.Map (LEVELS[i])",
        ),
        (
            "let LEVELS = [level1, level2]\nproc q(m: cave.Map) { }\nproc r(i: u8) {\n  q(LEVELS[i])\n}\n",
            "map (LEVELS[i])",
        ),
        ("fn f(m: map) -> cave.Map {\n  return m\n}\n", "map (m)"),
        (
            "var kept: cave.Map = level2\nproc p() {\n  let m = level1\n  kept = m\n}\n",
            "forest.Map (m)",
        ),
    ] {
        let src = two(body);
        let d = today(&src);
        assert_eq!(d.len(), 1, "{d:?}\n{src}");
        assert!(d[0].starts_with("D-TYPE-MISMATCH"), "{d:?}");
        assert!(d[0].contains("expected cave.Map"), "{d:?}");
        assert!(d[0].contains(&format!("found {found}")), "{d:?}");
        let c = core(&src);
        assert_eq!(c.len(), 1, "{c:?}\n{src}");
        assert!(c[0].contains(&format!("found {found}")), "{c:?}");
    }
}

/// F6 (divergence): an array of one tileset's maps assigned to an array
/// of another's. Today's checker never compares array element types
/// (mismatch.rs ▸ `(Array(w, n), Array(g, m))`), so `b = A` checks clean;
/// the elaborator refuses it. 03 lists "an array element" among the
/// positions that refuse a map of another tileset.
#[test]
fn rv58_array_of_another_tilesets_maps_is_refused_today() {
    let src = two(
        "let A: cave.Map[2] = [level2, level2]\nvar b: forest.Map[2] = [level1, level3]\nproc p() {\n  b = A\n}\n",
    );
    has_code(&core(&src), "D-TYPE-MISMATCH");
    has_code(&today(&src), "D-TYPE-MISMATCH");
}

/// What held: one tileset's bare and typed handles interchange (and
/// compare), std's bare-`map` parameters take a typed handle, a record
/// field typed `map` before the `tiles` declaration is that tileset's,
/// and an `animtiles` is no second tileset.
#[test]
fn rv58_ok_one_tileset_programs() {
    clean(&one(
        "proc a(m: ts.Map) {\n  settile(m, 0, 0, ts.wall)\n}\nproc b(m: map) {\n  a(m)\n  let k = tile_at(m, 0, 0)\n  if k == ts.wall { }\n}\nfn c() -> map {\n  return lv\n}\nproc d() {\n  a(c())\n  b(lv)\n  if lv == c() { }\n}\n",
    ));
    clean(
        "record R { m: map }\nproc a(x: ts.Map) { }\nproc b(r: R) {\n  a(r.m)\n  settile(r.m, 0, 0, ts.wall)\n}\ntiles ts (empty, wall)\nmap lv cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\n",
    );
    clean(
        "use std.grid\ntiles ts (empty, wall)\nmap lv cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\nfn f(c: grid.Cell) -> bool {\n  return grid.blocked(lv, c)\n}\n",
    );
    clean(&one(
        "animtiles water (empty, wall) every 8\nproc b(m: map) {\n  let k = tile_at(m, 0, 0)\n  if k == ts.wall { }\n}\n",
    ));
}

// ---- the std rulings (7795b03) ---------------------------------------------

/// F4: `reg` is still a built-in name in today's checker (builtins.rs ▸
/// value, `"reg" => Ty::Unknown`), so without `use std.hw.gb.reg` every
/// `reg.NAME` write checks clean, a register the module lacks and a
/// `bool` included. 05 ▸ Hardware access, Revision 4: `reg.*` is reached
/// only by the `use`. The elaborator records a defect, no diagnostic.
#[test]
fn rv58_reg_without_the_use_is_refused() {
    for body in ["reg.scx = 1", "reg.nope = 1", "reg.lcdc = true"] {
        let src = format!("proc p() {{\n  {body}\n}}\n");
        has_code(&today(&src), "D-UNKNOWN-NAME");
        has_code(&core(&src), "D-UNKNOWN-NAME");
    }
}

/// What held: after the use, a register is a `u8` place in both
/// checkers, compound, inout and narrowing included; a std `let` is
/// D-LET-REASSIGNED under `=` and `+=`; a local named `reg` shadows.
#[test]
fn rv58_ok_reg_after_the_use() {
    clean("use std.hw.gb.reg\nproc p() {\n  reg.scx += 1\n}\n");
    clean(
        "use std.hw.gb.reg\nproc bump(inout x: u8) {\n  x += 1\n}\nproc p() {\n  bump(&reg.scx)\n}\n",
    );
    clean(
        "use std.hw.gb.reg\nrecord R { scx: bool }\nproc p() {\n  var reg = R(scx: true)\n  reg.scx = false\n}\n",
    );
    let narrowing = "use std.hw.gb.reg\nproc p(w: u16) {\n  reg.scx = w\n}\n";
    has_code(&today(narrowing), "D-NARROWING");
    has_code(&core(narrowing), "D-NARROWING");
    for op in ["=", "+="] {
        let src = format!("use std.sound\nproc p() {{\n  sound.P1 {op} 1\n}}\n");
        has_code(&today(&src), "D-LET-REASSIGNED");
        has_code(&core(&src), "D-LET-REASSIGNED");
    }
}

/// What held: a module reached only through another is not the
/// program's name (`sound.fresh` after only `use std.sequencer` is
/// D-UNKNOWN-NAME in both), both uses name one state, and a program's
/// own `var sound` or `proc stop` beside `use std.sequencer` collides
/// with nothing.
#[test]
fn rv58_ok_one_module_instance() {
    let src = "use std.sequencer\nfn f() -> u8 {\n  return sound.fresh\n}\n";
    has_code(&today(src), "D-UNKNOWN-NAME");
    has_code(&core(src), "D-UNKNOWN-NAME");
    clean(
        "use std.sound\nuse std.sequencer\nproc p() {\n  sound.fresh = 1\n  let x: u8 = sound.fresh\n}\n",
    );
    clean(
        "use std.sequencer\nvar sound: u8 = 0\nproc stop() { }\nproc p() {\n  sound = 1\n  stop()\n}\n",
    );
}

/// F9 (divergence): `bg.pal = none`. The background's palette is a
/// `palette`, not optional (builtins.rs ▸ member, `("bg", "pal")`); the
/// elaborator refuses `none` there, today's checker accepts it.
#[test]
fn rv58_bg_pal_none_is_refused_today() {
    let src = "palette fp (black, darkgray, lightgray, white)\nproc p() {\n  bg.pal = none\n}\n";
    has_code(&core(src), "D-TYPE-MISMATCH");
    has_code(&today(src), "D-TYPE-MISMATCH");
}

/// What held: the root `pal` takes `none` and a palette, reads as an
/// optional in both checkers, and unwraps with `if let`.
#[test]
fn rv58_ok_root_pal() {
    let spr = "sprite s 8x8 (a)\npalette fp (black, darkgray, lightgray, white)\n";
    clean(&format!(
        "{spr}actor A 8x8 sprite s {{\n  every frame {{\n    if pal == none {{ pal = fp }}\n    if let q = pal {{ bg.pal = q }}\n  }}\n}}\nproc p(h: A) {{\n  h.pal = none\n}}\n"
    ));
    let src = format!(
        "{spr}actor A 8x8 sprite s {{\n  every frame {{\n    let p: palette = pal\n  }}\n}}\n"
    );
    has_code(&today(&src), "D-OPTIONAL-RESULT");
    has_code(&core(&src), "D-OPTIONAL-RESULT");
}

/// What held: `sin` with a period is D-ARG-COUNT, a literal angle past a
/// byte D-LITERAL-RANGE, and `save` needs its slot, in both checkers;
/// `any`/`all` walk a parameter's or a local's array with `it` its
/// element.
#[test]
fn rv58_ok_sin_save_any() {
    for (src, code) in [
        (
            "fn f(x: u8) -> fx {\n  return sin(x, 32)\n}\n",
            "D-ARG-COUNT",
        ),
        ("fn f() -> fx {\n  return sin(300)\n}\n", "D-LITERAL-RANGE"),
        (
            "var hp: u8 = 0 saved\nproc p() {\n  save()\n}\n",
            "D-ARG-COUNT",
        ),
    ] {
        has_code(&today(src), code);
        has_code(&core(src), code);
    }
    clean("fn f(xs: u8[4]) -> bool {\n  return all(xs, it < 9)\n}\n");
    clean("fn f() -> bool {\n  let xs = [1, 2, 3]\n  return any(xs, it == 2)\n}\n");
    clean(
        "record F { pos: v2 }\nvar fs: F[2]\nfn f() -> bool {\n  return any(fs, it.pos.x > 3)\n}\n",
    );
}

// ---- compound stores and vector minus (08a496f) ----------------------------

const NUMS: &str = "var n: u8 = 0\nvar w: u16 = 0\nvar f: fx = 0.0\nvar p: px = 0.0\nvar pos: v2 = (0, 0)\nvar vel: vel2 = (0, 0)\nvar d: Dir = .up\nrecord R { f: fx }\nvar r: R = R(f: 0.0)\nvar fs: fx[2] = [0.0, 0.0]\n";

fn stmt(s: &str) -> String {
    format!("{NUMS}proc go() {{\n  {s}\n}}\n")
}

/// What held: a compound store whose result is wider than its place is
/// the core form's code with the compound wording and a remedy that
/// converts the right side, identically in both checkers, for every
/// operator, a field, an indexed place and a vector's component.
#[test]
fn rv58_ok_compound_store_codes() {
    for (s, want) in [
        (
            "f -= p",
            "D-NARROWING :12 f -= p gives px, and f is an fx | write f -= p as fx (interpreter-checked)",
        ),
        (
            "f *= p",
            "D-NARROWING :12 f *= p gives px, and f is an fx | write f *= p as fx (interpreter-checked)",
        ),
        (
            "f /= p",
            "D-NARROWING :12 f /= p gives px, and f is an fx | write f /= p as fx (interpreter-checked)",
        ),
        (
            "f -%= p",
            "D-NARROWING :12 f -%= p gives px, and f is an fx | write f -%= p as fx (interpreter-checked)",
        ),
        (
            "vel.x -= p",
            "D-NARROWING :12 vel.x -= p gives px, and vel.x is an fx | write vel.x -= p as fx (interpreter-checked)",
        ),
        (
            "fs[0] *= p",
            "D-NARROWING :12 fs[0] *= p gives px, and fs[0] is an fx | write fs[0] *= p as fx (interpreter-checked)",
        ),
        (
            "r.f += p",
            "D-NARROWING :12 r.f += p gives px, and r.f is an fx | write r.f += p as fx (interpreter-checked)",
        ),
        (
            "f += -p",
            "D-NARROWING :12 f += -p gives px, and f is an fx | write f += (-p) as fx (interpreter-checked)",
        ),
        (
            "vel /= p",
            "D-TYPE-MISMATCH :12 vel /= p gives v2, and vel is a vel2 | write vel /= p as fx (interpreter-checked)",
        ),
        (
            "n *%= w",
            "D-MIXED-TYPES :12 n *%= w mixes u8 n with u16 w; two numbers that meet are one type | write n *%= w as u8 (interpreter-checked)",
        ),
        (
            "n |= w",
            "D-MIXED-TYPES :12 n |= w mixes u8 n with u16 w; two numbers that meet are one type | write n |= w as u8 (interpreter-checked)",
        ),
    ] {
        let src = stmt(s);
        assert_eq!(today(&src), vec![want.to_owned()], "{s}");
        let c = core(&src);
        assert_eq!(c.len(), 1, "{c:?}");
        let (code, rest) = want.split_once(" :12 ").expect("shape");
        assert_eq!(c[0], format!("{code} [{s}] {rest}"), "{s}");
    }
    for s in [
        "vel = -vel",
        "pos = -pos",
        "pos = -vel",
        "pos += vel",
        "f -= p as fx",
    ] {
        clean(&stmt(s));
    }
}

/// F10 (low): a vector compound under `-=`, or whose right side is
/// scaled by a `px`, is told to "add a vel2 to vel": the operator is a
/// subtraction, and in `vel -= vel * p` the fix is the scalar's
/// conversion, `vel -= vel * (p as fx)`, as `vel *= p`'s remedy says.
#[test]
fn rv58_vector_compound_remedy_names_the_operation() {
    for s in ["vel -= pos", "vel -= vel * p"] {
        let d = today(&stmt(s));
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(!d[0].contains("add a vel2"), "{s}: {d:?}");
    }
}

/// F7 (divergence): unary minus on a `Dir`. 04 §6 gives unary `-` rows
/// for numbers and, now, vectors; the elaborator refuses `-d`, today's
/// checker accepts it (expr.rs ▸ unary falls through to Unknown).
#[test]
fn rv58_minus_dir_is_refused_today() {
    let src = stmt("d = -d");
    has_code(&core(&src), "D-TYPE-MISMATCH");
    has_code(&today(&src), "D-TYPE-MISMATCH");
}

/// F8 (divergence): a negated vector literal into a vector place. The
/// place types the literal (`vel = (1, 2)` is clean); the elaborator
/// synthesizes `-`'s operand without it, D-ANNOTATION-NEEDED, while
/// today's checker accepts it.
#[test]
fn rv58_negated_vector_literal_takes_its_place() {
    clean(&stmt("vel = (1, 2)"));
    clean(&stmt("vel = -(1, 2)"));
}
