//! The elaborator's member reads, optional links, indexes and casts
//! (design part 12 ▸ The core language, Expressions), over a probe
//! (core_lang/elab/debug.rs): the value of the last top-level `let`/`var
//! probe`, checked under one want.

use ldh_check::core_lang::debug::{Probe, ProbeWant, probe};

/// Declarations every probe here can name. `one` and `hp` have no
/// initializer: `none` is neither a `Walker` nor an `Hp` (03 ▸ Optional
/// references, line 41), and the elaborator refuses `= none` there.
pub(crate) const DECLS: &str = "record Foe { hp: u8, atk: u8 }
record Box2 { foe: Foe, xs: u8[3] }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
  BAT: 3 9
}
enum Mood { calm, mad }
union Act { Idle, Move(by: i8), Hit(dmg: u8, crit: bool) }
protocol Hp { let hp: u8 }
actor Walker: Hp 8x8 {
  hp: u8 = 3
  wait 1
}
pool foes_pool: Runner[4]
actor Runner 8x8 {
  speed: u8 = 1
  wait 1
}
var foes: u8[4] = [0, 0, 0, 0]
var big: u8[300] = [for i in 0..300: 0]
var b: u8 = 0
var w: u16 = 0
var s: i8 = 0
var f: fx = 0.0
var p: px = 0.0
var ok: bool = false
var v: v2 = (0, 0)
var vel: vel2 = (0, 0)
var bx: Box2 = Box2(foe: Foe(hp: 1, atk: 2), xs: [1, 2, 3])
var row: foe_kinds.Row = .SLIME
var ix: foes.Index = 0
var mood: Mood = .calm
var act: Act = .Idle
var wk: Walker? = none
var one: Walker
var hp: Hp
var q: ring<u8, 4> = []
";

pub(crate) fn run(line: &str, want: ProbeWant) -> Probe {
    let src = format!("{DECLS}{line}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    probe(&parses, want, false)
}

/// `var probe: <ty> = <value>` under its annotation: the typed expression,
/// asserting no diagnostic and no defect.
pub(crate) fn clean(ty: &str, value: &str) -> String {
    let p = run(&format!("var probe: {ty} = {value}"), ProbeWant::Declared);
    assert!(p.diags.is_empty(), "{ty} = {value}: {:?}", p.diags);
    assert!(p.defects.is_empty(), "{ty} = {value}: {:?}", p.defects);
    p.expr
}

/// The probe's one diagnostic, asserting its value is Unknown.
pub(crate) fn refused(ty: &str, value: &str) -> String {
    let p = run(&format!("var probe: {ty} = {value}"), ProbeWant::Declared);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.expr, "<unknown>", "{ty} = {value}");
    assert_eq!(p.diags.len(), 1, "{ty} = {value}: {:?}", p.diags);
    p.diags[0].clone()
}

/// The probe's one diagnostic, asserting its value is an Error node of
/// type `ty`: a call or construction whose argument was refused keeps its
/// declared type (review rv77a F2), as a cast's target does.
pub(crate) fn refused_keeping(ty: &str, value: &str) -> String {
    let p = run(&format!("var probe: {ty} = {value}"), ProbeWant::Declared);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.expr, format!("<error>: {ty}"), "{ty} = {value}");
    assert_eq!(p.diags.len(), 1, "{ty} = {value}: {:?}", p.diags);
    p.diags[0].clone()
}

/// The probe under `Nothing`, settled: its expression, asserting no defect.
pub(crate) fn settled(value: &str) -> Probe {
    let p = run(&format!("let probe = {value}"), ProbeWant::Settled);
    assert!(p.defects.is_empty(), "{value}: {:?}", p.defects);
    p
}

#[test]
fn a_field_of_a_record_vector_or_row_is_read_by_its_index() {
    assert_eq!(clean("u8", "bx.foe.hp"), "bx.foe.hp: u8");
    assert_eq!(clean("px", "v.x"), "v.x: px");
    assert_eq!(clean("fx", "vel.y"), "vel.y: fx");
    assert_eq!(clean("u8", "row.atk"), "row.atk: u8");
    assert_eq!(clean("u8", "foe_kinds.BAT.hp"), "foe_kinds.BAT.hp: u8");
}

#[test]
fn a_field_a_type_lacks_is_d_unknown_name_named_by_the_type() {
    let d = refused("u8", "bx.foe.hq");
    assert!(d.starts_with("D-UNKNOWN-NAME [hq]"), "{d}");
    assert!(d.contains("Foe.hq"), "{d}");
    assert!(d.contains("Foe.hp"), "{d}");
    let d = refused("px", "v.z");
    assert!(d.contains("v2.z"), "{d}");
}

#[test]
fn an_arrays_len_is_a_constant_of_the_smallest_type_holding_it() {
    assert_eq!(clean("u8", "foes.len"), "4u8: u8");
    assert_eq!(clean("u16", "big.len"), "300u16: u16");
    assert_eq!(clean("u8", "foe_kinds.len"), "2u8: u8");
    let d = refused("u8", "foes.size");
    assert!(d.contains("foes.size"), "{d}");
}

#[test]
fn a_declarations_member_is_an_enum_member_a_bare_variant_or_a_row() {
    assert_eq!(clean("Mood", "Mood.mad"), "Mood.mad: Mood");
    assert_eq!(clean("Act", "Act.Idle"), "Act.Idle: Act");
    assert_eq!(
        clean("foe_kinds.Row", "foe_kinds.SLIME"),
        "foe_kinds.SLIME: foe_kinds.Row"
    );
    let d = refused("Mood", "Mood.glad");
    assert!(d.starts_with("D-UNKNOWN-NAME [glad]"), "{d}");
    let d = refused("foe_kinds.Row", "foe_kinds.RAT");
    assert!(d.contains("foe_kinds.RAT"), "{d}");
}

#[test]
fn a_single_kinds_field_reads_through_its_one_live_slot() {
    assert_eq!(clean("u8", "Walker.hp"), "Walker.hp: u8");
    assert_eq!(clean("bool", "Walker.alive"), "Walker.alive: bool");
    assert_eq!(clean("bool", "one.alive"), "one.alive: bool");
    let d = refused("u8", "Runner.speed");
    assert!(d.starts_with("D-NOT-SINGLE-KIND"), "{d}");
}

#[test]
fn a_button_of_a_set_is_a_bool() {
    assert_eq!(clean("bool", "held.a"), "held.a: bool");
    let d = refused("bool", "pressed.x");
    assert!(d.contains("pressed.x"), "{d}");
}

#[test]
fn an_enum_or_union_alone_is_d_type_as_value() {
    let d = refused("Mood", "Mood");
    assert!(d.starts_with("D-TYPE-AS-VALUE"), "{d}");
}

#[test]
fn a_link_is_optional_and_used_up_where_it_stands() {
    let p = settled("wk?.hp ?? 0");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert_eq!(p.expr, "(wk?.hp ?? 0u8): u8");
    // Stored, it is fit's D-OPTIONAL-RESULT.
    let d = refused("u8", "wk?.hp");
    assert!(d.starts_with("D-OPTIONAL-RESULT"), "{d}");
}

#[test]
fn a_link_on_what_cannot_be_none_is_d_never_none() {
    let p = run("var probe: u8 = bx?.foe.hp", ProbeWant::Declared);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags[0].starts_with("D-NEVER-NONE [?.]"), "{:?}", p.diags);
    assert!(p.diags[0].contains(" fix: ."), "{:?}", p.diags);
    // The link still starts a chain, so `.hp` after it is optional, as
    // today (optional_chain.rs ▸ chain_member).
    assert!(p.diags[1].starts_with("D-OPTIONAL-RESULT"), "{:?}", p.diags);
    let p = run("var probe: Foe = bx?.foe", ProbeWant::Declared);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert_eq!(p.expr, "bx.foe: Foe");
}

#[test]
fn a_coalesce_takes_the_value_type_and_holds_its_default_to_it() {
    assert_eq!(clean("u8", "wk?.hp ?? b"), "(wk?.hp ?? b): u8");
    let d = refused("u8", "wk?.hp ?? 300");
    assert!(d.starts_with("D-LITERAL-RANGE [300]"), "{d}");
    // A default that is itself a chain keeps the whole optional, which
    // its own `??` must end.
    assert_eq!(
        clean("u8", "wk?.hp ?? wk?.hp ?? 1"),
        "(wk?.hp ?? (wk?.hp ?? 1u8)): u8"
    );
    // `rand`'s bounds take the value type as any default does.
    assert_eq!(
        clean("u8", "wk?.hp ?? rand(1, 6)"),
        "(wk?.hp ?? rand(1u8, 6u8)): u8"
    );
    let d = refused("u8", "wk?.hp ?? wk?.hp");
    assert!(d.starts_with("D-OPTIONAL-RESULT"), "{d}");
}

#[test]
fn a_coalesce_on_what_cannot_be_none_is_d_never_none() {
    let p = run("var probe: u8 = b ?? 1", ProbeWant::Declared);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(p.diags[0].starts_with("D-NEVER-NONE [??]"), "{:?}", p.diags);
    assert!(p.diags[0].ends_with(" fix: "), "{:?}", p.diags);
    assert_eq!(p.expr, "b: u8");
}

#[test]
fn an_index_is_an_integer_and_a_constant_one_must_be_inside_the_array() {
    assert_eq!(clean("u8", "foes[b]"), "foes[b]: u8");
    assert_eq!(clean("u8", "foes[ix]"), "foes[ix]: u8");
    assert_eq!(clean("u8", "foes[2]"), "foes[2u8]: u8");
    assert_eq!(clean("u8", "bx.xs[s]"), "bx.xs[s]: u8");
    // A refused index is an Error node, and the element keeps its type,
    // which does not depend on the index, so what meets it is judged (part
    // 12 ▸ Unknown is poison; review rv76 F4); the read was Unknown.
    let refused_index = |value: &str| {
        let p = run(&format!("var probe: u8 = {value}"), ProbeWant::Declared);
        assert!(p.defects.is_empty(), "{:?}", p.defects);
        assert_eq!(p.expr, "foes[<error>]: u8", "{value}");
        assert_eq!(p.diags.len(), 1, "{value}: {:?}", p.diags);
        p.diags[0].clone()
    };
    let d = refused_index("foes[4]");
    assert!(d.starts_with("D-LITERAL-RANGE [4]"), "{d}");
    assert!(d.contains("use an index from 0 to 3"), "{d}");
    let d = refused_index("foes[f]");
    assert!(d.starts_with("D-TYPE-MISMATCH [f]"), "{d}");
    assert!(d.contains("an index of foes"), "{d}");
    let d = refused_index("foes[row]");
    assert!(d.contains("expected foes.Index"), "{d}");
}

#[test]
fn a_literal_cast_is_judged_against_its_target() {
    assert_eq!(clean("u16", "300 as u16"), "300u16: u16");
    assert_eq!(clean("i8", "-1 as i8"), "-1i8: i8");
    assert_eq!(clean("u8", "~0 as u8"), "255u8: u8");
    assert_eq!(clean("u8", "300 as! u8"), "44u8: u8");
    let d = refused("u8", "300 as u8");
    assert!(d.starts_with("D-LITERAL-RANGE [300]"), "{d}");
    assert!(d.contains("write as! u8 to take the low bits"), "{d}");
}

#[test]
fn a_typed_cast_is_a_conversion_node_naming_its_kind() {
    assert_eq!(clean("u8", "w as u8"), "as<u8>(w): u8");
    assert_eq!(clean("u8", "ok as u8"), "as.bool_int<u8>(ok): u8");
    assert_eq!(clean("u8", "mood as u8"), "as.tag_int<u8>(mood): u8");
    assert_eq!(clean("Mood", "b as Mood"), "as.int_enum<Mood>(b): Mood");
    assert_eq!(
        clean("foes.Index", "b as foes.Index"),
        "as.int_index<foes.Index>(b): foes.Index"
    );
    assert_eq!(clean("Foe", "row as Foe"), "row_record<Foe>(row): Foe");
    // A bool casts straight to fixed point, 0 or 1 (Ben's ruling of
    // 2026-11-13; design part 03 ▸ Numbers).
    assert_eq!(clean("fx", "ok as fx"), "as.bool_fixed<fx>(ok): fx");
    assert_eq!(clean("px", "ok as px"), "as.bool_fixed<px>(ok): px");
    assert_eq!(clean("px", "ok as! px"), "as!.bool_fixed<px>(ok): px");
    assert_eq!(
        clean("fx", "(b < 3) as fx"),
        "as.bool_fixed<fx>((b < 3u8 : u8)): fx"
    );
    let d = refused("u16", "wk?.hp as u16");
    assert!(d.starts_with("D-OPTIONAL-RESULT"), "{d}");
    assert!(d.contains("converted with as"), "{d}");
}

/// Each form recurses once per nesting level, which the desugarer bounds
/// (expr.rs ▸ MAX_EXPR_DEPTH, 256): at that depth the elaborator stays
/// within a test thread's stack.
#[test]
fn the_new_forms_nested_to_the_depth_limit_stay_within_the_stack() {
    let n = 250;
    let coalesce = format!("{}0", "wk?.hp ?? ".repeat(n));
    let p = run(&format!("var probe: u8 = {coalesce}"), ProbeWant::Declared);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    // A parenthesized cast counts more than one level (250 of them are
    // D-NESTING-TOO-DEEP), so half as many.
    let casts = format!("{}b{}", "(".repeat(n / 2), " as u8)".repeat(n / 2));
    let p = run(&format!("var probe: u8 = {casts}"), ProbeWant::Declared);
    assert!(p.defects.is_empty() && p.diags.is_empty(), "{:?}", p.diags);
    let index = format!("{}b{}", "foes[".repeat(n), "]".repeat(n));
    let p = run(&format!("var probe: u8 = {index}"), ProbeWant::Declared);
    assert!(p.defects.is_empty() && p.diags.is_empty(), "{:?}", p.diags);
    let abs = format!("{}s{}", "abs(".repeat(n), ")".repeat(n));
    let p = run(&format!("var probe: i8 = {abs}"), ProbeWant::Declared);
    assert!(p.defects.is_empty() && p.diags.is_empty(), "{:?}", p.diags);
}
