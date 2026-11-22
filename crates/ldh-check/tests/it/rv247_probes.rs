//! Review rv247's probes of D-TARGETS-SHAPE's second wording (commit
//! 36295c01, elab/moved_forms.rs ▸ targets_shape): 04 §9 takes an array
//! of records with `name: text` and `hp: u8`; every such list must stay
//! clean wherever it comes from, and every other list must be refused
//! once, by name.

fn errors(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

const FOE: &str = "record Foe { name: text, hp: u8 }\n\
                   table foes_t: Foe (name, hp) {\n  A: \"A\" 1\n  B: \"B\" 2\n}\n\
                   let foes_l: Foe[2] = [Foe(name: \"A\", hp: 1), Foe(name: \"B\", hp: 0)]\n\
                   var foes_v: Foe[2]\n";

fn task(list: &str) -> String {
    format!("{FOE}task t() {{\n  let c = await menu targets {list}\n}}\n")
}

#[test]
fn rv247_every_array_of_target_records_is_clean() {
    for list in ["foes_v", "foes_l", "foes_t", "(foes_v)"] {
        assert_eq!(errors(&task(list)), Vec::<String>::new(), "{list}");
    }
    // A parameter.
    let src = format!("{FOE}task p(xs: Foe[2]) {{\n  let c = await menu targets xs\n}}\n");
    assert_eq!(errors(&src), Vec::<String>::new());
}

#[test]
fn rv247_other_lists_are_refused_once_by_name() {
    let cases = [
        ("var xs: u8[3]\n", "xs", "an array of u8"),
        (
            "record R { name: text, hp: u8 }\nvar r: R\n",
            "r",
            "of type R",
        ),
        (
            "actor Bat 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\nvar o: Bat?[2]\n",
            "o",
            "an array of Bat?",
        ),
    ];
    for (decl, list, got) in cases {
        let src = format!("{decl}task t() {{\n  let c = await menu targets {list}\n}}\n");
        let errs = errors(&src);
        let shape: Vec<_> = errs
            .iter()
            .filter(|e| e.starts_with("D-TARGETS-SHAPE"))
            .collect();
        assert_eq!(shape.len(), 1, "{list}: {errs:?}");
        assert!(shape[0].contains(got), "{list}: {errs:?}");
    }
}
