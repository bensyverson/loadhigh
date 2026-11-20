//! Std module members in the typed AST (03 ▸ How `use std.m` resolves;
//! leaf Gq9lnJ): an embedded module's declarations merge into the
//! program's under their qualified names (`sound.stop`), each with its own
//! file id after the program's files, its bodies elaborated in the
//! module's own namespace; a program's `m.f(…)`, `m.R(…)`, `m.CONST` and
//! imported `f(…)` name them.

use ldh_ir::ast::FileId;

use super::core_elab_stmts::typed;

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn a_std_proc_called_as_a_statement_is_typed() {
    let t = typed("use std.sound\nproc go() {\n  sound.stop(.wave)\n}");
    has(&t, "sound.stop(sound.Voice.wave)");
}

#[test]
fn a_std_fn_called_in_an_expression_is_typed() {
    let t = typed("use std.sound\nproc go() {\n  w = sound.pitch(60)\n}");
    has(&t, "w = fn sound.pitch(60u8, default(sound.pitch.fine))");
}

#[test]
fn a_std_record_constructed_and_written_as_a_type_is_typed() {
    let t = typed("use std.sound\nvar tone: sound.Tone = sound.Tone(length: 3)");
    has(
        &t,
        "var tone: sound.Tone = sound.Tone { duty: default(sound.Tone.duty)",
    );
}

#[test]
fn a_std_constant_is_read_by_its_qualified_name() {
    let t = typed("use std.sound\nproc go() {\n  x = sound.P2\n}");
    has(&t, "x = sound.P2");
}

#[test]
fn an_imported_std_proc_is_called_bare() {
    let t = typed("use std.sound { stop }\nproc go() {\n  stop(.wave)\n}");
    has(&t, "sound.stop(sound.Voice.wave)");
}

#[test]
fn a_std_callable_keeps_its_body_and_its_own_file() {
    let src = "use std.sound\nproc go() {\n  sound.stop(.wave)\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let typed = ldh_check::check(&parses)
        .runnable()
        .cloned()
        .expect("a typed AST");
    let stop = typed
        .callables
        .iter()
        .find(|c| c.name == "sound.stop")
        .expect("sound.stop in the program");
    assert_eq!(stop.origin.file, FileId(1));
    // Its `if` zeroing the wave's volume byte, then the mark (05 ▸ The module, Revision 36).
    assert_eq!(stop.body.block.len(), 2, "{stop:?}");
    let image = typed
        .globals
        .iter()
        .find(|g| g.name == "sound.image")
        .expect("sound.image");
    assert_eq!(image.origin.file, FileId(1));
    let tone = typed
        .records
        .iter()
        .find(|r| r.name == "sound.Tone")
        .expect("sound.Tone");
    assert_eq!(tone.origin.file, FileId(1));
    assert!(tone.fields[1].default.is_some(), "{tone:?}");
}

#[test]
fn a_std_module_using_another_is_typed_with_both() {
    // std.sequencer uses std.sound: its `sound.pulse` is the program's
    // `sound.pulse`, one instance (rulings ▸ Sixty-seventh round 8), in
    // sound's file before sequencer's, a module after the modules it uses
    // (rulings ▸ Hundred-fifth round 1).
    let src = "use std.sequencer\nvar x: u8 = 0\nproc go() {\n  x = 0\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let p = ldh_check::core_lang::debug::elaborated(&parses);
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    let typed = ldh_check::check(&parses)
        .runnable()
        .cloned()
        .expect("a typed AST");
    for (name, file) in [("sound.pulse", 1), ("sequencer.tone", 2)] {
        let c = typed
            .callables
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("{name} in the program"));
        assert_eq!(c.origin.file, FileId(file), "{name}");
        assert!(!c.body.block.is_empty(), "{name}");
    }
}
