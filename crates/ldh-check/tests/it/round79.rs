//! Rulings ▸ Seventy-ninth round, in both checkers: a raster's name is an
//! ordinary top-level name and a raster cannot be indexed (1), and
//! `pool.first` is the pool's element made optional, the live member in the
//! lowest slot or `none` (2).

use super::core_elab_stmts::{DECLS, probe, typed};

/// Today's checker's errors after DECLS, as `CODE [text] message | remedy`
/// (the elaborator probe's format).
fn today(src: &str) -> Vec<String> {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            let at = src[d.primary.start..d.primary.end].trim();
            match d.remedy.as_deref() {
                Some(r) => format!("{} [{at}] {} | {r}", d.code.name(), d.message),
                None => format!("{} [{at}] {}", d.code.name(), d.message),
            }
        })
        .collect()
}

#[track_caller]
fn clean_in_both(src: &str) {
    let p = probe(src);
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "elaborator: {:?} {:?}\n{src}",
        p.diags,
        p.defects
    );
    let t = today(src);
    assert!(t.is_empty(), "today's checker: {t:?}\n{src}");
}

/// Both checkers give exactly `want`, and no defect.
#[track_caller]
fn both_give(src: &str, want: &[&str]) {
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert_eq!(p.diags, want, "elaborator:\n{src}");
    assert_eq!(today(src), want, "today's checker:\n{src}");
}

/// Both checkers give one diagnostic each, the same one, of `code`; no
/// defect. Returns it.
#[track_caller]
fn both_one(src: &str, code: &str) -> String {
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert_eq!(p.diags.len(), 1, "elaborator: {:?}\n{src}", p.diags);
    assert!(p.diags[0].starts_with(code), "elaborator: {:?}", p.diags);
    assert_eq!(today(src), p.diags, "today's checker:\n{src}");
    p.diags[0].clone()
}

// ---- 1: a raster cannot be indexed -------------------------------------------

const REMEDY: &str =
    "a raster band holds no values; index a table instead (CURVE[line], with let CURVE: u8[144])";

fn indexed(at: &str) -> String {
    format!(
        "D-TYPE-MISMATCH [road] expected an array in an index, found raster road ({at}) | {REMEDY}"
    )
}

/// 01's example as it stood: the band reads itself.
#[test]
fn a_band_indexing_itself_is_refused_in_both() {
    let src = "var sky_x: u8 = 0\nraster road scroll.x {\n  lines 0..16: 0\n  lines 16..48: sky_x\n  lines 48..144: road[line]\n}";
    both_give(src, &[&indexed("road")]);
}

/// Another band, and a scene's or a proc's body, index it no better.
#[test]
fn a_raster_indexed_anywhere_is_refused_in_both() {
    let band = "raster road scroll.x {\n  lines 0..144: 0\n}\n";
    for use_ in [
        "raster sky scroll.y {\n  lines 0..144: road[line]\n}",
        "proc p() {\n  x = road[0]\n}",
        "scene S {\n  raster road\n  x = road[1] + 1\n  loop { yield }\n}",
    ] {
        both_give(&format!("{band}{use_}"), &[&indexed("road")]);
    }
}

/// Written through as a place, `road[0] = 1`, it is no array either.
#[test]
fn a_raster_indexed_as_a_place_is_refused_in_both() {
    let src = "raster road scroll.x {\n  lines 0..144: 0\n}\nproc p() {\n  road[0] = 1\n}";
    both_give(src, &[&indexed("road")]);
}

/// A mistake inside the index is still reported, beside the raster's (the
/// elaborator's unknown name is its resolver's).
#[test]
fn a_rasters_index_is_still_typed_in_both() {
    let src = "raster road scroll.x {\n  lines 0..144: 0\n}\nproc p() {\n  x = road[nosuch]\n}";
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert_eq!(p.diags, [indexed("road")]);
    assert_eq!(p.earlier, ["D-UNKNOWN-NAME nosuch is not declared"]);
    let t = today(src);
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(t.contains(&indexed("road")), "{t:?}");
    assert!(
        t.iter().any(|d| d.starts_with("D-UNKNOWN-NAME [nosuch]")),
        "{t:?}"
    );
}

/// A local of the raster's name is what the index reads.
#[test]
fn a_local_named_as_a_raster_is_indexed_as_itself() {
    let src =
        "raster road scroll.x {\n  lines 0..144: 0\n}\nproc p(road: u8[2]) {\n  x = road[0]\n}";
    let p = probe(src);
    assert!(
        !p.diags.iter().any(|d| d.contains("raster road")),
        "{:?}",
        p.diags
    );
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert_eq!(today(src), p.diags);
}

/// The ruling's remedy: the band renamed, and `road` a per-line table.
#[test]
fn a_band_indexing_a_table_by_line_checks_in_both() {
    let src = "var sky_x: u8 = 0\nlet road: u8[144] = [for i in 0..144: 0]\nraster curve scroll.x {\n  lines 0..16: 0\n  lines 16..48: sky_x\n  lines 48..144: road[line]\n}\nscene Race {\n  raster curve\n  loop { yield }\n}";
    clean_in_both(src);
}

// ---- 2: pool.first -------------------------------------------------------------

const POOLS: &str = "protocol Projectile { vel: vel2 }\nactor Shot: Projectile 8x8 {\n  vel: vel2 = (0, 0)\n}\nactor Rock 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\npool rocks: Rock[2]\n";

/// `rocks.first` is a `Rock?`, kept and unwrapped by `if let`; its node is
/// the built-in `first` of the pool.
#[test]
fn a_pools_first_is_its_kind_made_optional() {
    let src = format!(
        "{POOLS}proc p() {{\n  let r: Rock? = rocks.first\n  if let k = r {{\n    k.hp = 2\n  }}\n}}"
    );
    clean_in_both(&src);
    let t = typed(&src);
    assert!(t.contains("first(rocks)"), "{t}");
}

/// Inferred, compared with `none`, unwrapped in place, and read through a
/// chain.
#[test]
fn a_pools_first_reads_as_an_optional_in_both() {
    for body in [
        "let r = rocks.first\n  if let k = r {\n    x = k.hp\n  }",
        "ok = rocks.first == none",
        "if let k = rocks.first {\n    kill k\n  }",
        "x = rocks.first?.hp ?? 0",
        "guard let k = rocks.first else {\n    return\n  }\n  x = k.hp",
    ] {
        clean_in_both(&format!("{POOLS}proc p() {{\n  {body}\n}}"));
    }
}

/// A pool parameter's `first`: `pool Rock` gives a `Rock?`, `pool
/// Projectile` a `Projectile?`.
#[test]
fn a_pool_parameters_first_is_its_element_made_optional() {
    clean_in_both(&format!(
        "{POOLS}proc p(into: pool Rock) {{\n  let r: Rock? = into.first\n  if let k = r {{\n    x = k.hp\n  }}\n}}\nproc q() {{\n  p(rocks)\n}}"
    ));
    clean_in_both(&format!(
        "{POOLS}proc p(into: pool Projectile) {{\n  let s: Projectile? = into.first\n  if let k = s {{\n    k.vel = (1, 1)\n  }}\n}}\nproc q() {{\n  p(shots)\n}}"
    ));
    clean_in_both(&format!(
        "{POOLS}proc p(into: pool Actor) {{\n  if let k = into.first {{\n    k.visible = false\n  }}\n}}\nproc q() {{\n  p(rocks)\n}}"
    ));
    // `into.first.hp` is unchecked through a parameter's too.
    both_one(
        &format!("{POOLS}proc p(into: pool Rock) {{\n  x = into.first.hp\n}}"),
        "D-OPTIONAL-UNCHECKED",
    );
}

/// Unwrapping follows the optional rules: a field read or a kill through
/// it is unchecked. (A plain `Rock` as its place, `let r: Rock =
/// rocks.first`, is the elaborator's defect for any optional reference
/// where a plain one is expected, part 12 Revision 37, which today's
/// checker does not judge; not this rule's.)
#[test]
fn a_pools_first_is_no_plain_reference() {
    both_one(
        &format!("{POOLS}proc p() {{\n  x = rocks.first.hp\n}}"),
        "D-OPTIONAL-UNCHECKED",
    );
    both_one(
        &format!("{POOLS}proc p() {{\n  kill rocks.first\n}}"),
        "D-OPTIONAL-UNCHECKED",
    );
}

/// The actors help page's loop (crates/ldh-help/text/topics/actors.md).
#[test]
fn the_actors_help_pages_first_checks_in_both() {
    clean_in_both(&format!(
        "{POOLS}scene Play {{\n  loop {{\n    let last: Shot? = shots.first\n    wait 30\n    if let s = last {{ s.visible = !s.visible }}\n  }}\n}}"
    ));
}
