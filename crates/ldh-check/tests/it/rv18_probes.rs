//! Probes from the independent review rv18 of checker gaps unit 3 (typed
//! built-ins, tile kinds, the typed index, constant indexes, wait forms)
//! and of declared-and-imported names, top-level holes and event binder
//! typing. Each asserts the behavior the design states; the ignored ones
//! are red today, each with its reason.

use ldh_diag::Diagnostic;

fn checked_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, src)| {
            let p = ldh_syntax::check(name, src);
            assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
            p
        })
        .collect();
    ldh_check::check(&parses).diagnostics
}

fn checked(src: &str) -> Vec<Diagnostic> {
    checked_files(&[("t.ldh", src)])
}

fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    show(&checked(src))
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

fn has(src: &str, code: &str) {
    let got = all(src);
    assert!(got.iter().any(|d| d.starts_with(code)), "{src}\n{got:#?}");
}

/// Two tilesets, a map of each, two record arrays and a byte array.
const DECLS: &str = "tiles ts (empty, wall, door)
tiles other (rock, sand)
map level cell 8 legend { '.': empty, '#': wall } \"\"\"
#.
\"\"\"
map level2 cell 8 tiles ts legend { '.': empty } \"\"\"
.
\"\"\"
map cave cell 8 tiles other legend { '.': rock } \"\"\"
.
\"\"\"
record Foe { name: text, hp: u8 }
var foes: Foe[4]
var xs: u8[4]
var g: bool = false
var n: u8 = 0
var w: u16 = 0
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

// ---- the declarations are clean ------------------------------------------

#[test]
fn the_declarations_are_clean() {
    clean(&with(""));
}

// ---- a typed index where the design allows it ------------------------------

/// "Others" are arrays with no typed index of their own, a local's here:
/// since every top-level array has one (rulings ▸ Forty-eighth round 25),
/// `xs[i]` subscripts `xs` with `foes`'s index, D-TYPE-MISMATCH (question
/// 332; leaf `mPaBV2` changed this probe's `xs[i]`).
#[test]
fn an_index_subscripts_its_array_and_others() {
    clean(&with(
        "proc p() {\n  let i: foes.Index = 1\n  n = foes[i].hp\n  foes[i].hp = 2\n  var ys: u8[4] = [0, 0, 0, 0]\n  n = ys[i]\n}\n",
    ));
}

#[test]
fn an_index_compares_with_literals_numbers_and_its_kin() {
    clean(&with(
        "proc p() {\n  let i: foes.Index = 1\n  let j: foes.Index = 2\n  g = i == 0\n  g = i < 3\n  g = i > n\n  g = i == j\n  g = i != j\n  if i == 2 { n = 1 }\n}\n",
    ));
}

#[test]
fn an_index_bounds_a_for_range() {
    clean(&with(
        "proc p() {\n  let i: foes.Index = 1\n  for k in 0..i { n = k }\n}\n",
    ));
}

#[test]
fn an_index_passes_to_a_u8_parameter_and_field() {
    clean(&with(
        "record R { k: u8 }\nproc q(k: u8) {\n  n = k\n}\nproc p() {\n  let i: foes.Index = 1\n  q(i)\n  let r = R(k: i)\n  n = r.k\n}\n",
    ));
}

#[test]
fn an_index_widens_and_casts() {
    clean(&with(
        "proc p() {\n  let i: foes.Index = 1\n  w = i\n  let a: i16 = i\n  let b = i as u16\n  let c = i as i8\n  n = i\n  n += i\n  w = b + 0\n  n = c as u8\n  n = a as u8\n}\n",
    ));
}

#[test]
fn an_index_is_a_match_scrutinee() {
    clean(&with(
        "proc p() {\n  let i: foes.Index = 1\n  match i {\n    0 => { n = 1 }\n    _ => { n = 2 }\n  }\n}\n",
    ));
}

#[test]
fn an_index_fills_a_hole_with_or_without_a_format() {
    clean(&with(
        "task t() {\n  let i: foes.Index = 1\n  await say \"{i} {i:3} {i:03} {i:+}\"\n}\n",
    ));
}

#[test]
fn an_index_in_min_max_and_arithmetic() {
    clean(&with(
        "proc p() {\n  let i: foes.Index = 1\n  n = min(i, 2)\n  n = max(i, n)\n  n = i << 1\n  n = (i + 1) as u8\n  n = abs(i)\n}\n",
    ));
}

#[test]
fn an_index_from_a_fn_result_and_a_return() {
    clean(&with(
        "fn first() -> foes.Index {\n  return 0\n}\nfn again(k: foes.Index) -> foes.Index {\n  return k\n}\nproc p() {\n  let k = first()\n  n = foes[k].hp\n  let j = again(k)\n  n = foes[j].hp\n}\n",
    ));
}

/// 03 ▸ Arrays: `for (i, x) in arr` produces a typed index (and rulings ▸
/// Forty-third round 4). rpg.ldh returns `i` from a `fn … -> foes.Index`.
#[test]
fn a_for_pair_binder_is_an_index_or_untyped() {
    clean(&with(
        "fn first() -> foes.Index {\n  for (i, f) in foes {\n    if f.hp > 0 { return i }\n  }\n  return 0\n}\nproc hit(t: foes.Index) {\n  foes[t].hp = 0\n}\nproc p() {\n  for (i, f) in foes {\n    hit(i)\n  }\n}\n",
    ));
}

#[test]
fn an_index_global_declared_before_its_array() {
    let src = format!(
        "var cur: foes.Index = 0\nproc p() {{\n  n = foes[cur].hp\n  cur = 3\n}}\n{}",
        with("")
    );
    clean(&src);
}

#[test]
fn an_index_in_a_union_payload_and_a_record() {
    clean(&with(
        "union Act { Fight(target: foes.Index), Run }\nrecord Aim { t: foes.Index }\nproc p() {\n  let a: Act = .Fight(target: 3)\n  let b = Aim(t: 0)\n  match a {\n    .Fight(t) => { n = foes[t].hp }\n    .Run => {}\n  }\n  n = foes[b.t].hp\n}\n",
    ));
}

#[test]
fn a_menu_pick_cast_to_an_index() {
    clean(&with(
        "union Act { Fight(target: foes.Index), Run }\ntask t() -> Act {\n  let c = await menu targets foes axis horizontal\n  match c {\n    .Pick(k) => { return Act.Fight(target: k as foes.Index) }\n    .Back => { return .Run }\n  }\n}\n",
    ));
}

#[test]
fn an_index_of_a_table_of_records_is_not_refused() {
    clean(&with(
        "table items: Foe (name, hp) {\n  POT: \"Pot\" 3\n  ETH: \"Eth\" 4\n}\nproc p() {\n  n = items[1].hp\n}\n",
    ));
}

// ---- a constant index in range ---------------------------------------------

#[test]
fn a_constant_index_in_range_in_each_form() {
    clean(&with(
        "var big: u8[300]\nproc p() {\n  n = xs[0x3]\n  n = xs[1 + 2]\n  n = xs[7 - 4]\n  n = big[299]\n  n = big[0x12B]\n  xs[3] += 1\n  n = xs[0b11]\n  n = xs[-0 + 3]\n}\n",
    ));
}

/// Rulings ▸ Forty-fifth round 1 (question 172): `u8[2][90]` is indexed
/// `grid[i][j]` with `i < 2` and `j < 90`, the sizes in the order the
/// indexes are written. This pinned the inside-out reading built before.
#[test]
fn a_two_level_array_is_read_in_index_order() {
    clean(&with(
        "var grid: u8[2][90]\nproc p() {\n  n = grid[1][89]\n  grid[1][89] = 2\n}\n",
    ));
    has(
        &with("var grid: u8[2][90]\nproc p() {\n  n = grid[89][1]\n}\n"),
        "D-LITERAL-RANGE: 89 does not fit an index of grid (max 1)",
    );
}

#[test]
fn a_ring_index_is_not_refused_by_length() {
    clean(&with("var r: ring<u8, 4>\nproc p() {\n  n = r[0]\n}\n"));
}

// ---- a constant index outside its array: each position ----------------------

#[test]
fn an_out_of_range_index_in_a_compound_assignment() {
    has(&with("proc p() {\n  xs[4] += 1\n}\n"), "D-LITERAL-RANGE");
}

#[test]
fn an_out_of_range_index_in_a_nested_place() {
    has(
        &with("var grid: u8[2][90]\nproc p() {\n  grid[90][0] = 2\n}\n"),
        "D-LITERAL-RANGE",
    );
    has(
        &with("var grid: u8[2][90]\nproc p() {\n  grid[0][90] = 2\n}\n"),
        "D-LITERAL-RANGE",
    );
    has(
        &with("var grid: u8[2][90]\nproc p() {\n  n = grid[90][0]\n}\n"),
        "D-LITERAL-RANGE",
    );
    has(
        &with("proc p() {\n  foes[4].hp += 1\n}\n"),
        "D-LITERAL-RANGE",
    );
}

#[test]
fn an_out_of_range_index_in_a_hole_and_an_argument() {
    has(
        &with("task t() {\n  await say \"{xs[9]}\"\n}\n"),
        "D-LITERAL-RANGE",
    );
    has(
        &with("proc q(k: u8) {\n  n = k\n}\nproc p() {\n  q(xs[9])\n}\n"),
        "D-LITERAL-RANGE",
    );
}

#[test]
fn an_out_of_range_index_through_an_index_subscript() {
    has(&with("proc p() {\n  n = xs[xs[9]]\n}\n"), "D-LITERAL-RANGE");
}

/// 08 ▸ D-LITERAL-RANGE: "a literal where a typed index is expected:
/// `4 does not fit foes.Index (max 3) in i`"; 03 ▸ Arrays Revision 39: "a
/// literal at or past the length, or negative, is D-LITERAL-RANGE". Only a
/// local, a `var` and an assignment check it (write.rs ▸ check_value); an
/// argument, a payload, a field default? and a return go through
/// check_mismatch, whose `(Index, IntLit)` arm is silent (mismatch.rs:44).
#[test]
fn a_literal_index_out_of_range_as_an_argument() {
    has(
        &with("proc hit(t: foes.Index) {\n  n = t\n}\nproc p() {\n  hit(4)\n}\n"),
        "D-LITERAL-RANGE",
    );
}

#[test]
fn a_literal_index_out_of_range_in_a_payload() {
    has(
        &with(
            "union Act { Fight(target: foes.Index), Run }\nproc p() {\n  let a: Act = .Fight(target: 4)\n}\n",
        ),
        "D-LITERAL-RANGE",
    );
}

#[test]
fn a_literal_index_out_of_range_in_a_construction() {
    has(
        &with("record Aim { t: foes.Index }\nproc p() {\n  let a = Aim(t: 9)\n}\n"),
        "D-LITERAL-RANGE",
    );
}

#[test]
fn a_literal_index_out_of_range_in_a_return() {
    has(
        &with("fn first() -> foes.Index {\n  return 4\n}\n"),
        "D-LITERAL-RANGE",
    );
}

#[test]
fn a_literal_index_out_of_range_in_a_field_default_and_a_var() {
    has(
        &with("record Aim { t: foes.Index = 4 }\n"),
        "D-LITERAL-RANGE",
    );
    has(&with("var cur: foes.Index = 4\n"), "D-LITERAL-RANGE");
    has(
        &with("proc p() {\n  let i: foes.Index = 0\n  i = 7\n}\n"),
        "D-LITERAL-RANGE",
    );
}

/// 03 ▸ Arrays: one array's typed index is not another's.
#[test]
fn another_arrays_index_as_an_argument() {
    has(
        &with(
            "record Ally { name: text, hp: u8 }\nvar party: Ally[2]\nproc hit(t: foes.Index) {\n  n = t\n}\nproc p() {\n  let k: party.Index = 1\n  hit(k)\n}\n",
        ),
        "D-TYPE-MISMATCH",
    );
}

// ---- tile kinds ---------------------------------------------------------------

/// Two tilesets that share a kind name, and a map of the second whose
/// legend lists the shared kind first.
const SHARED: &str = "tiles ts (empty, wall)
tiles other (empty, rock)
map cave cell 8 legend { '.': empty, '#': rock } \"\"\"
#.
\"\"\"
var g: bool = false
";

/// 09 ▸ Tile-kind properties: "Kinds are an enum per tileset", so two
/// tilesets may each have an `empty`, as two enums may share a member
/// name. The map's kinds are `other`'s only (`rock`), so its tileset is
/// `other`; tiles.rs takes the first tileset in declaration order that has
/// the legend's first kind (tiles.rs:65-74), `ts`, and refuses legal code.
#[test]
fn shared_kind_names_are_clean_alone() {
    clean(SHARED);
}

#[test]
fn a_map_whose_first_kind_two_tilesets_share_takes_its_own_tileset() {
    clean(&format!(
        "{SHARED}proc p() {{\n  settile(cave, 0, 0, other.rock)\n  g = tile_at(cave, 0, 0) == other.rock\n  let k: bool = tile_at(cave, 0, 0) == other.empty\n}}\n"
    ));
}

#[test]
fn tile_kinds_compare_store_and_pass() {
    clean(&with(
        "proc keep(k: ts.Tile) {\n  g = k == ts.wall\n}\nproc p() {\n  let t = tile_at(level, 1, 2)\n  g = t == ts.wall\n  g = t != ts.door\n  g = tile_at(level, 0, 0) == tile_at(level2, 0, 0)\n  keep(t)\n  keep(ts.empty)\n  settile(level2, 0, 0, t)\n  settile(level, 0, 0, tile_at(level2, 1, 1))\n  var cur = ts.wall\n  cur = tile_at(level2, 0, 0)\n  if tile_at(level, 1, 1) == ts.door { n = 1 }\n}\n",
    ));
}

#[test]
fn tile_at_takes_narrow_and_wide_coordinates() {
    clean(&with(
        "proc p() {\n  let x: u8 = 3\n  let y: i8 = 2\n  let a = tile_at(level, x, y)\n  let b = props_at(level, x, y)\n  settile(level, x, y, ts.wall)\n  let c = tile_at(level, x + 1, y - 1)\n}\n",
    ));
}

#[test]
fn a_tile_kind_in_a_var_with_a_written_type() {
    clean(&with(
        "var kept: ts.Tile = ts.wall\nproc p() {\n  kept = tile_at(level, 0, 0)\n  settile(level, 0, 0, kept)\n}\n",
    ));
}

#[test]
fn tile_at_from_pixel_and_wide_coordinates() {
    // A `px` where `tile_at`'s `i16` is expected is D-TYPE-MISMATCH since
    // question 213 (rulings ▸ Forty-seventh round 12): pixel coordinates
    // reach a cell through a written `as`, which floors, as a cell wants.
    clean(&with(
        "actor Hero 8x8 {\n  let a = tile_at(level, (pos.x / 8) as i16, (pos.y / 8) as i16)\n  let b = props_at(level, ((pos.x + 4) / 8) as i16, 0)\n  yield\n}\n",
    ));
    has(
        &with("actor Hero 8x8 {\n  let a = tile_at(level, pos.x / 8, 0)\n  yield\n}\n"),
        "D-TYPE-MISMATCH: expected i16 in argument cx of tile_at, found px (pos.x / 8)",
    );
}

#[test]
fn another_tilesets_kind_to_settile() {
    has(
        &with("proc p() {\n  settile(cave, 0, 0, ts.wall)\n}\n"),
        "D-TYPE-MISMATCH: expected other.Tile",
    );
}

/// 03 ▸ Asset handles: a tile kind is "never mixable with another
/// tileset's (D-TYPE-MISMATCH names both tilesets)". A comparison is not
/// checked; 08 ▸ D-TYPE-MISMATCH Revision 40 says two values of other kinds
/// compared are "not yet checked", so this may be a known gap.
#[test]
fn another_tilesets_kind_in_a_compare() {
    has(
        &with("proc p() {\n  g = tile_at(cave, 0, 0) == ts.wall\n}\n"),
        "D-TYPE-MISMATCH",
    );
}

/// 03 ▸ Arrays: "Arithmetic and every number rule read it as a u8"
/// (ty.rs:142); `-n` on a `u8` is D-NEGATE-UNSIGNED, `-i` on an index is
/// silent (expr.rs:43-61 has no arm for Ty::Index).
#[test]
fn negating_a_typed_index_is_negate_unsigned() {
    has(
        "var a: u8 = 3\nproc p() {\n  let k = -a\n}\n",
        "D-NEGATE-UNSIGNED",
    );
    has(
        &with("proc p() {\n  let i: foes.Index = 1\n  let k = -i\n}\n"),
        "D-NEGATE-UNSIGNED",
    );
}

// ---- declared and imported -------------------------------------------------------

#[test]
fn declared_and_imported_from_two_modules_means_the_declaration() {
    let src = "use std.platformer { step }\nuse std.sequencer { step }\nproc step(x: u8) {\n}\nproc p() {\n  step(3)\n}\n";
    let got = all(src);
    assert!(
        got.iter().all(|d| d.starts_with("D-MEMBER-TWICE")),
        "{got:#?}"
    );
    assert_eq!(got.len(), 1, "{got:#?}");
}

#[test]
fn a_local_parameter_or_field_named_like_an_import_is_not_twice() {
    clean(
        "use std.platformer { step }\nrecord R { step: u8 }\nproc q(step: u8) {\n  let r = R(step: step)\n}\nproc p() {\n  let step: u8 = 2\n  q(step)\n}\n",
    );
}

/// A local named like a name two modules bring in means the local (03 ▸
/// Scopes and names: a local is found first).
#[test]
fn a_local_named_like_an_ambiguous_import_is_the_local() {
    clean(
        "use std.platformer { step }\nuse std.sequencer { step }\nproc p() {\n  let step: u8 = 2\n  let k: u8 = step\n}\n",
    );
}

#[test]
fn a_module_use_without_braces_beside_a_same_named_declaration() {
    clean("use std.platformer\nproc step(x: u8) {\n}\nproc p() {\n  step(1)\n}\n");
}

#[test]
fn declared_and_imported_across_two_files_in_both_orders() {
    let import = "use std.platformer { step }\n";
    let decl = "proc step(x: u8) {\n}\n";
    for (a, b, at_file) in [(import, decl, "b.ldh"), (decl, import, "b.ldh")] {
        let ds = checked_files(&[("a.ldh", a), ("b.ldh", b)]);
        assert_eq!(ds.len(), 1, "{:#?}", show(&ds));
        assert_eq!(ds[0].code.name(), "D-MEMBER-TWICE", "{:#?}", show(&ds));
        assert_eq!(&*ds[0].primary.file, at_file, "{:#?}", show(&ds));
        assert!(ds[0].message.contains("a.ldh:1"), "{:#?}", show(&ds));
    }
}

#[test]
fn declared_and_imported_in_each_declaration_kind() {
    for decl in [
        "let step: u8 = 1",
        "task step() {\n  wait 1\n}",
        "enum step { a, b }",
        "union step { A, B }",
        "table step: Foe (name, hp) {\n  X: \"x\" 1\n}",
        "sfx step",
        "tiles step (a, b)",
        "actor step 8x8 {\n  yield\n}",
        "scene step {\n  yield\n}",
        "pool step: Foo[4]",
        "rng step",
    ] {
        for (first, second) in [
            ("use std.platformer { step }", decl),
            (decl, "use std.platformer { step }"),
        ] {
            let src = format!(
                "record Foe {{ name: text, hp: u8 }}\nactor Foo 8x8 {{\n  yield\n}}\n{first}\n{second}\n"
            );
            let p = ldh_syntax::check("t.ldh", &src);
            if !p.errors().is_empty() {
                // A declaration this probe spelled wrong proves nothing.
                eprintln!("skipped, does not parse: {decl}");
                continue;
            }
            let got = all(&src);
            assert!(
                got.iter()
                    .any(|d| d.starts_with("D-MEMBER-TWICE: step is named twice in the program")),
                "{src}\n{got:#?}"
            );
        }
    }
}

// ---- many items: no quadratic time ------------------------------------------------

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_thousands_of_uses_and_declarations_check_quickly() {
    let mut src = String::new();
    for i in 0..3000 {
        src.push_str(&format!(
            "use std.platformer {{ step }}\nvar v{i}: u8 = 0\n"
        ));
    }
    src.push_str("proc step(x: u8) {\n}\n");
    let t = std::time::Instant::now();
    let ds = checked(&src);
    let took = t.elapsed();
    assert!(took.as_secs() < 10, "{took:?}");
    // one at the declaration, which every use precedes
    assert_eq!(
        ds.iter()
            .filter(|d| d.code.name() == "D-MEMBER-TWICE")
            .count(),
        1
    );
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_thousands_of_globals_indexes_and_tiles_check_quickly() {
    let mut src = String::from("record Foe { name: text, hp: u8 }\ntiles ts (a, b)\n");
    for i in 0..3000 {
        src.push_str(&format!(
            "var i{i}: f{i}.Index = 0\nvar f{i}: Foe[4]\nmap m{i} cell 8 legend {{ '.': a }} \"\"\"\n.\n\"\"\"\n"
        ));
    }
    src.push_str("proc p() {\n");
    for i in 0..3000 {
        src.push_str(&format!(
            "  settile(m{i}, 0, 0, ts.b)\n  f{i}[i{i}].hp = 1\n"
        ));
    }
    src.push_str("}\n");
    let t = std::time::Instant::now();
    let got = show(&checked(&src));
    let took = t.elapsed();
    assert!(took.as_secs() < 20, "{took:?}");
    assert!(
        got.iter().all(|d| !d.starts_with("D-TYPE-MISMATCH")),
        "{:#?}",
        &got[..got.len().min(5)]
    );
}

#[test]
fn deep_index_nesting_does_not_overflow() {
    // The deepest nesting the parser accepts, found by trying.
    let nest = |depth: usize, inner: &str| {
        let mut e = inner.to_owned();
        for _ in 0..depth {
            e = format!("foes[{e}].hp");
        }
        e
    };
    let mut deepest = 0;
    for depth in [250, 200, 150, 120, 100, 60] {
        let e = nest(depth, "0");
        let src = with(&format!("proc p() {{\n  n = {e}\n}}\n"));
        if ldh_syntax::check("t.ldh", &src).errors().is_empty() {
            deepest = depth;
            break;
        }
    }
    assert!(deepest > 0);
    let e = nest(deepest, "9");
    for body in [
        format!("proc p() {{\n  n = {e}\n}}\n"),
        format!("proc p() {{\n  xs[{e}] = 1\n}}\n"),
        format!("task t() {{\n  wait 1\n  foes[{e}].hp += 1\n}}\n"),
    ] {
        let src = with(&body);
        let p = ldh_syntax::check("t.ldh", &src);
        if !p.errors().is_empty() {
            eprintln!("deep: does not parse at {deepest}");
            continue;
        }
        // Past expr.rs's MAX_EXPR_DEPTH the inner index is untyped, the
        // silent side; this asserts only that the walk returns.
        let _ = all(&src);
    }
    eprintln!("deep: {deepest}");
    let e = nest(100, "9");
    let got = all(&with(&format!("proc p() {{\n  foes[{e}].hp = 1\n}}\n")));
    assert!(
        got.iter().any(|d| d.starts_with("D-LITERAL-RANGE")),
        "{got:?}"
    );
}

#[test]
fn a_tile_kind_is_no_integer() {
    has(
        &with("proc p() {\n  n = tile_at(level, 0, 0)\n}\n"),
        "D-TYPE-MISMATCH",
    );
    has(
        &with("proc p() {\n  settile(level, 0, 0, 3)\n}\n"),
        "D-TYPE-MISMATCH",
    );
}

// ---- camera and buttons ---------------------------------------------------------

#[test]
fn camera_reads_and_writes() {
    clean(&with(
        "proc p() {\n  camera.x = 4\n  camera.y += 1\n  camera = (0, 0)\n  let c: v2 = camera\n  let x = camera.x + 8\n  camera.x = camera.x - 1\n  camera.x = clamp(camera.x, 0, 96)\n}\n",
    ));
}

#[test]
fn buttons_in_conditions_and_casts() {
    clean(&with(
        "actor Hero 8x8 {\n  var dx: i8 = 0\n  dx = held.right as i8 - held.left as i8\n  if pressed.a { n = 1 }\n  wait until pressed.start\n  yield\n}\n",
    ));
}

// ---- menus and say -----------------------------------------------------------

#[test]
fn a_menus_result_in_if_let_and_is() {
    clean(&with(
        "task t() {\n  let c = await menu [\"A\", \"B\"]\n  if let .Pick(i) = c { n = i }\n  if c is .Pick { n = 2 }\n  let d: Choice = c\n}\n",
    ));
}

#[test]
fn say_takes_a_template_a_text_var_and_a_table_cell() {
    // No scene runs the task, so its menu's width is not judged.
    clean(&with(
        "table items: Foe (name, hp) {\n  POT: \"Pot\" 3\n}\nvar msg: text = \"hi\"\ntask t() {\n  await say msg\n  await say \"{n} hp\"\n  await say items[0].name\n  await say foes[0].name\n  let c = await menu [msg, items[0].name, \"x {n}\"]\n}\n",
    ));
}

#[test]
fn menu_targets_on_a_table_and_a_local_array() {
    clean(&with(
        "table items: Foe (name, hp) {\n  POT: \"Pot\" 3\n}\ntask t() {\n  let c = await menu targets items\n  let d = await menu targets foes wrap\n}\n",
    ));
}

#[test]
fn menu_targets_with_extra_fields_in_another_order() {
    clean(&with(
        "record Mob { hp: u8, atk: u8, name: text }\nvar mobs: Mob[3]\ntask t() {\n  let c = await menu targets mobs\n}\n",
    ));
}

#[test]
fn menu_options_and_say_speed_are_not_items() {
    clean(&with(
        "task t() {\n  let c = await menu [\"A\", \"B\"] at (1, 2) wrap disabled [1] start 1\n  let d = await menu targets foes disabled [if g { 2 } else { 4 }]\n  await say \"hi\" speed max\n  await say \"hi\" speed 3\n}\n",
    ));
}

/// An array of no elements: 08 ▸ D-LITERAL-RANGE names the largest index
/// that fits as `max`; for a length of 0 there is none, and `(max 0)` says
/// index 0 fits while the same diagnostic refuses it (typed_index.rs:84).
#[test]
fn an_index_into_an_empty_array_names_no_max_of_zero() {
    let src = with("var empty0: u8[0]\nproc p() {\n  n = empty0[0]\n}\n");
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.starts_with("D-LITERAL-RANGE")),
        "{got:#?}"
    );
    assert!(got.iter().all(|d| !d.contains("(max 0)")), "{got:#?}");
}

/// Design question: may a program declare its own `Choice`? Pinned clean
/// when found; question 174, applied by leaf `Jo0dxB`, refuses the
/// declaration (D-SHADOWS-BUILTIN). Rulings ▸ Forty-seventh round 2
/// (question 233): that refusal is the one diagnostic, and the program's
/// uses of the name (`pick: Choice`, `.yes`, `.no`) go quiet; this expected
/// D-UNKNOWN-NAME at `.yes` and `.no` as well before. The menu's own result
/// keeps the built-in type, so `c is .Back` checks as before.
#[test]
fn a_program_choice_beside_a_menu() {
    let src = with(
        "enum Choice { yes, no }\nvar pick: Choice = .yes\ntask t() {\n  let c = await menu [\"A\"]\n  if c is .Back { return }\n  pick = .no\n}\n",
    );
    assert_eq!(
        all(&src),
        vec!["D-SHADOWS-BUILTIN: enum Choice shadows the built-in Choice :18"]
    );
}

/// event_types.rs makes a Checker per item that holds an `emit`, and each
/// Checker builds its own TileIndex (tiles.rs:92) by walking every item of
/// the file: n items that each emit and read a tile kind cost n squared.
/// Fixed by building the index once per file (rv18 F6).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_emitting_items_that_read_tile_kinds_check_in_linear_time() {
    let time = |n: usize| {
        let mut src = String::from("tiles ts (a, b)\nvar g: bool = false\n");
        for i in 0..n {
            src.push_str(&format!(
                "event E{i}(v: u8)\nproc p{i}() {{\n  g = ts.a == ts.b\n  emit E{i}(1)\n}}\n"
            ));
        }
        let t = std::time::Instant::now();
        let _ = checked(&src);
        t.elapsed().as_secs_f64()
    };
    let small = time(1000);
    let big = time(4000);
    eprintln!(
        "tiles x emits: 1000 -> {small:.3}s, 4000 -> {big:.3}s, ratio {:.1}",
        big / small
    );
    assert!(big / small < 8.0, "{small} {big}");
}

/// The control for the probe above: the same items without the tile read.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_emitting_items_without_tiles_check_in_linear_time() {
    let time = |n: usize| {
        let mut src = String::from("tiles ts (a, b)\nvar g: bool = false\n");
        for i in 0..n {
            src.push_str(&format!(
                "event E{i}(v: u8)\nproc p{i}() {{\n  g = true\n  emit E{i}(1)\n}}\n"
            ));
        }
        let t = std::time::Instant::now();
        let _ = checked(&src);
        t.elapsed().as_secs_f64()
    };
    let small = time(1000);
    let big = time(4000);
    eprintln!(
        "emits alone: 1000 -> {small:.3}s, 4000 -> {big:.3}s, ratio {:.1}",
        big / small
    );
    assert!(big / small < 8.0, "{small} {big}");
}

/// 08 ▸ Style guide: a remedy must be one the author can follow. A name the
/// module lacks is D-UNKNOWN-NAME at the `use`; beside a declaration of it,
/// D-MEMBER-TWICE also tells the author to write `platformer.nosuch`, which
/// names nothing (imports.rs:120-123).
#[test]
fn declared_and_imported_name_the_module_lacks_offers_no_qualified_form() {
    let src = "use std.platformer { nosuch }\nvar nosuch: u8 = 0\n";
    let got = all(src);
    assert!(
        got.iter().any(|d| d.starts_with("D-UNKNOWN-NAME")),
        "{got:#?}"
    );
    let ds = checked(src);
    assert!(
        ds.iter().all(|d| !d
            .remedy
            .as_deref()
            .unwrap_or("")
            .contains("platformer.nosuch")),
        "{:#?}",
        ds.iter()
            .map(|d| (d.message.clone(), d.remedy.clone()))
            .collect::<Vec<_>>()
    );
}

/// Rulings ▸ Forty-fifth round 2 (question 173): the typed index of an
/// array longer than 256 records is a `u16`, so storing one in a `u8` loses
/// bits. This pinned the `u8` built before.
#[test]
fn a_typed_index_of_an_array_longer_than_a_byte() {
    clean(
        "record Mob { hp: u8 }\nvar mobs: Mob[300]\nproc p() {\n  let i: mobs.Index = 299\n  let b: u16 = i\n  mobs[i].hp = 1\n}\n",
    );
    has(
        "record Mob { hp: u8 }\nvar mobs: Mob[300]\nproc p() {\n  let i: mobs.Index = 299\n  let b: u8 = i\n}\n",
        "D-NARROWING: assigning u16 (i) to u8 local b loses bits",
    );
}

// ---- event binders with the newly typed values ----------------------------------

#[test]
fn an_event_binder_takes_an_index_and_a_tile_kind() {
    clean(&with(
        "proc p() {\n  let i: foes.Index = 1\n  emit Hit(i, tile_at(level, 0, 0))\n}\nscene S {\n  on Hit(t, k) {\n    n = foes[t].hp\n    let j: foes.Index = t\n    settile(level, 0, 0, k)\n    g = k == ts.wall\n  }\n  yield\n}\nevent Hit(t: foes.Index, k: ts.Tile)\n",
    ));
}

/// 03 ▸ Arrays: "Every named array of records has a typed index". A scene
/// field is a named array; whether its `Index` is legal the design does not
/// say beyond that sentence. Either way the field is declared, and
/// symbols.rs:267-272 reports `squad is not declared` (the head of a
/// two-part written type must be a top-level name). May predate these
/// commits.
#[test]
fn a_scene_fields_typed_index() {
    let src = with(
        "scene S {\n  squad: Foe[3] = [Foe(name: \"a\", hp: 1), Foe(name: \"b\", hp: 1), Foe(name: \"c\", hp: 1)]\n  cur: squad.Index = 0\n  yield\n}\n",
    );
    let got = all(&src);
    assert!(
        got.iter().all(|d| !d.contains("squad is not declared")),
        "{got:#?}"
    );
}
