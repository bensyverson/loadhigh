//! At power-on each used std module's `var`s start before the program's,
//! a module after the modules it uses (rulings ▸ Hundred-fifth round 1;
//! 04 ▸ Power-on), so a program `var` may read a std `var` in its start,
//! and D-VAR-NOT-STARTED does not refuse it. The typed AST numbers the
//! std modules' files in that order after the program's.

use super::rv101_probes::diags_files;

const HEAD: &str = "game G { target: dmg, edition: 1 }\nuse std.sound\n";
const TAIL: &str = "scene Room {\n  loop { yield }\n}\nstart Room\n";

fn errors(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{HEAD}{decls}{TAIL}"))])
        .iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

/// Green on its first run: the checker never counted a std `var` among
/// the program's, so it pins the rule rather than a change.
#[test]
fn a_program_var_reading_a_std_var_in_its_start_is_clean() {
    assert_eq!(
        errors("var m: u8 = sound.mix_master\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        errors("fn mm() -> u8 {\n  return sound.mix_master\n}\nvar m: u8 = mm()\n"),
        Vec::<String>::new()
    );
    // A program `var` of the std `var`'s bare name, declared after, is
    // another `var`: the read is still the std one's.
    assert_eq!(
        errors("var m: u8 = sound.mix_master\nvar mix_master: u8 = 3\n"),
        Vec::<String>::new()
    );
}

/// A module after the modules it uses: std.sequencer uses std.sound, so
/// std.sound's file comes first, whatever the modules' names.
#[test]
fn std_files_are_numbered_in_dependency_order() {
    let src = "game G { target: dmg, edition: 1 }\nuse std.sequencer\nscene Room {\n  loop { yield }\n}\nstart Room\n";
    let files = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&files);
    let n = files.len() as u32;
    let name = |i: u32| {
        checked
            .program
            .std_source(ldh_ir::ast::FileId(n + i))
            .map(|(name, _)| name)
    };
    assert_eq!(
        [name(0), name(1), name(2)],
        [Some("sound"), Some("sequencer"), None]
    );
}
