//! The built-ins' types in the elaborator (rulings ▸ Sixty-second round
//! 1-6), the root `Actor` looks on a kind with no sprite (Sixty-first
//! round 2) and a ring method's call through a chain inside an expression
//! (Sixty-first round 4). Leaf GIji4V.

use ldh_check::core_lang::debug::{Probe, ProbeWant, Region, probe, probe_body, probe_in};

use super::core_elab_members::DECLS;

const MORE: &str = "actor Holder 8x8 {
  hist: ring<u8, 4> = []
  wait 1
}
var hb: Holder? = none
";

fn parsed(line: &str) -> [ldh_syntax::Parse; 1] {
    let s = format!("{DECLS}{MORE}{line}\n");
    let parses = [ldh_syntax::check("t.ldh", &s)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    parses
}

fn into(ty: &str, value: &str) -> Probe {
    probe(
        &parsed(&format!("var probe: {ty} = {value}")),
        ProbeWant::Declared,
        false,
    )
}

fn into_in(region: Region, ty: &str, value: &str) -> Probe {
    let files = parsed(&format!("var probe: {ty} = {value}"));
    probe_in(&files, ProbeWant::Declared, region)
}

fn codes(p: &Probe) -> Vec<String> {
    p.diags
        .iter()
        .map(|d| d.split(' ').next().unwrap_or("").to_owned())
        .collect()
}

fn clean(p: &Probe) -> bool {
    p.diags.is_empty() && p.defects.is_empty()
}

// ---- 1. `it`

#[test]
fn it_is_the_pools_element_inside_any_and_all() {
    for f in ["any", "all"] {
        let p = into("bool", &format!("{f}(foes_pool, it.speed > 0)"));
        assert!(clean(&p), "{f}: {:?} {:?}", p.diags, p.defects);
        assert!(
            p.expr.contains("it.speed") && p.expr.ends_with(": bool"),
            "{}",
            p.expr
        );
    }
    // A nested any/all that does not read `it` leaves the outer one's.
    let p = into(
        "bool",
        "any(foes_pool, it.speed > 0 && all(foes_pool, true))",
    );
    assert!(clean(&p), "{:?} {:?}", p.diags, p.defects);
    // Over a protocol's conformers (03:48), `it` is a reference of the
    // protocol (leaf NZfZoP; this pinned a defect until the set was built).
    let p = into("bool", "any(Hp, it.hp > 0)");
    assert!(clean(&p), "{:?} {:?}", p.diags, p.defects);
    assert!(p.expr.starts_with("any(Hp, (it.hp"), "{}", p.expr);
}

#[test]
fn it_outside_any_or_all_is_an_unknown_name() {
    assert_eq!(codes(&into("u8", "it.speed")), ["D-UNKNOWN-NAME"]);
}

#[test]
fn it_in_a_nested_any_or_all_is_refused() {
    let p = into("bool", "any(foes_pool, all(foes_pool, it.speed > 0))");
    assert_eq!(codes(&p), ["D-AMBIGUOUS-NAME"], "{:?}", p.diags);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
}

// ---- 2. `line`

#[test]
fn line_is_a_u8_in_a_raster_band() {
    let p = into_in(Region::Band, "u8", "foes[line]");
    assert!(clean(&p), "{:?} {:?}", p.diags, p.defects);
    assert_eq!(p.expr, "foes[line]: u8");
}

#[test]
fn line_outside_a_raster_band_is_refused() {
    assert_eq!(codes(&into("u8", "foes[line]")), ["D-UNKNOWN-NAME"]);
}

// ---- 3. `tear` and `lag`

#[test]
fn tear_and_lag_are_u16_counts_in_a_test() {
    for n in ["tear", "lag"] {
        let p = into_in(Region::Test, "u16", n);
        assert!(clean(&p), "{n}: {:?} {:?}", p.diags, p.defects);
        assert_eq!(p.expr, format!("{n}: u16"));
    }
}

#[test]
fn tear_and_lag_outside_a_test_are_test_only() {
    for n in ["tear", "lag"] {
        assert_eq!(codes(&into("u16", n)), ["D-TEST-ONLY"], "{n}");
    }
}

// ---- 4. `alive`

#[test]
fn alive_is_a_bool_member_only() {
    let p = into("bool", "one.alive");
    assert!(clean(&p), "{:?} {:?}", p.diags, p.defects);
    assert_eq!(p.expr, "one.alive: bool");
    // Bare, it names nothing: the resolver's D-UNKNOWN-NAME, no defect.
    let p = into("bool", "alive");
    assert!(
        p.defects.is_empty() && p.expr == "<unknown>",
        "{:?} {}",
        p.defects,
        p.expr
    );
}

// ---- 5. the non-values

#[test]
fn the_non_values_are_types_as_values() {
    for n in [
        "screen", "fixed", "bg", "oam", "held", "pressed", "released",
    ] {
        let p = into("bool", n);
        assert_eq!(codes(&p), ["D-TYPE-AS-VALUE"], "{n}: {:?}", p.diags);
        assert!(p.defects.is_empty(), "{n}: {:?}", p.defects);
    }
    // `reg` is no built-in: without `use std.hw.gb.reg` it names nothing,
    // the resolver's D-UNKNOWN-NAME, not the elaborator's (05 ▸ Hardware
    // access, Revision 4; review rv58 F4).
    let p = into("bool", "reg");
    assert!(p.diags.is_empty() && p.defects.is_empty(), "{p:?}");
}

#[test]
fn held_alone_is_worded_as_today() {
    let p = into("bool", "held");
    assert_eq!(
        p.diags,
        [
            "D-TYPE-AS-VALUE [held] held is a set of buttons, not a value | read one button of it, held.left"
        ]
    );
}

/// `bg.pal` stays a place of type `palette` (04:200): plain `bg` is no
/// value, its member is. (Green on the base, where `bg` was a defect; kept
/// beside the refusal above, which could reach it.)
#[test]
fn bg_pal_is_no_type_as_value() {
    let p = into("bool", "bg.pal");
    assert!(
        !codes(&p).contains(&"D-TYPE-AS-VALUE".to_owned()),
        "{:?}",
        p.diags
    );
}

// ---- 6. `oam.max_per_line`

#[test]
fn oam_max_per_line_is_an_integer_a_test_reads() {
    let p = into_in(Region::Test, "u8", "oam.max_per_line");
    assert!(clean(&p), "{:?} {:?}", p.diags, p.defects);
    assert_eq!(p.expr, "oam.max_per_line: u8");
    assert_eq!(codes(&into("u8", "oam.max_per_line")), ["D-TEST-ONLY"]);
    assert_eq!(
        codes(&into_in(Region::Test, "u8", "oam.drawn")),
        ["D-UNKNOWN-NAME"]
    );
}

// ---- Sixty-first round 2: a kind with no sprite has no look

#[test]
fn frame_anim_and_pal_on_a_spriteless_kind_are_errors() {
    for f in ["frame", "anim", "pal"] {
        let p = into("u8", &format!("one.{f}"));
        assert_eq!(
            codes(&p),
            ["D-UNKNOWN-NAME"],
            "{f}: {:?} {:?}",
            p.diags,
            p.defects
        );
        assert!(p.diags[0].contains("has no sprite"), "{:?}", p.diags);
        let w = probe_body(&parsed(&format!("proc probe() {{ one.{f} = one.{f} }}")));
        assert!(
            codes(&w).iter().all(|c| c == "D-UNKNOWN-NAME") && !w.diags.is_empty(),
            "{f} written: {:?} {:?}",
            w.diags,
            w.defects
        );
        // Named bare in the body of a kind with no sprite.
        let b = probe_body(&parsed(&format!(
            "actor Bare 8x8 {{\n  probe: u8 = {f}\n  wait 1\n}}"
        )));
        assert_eq!(
            codes(&b),
            ["D-UNKNOWN-NAME"],
            "{f} bare: {:?} {:?}",
            b.diags,
            b.defects
        );
    }
}

// ---- Sixty-first round 4: an effectful call after `?.` in an expression

#[test]
fn a_ring_call_through_a_chain_runs_only_when_present() {
    let p = into("u8", "hb?.hist.pop() ?? 0");
    assert!(clean(&p), "{:?} {:?}", p.diags, p.defects);
    assert!(p.expr.contains("chain ring.pop"), "{}", p.expr);
    // Its value is a chain's optional value, as any chain's.
    assert_eq!(codes(&into("u8", "hb?.hist.pop()")), ["D-OPTIONAL-RESULT"]);
}
