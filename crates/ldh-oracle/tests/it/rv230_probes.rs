//! Review rv230's probe of commit fae4b4a1 (F1): a record parameter whose
//! text field carries a `saved` var's value. The program built, and the two
//! executors' saves disagreed — the ROM held an empty `out` and `hp_out` 4
//! (the run's count) where the interpreter held `HERO` and 1 — because the
//! parameter's 2-leaf slot took the 131-leaf value's head. The lowering now
//! refuses the program by name at the argument (crates/ldh-lower/src/
//! calls.rs ▸ `store_args`), so both executors agree by running nothing, as
//! any by-name refusal.

use ldh_lower::LowerError;

/// The refusal's wording: the one a record field's store gives.
const NARROW: &str = "a saved text's glyphs into a narrower text place (05 ▸ Save/SRAM)";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wide_text_inside_a_record_parameter_is_refused_both_sides() {
    const NESTED: &str = r#"game Rv230Nested { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var saved_name: text = "HERO" saved
var out: text = "" saved
var hp_out: u8 = 0 saved
var ok: bool = false
proc take(n: N) {
  out = n.name
  hp_out = n.hp
  save(1)
}
scene S {
  save(0)
  saved_name = ""
  ok = restore(0)
  take(N(name: saved_name, hp: 1))
  wait 1
  loop { yield }
}
start S
"#;
    let parses = vec![ldh_syntax::check("rv230.ldh", NESTED)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "the program checks");
    match ldh_lower::lower(&checked) {
        Err(LowerError::Unsupported { what, at }) => {
            assert_eq!(what, NARROW);
            assert_eq!(at, "rv230.ldh:16", "named at the argument");
        }
        Err(LowerError::Internal(why)) => panic!("a compiler defect, not a refusal: {why}"),
        Err(e) => panic!("refused for another cause: {e}"),
        Ok(_) => panic!("a wide text inside a record parameter is cut to its head"),
    }
}

/// F2 end to end: a program that declares a `saved` text but never saves
/// builds no glyph table and no save code — the table's emission and the
/// colliding-code refusal are gated on the same fact (`Program::saves_code`)
/// — and both executors run it and agree. Its two scalars are 6400 apart,
/// so one Private Use code would spell both if a table existed.
#[test]
fn a_saved_text_that_never_saves_runs_on_both() {
    const NEVER: &str = r#"game Rv230Never { target: dmg, edition: 1, sram: 8192 }
var name: text = "\u{10000}\u{11900}" saved
scene S {
  text name at (0, 0)
  wait 1
  loop { yield }
}
start S
"#;
    // The premise: no save code, and so no table the collision could spoil.
    let parses = vec![ldh_syntax::check("rv230-never.ldh", NEVER)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "the program checks");
    let lir = ldh_lower::lower(&checked).expect("a never-saving program lowers");
    assert!(!lir.saves_code(), "its code saves nothing");
    let asm = ldh_gb::emit(&lir).expect("it emits");
    assert!(
        !asm.contains("SavGlyphs") && !asm.contains("SaveTable"),
        "no glyph table and no save record are emitted"
    );
    crate::rv114_probes::must_agree("rv230-never-saves", NEVER, &crate::rv114_probes::ticks(3));
}
