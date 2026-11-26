//! Leaf 16wyem: a construct the backend does not lower, met inside a
//! routine that another file (or a std module, whose lines have no `.ldh`
//! name) defines, is reported with where the program calls it from, so a
//! reader finds the call without bisecting the program.

fn refusal(files: &[(&str, &str)]) -> String {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, text)| ldh_syntax::check(name, text))
        .collect();
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "does not check");
    match ldh_lower::lower(&checked) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("lowered"),
    }
}

const LIB: &str = "var cells: u8[4]\nproc poke(i: u32) {\n  cells[i] = 1\n}\n";
const MAIN: &str = "game W { target: dmg, edition: 1 }\nvar n: u32 = 0\nscene S {\n  every frame {\n    poke(n)\n  }\n  loop { yield }\n}\nstart S\n";

#[test]
fn a_refusal_in_a_routine_of_another_file_names_the_call() {
    let e = refusal(&[("main.ldh", MAIN), ("lib.ldh", LIB)]);
    assert!(e.starts_with("lib.ldh:3 (called from main.ldh:5): "), "{e}");
    assert!(e.contains("an index wider than a u16"), "{e}");
}

#[test]
fn a_refusal_in_a_routine_of_the_calling_file_adds_no_call() {
    let both = format!("{MAIN}{LIB}");
    let e = refusal(&[("main.ldh", &both)]);
    assert!(e.contains("an index wider than a u16"), "{e}");
    assert!(!e.contains("called from"), "{e}");
}
