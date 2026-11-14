use ldh_fuzz::{Edit, MutationKind, Rng, edits, mutate, mutate_once};

/// Each edit of `kind` to `source` as (the text it replaces, its text).
fn pairs(source: &str, kind: MutationKind) -> Vec<(String, String)> {
    edits(source, kind)
        .into_iter()
        .map(|e| (source[e.start..e.end].to_owned(), e.text))
        .collect()
}

fn has(pairs: &[(String, String)], from: &str, to: &str) -> bool {
    pairs.iter().any(|(f, t)| f == from && t == to)
}

fn is_number(text: &str) -> bool {
    let t = text.strip_prefix('-').unwrap_or(text);
    let (tokens, errors) = ldh_syntax::lex(t);
    use ldh_syntax::TokenKind::*;
    errors.is_empty() && tokens.len() == 1 && matches!(tokens[0].kind, Int | Hex | Bin | Fixed)
}

#[test]
fn an_edit_replaces_its_bytes() {
    let e = Edit {
        kind: MutationKind::Literal,
        start: 4,
        end: 5,
        text: "300".into(),
    };
    assert_eq!(e.apply("let 5 = 1"), "let 300 = 1");
}

#[test]
fn a_literal_becomes_another_number_and_a_bool_its_opposite() {
    let src = "var x: u8 = 5\nlet b = true\n";
    let p = pairs(src, MutationKind::Literal);
    assert!(!p.is_empty());
    for (from, to) in &p {
        match from.as_str() {
            "5" => assert!(is_number(to) && to != "5", "{to}"),
            "true" => assert_eq!(to, "false"),
            other => panic!("edited {other:?}"),
        }
    }
    assert!(has(&p, "5", "256"), "an edge of u8's range");
    assert!(has(&p, "5", "-1"));
    assert!(
        p.iter().any(|(_, t)| t.contains('.')),
        "a fixed-point literal"
    );
}

#[test]
fn a_type_name_becomes_another() {
    let src = "var x: u8 = 5\nfn f(a: fx) -> bool { return a > 0 }\n";
    let p = pairs(src, MutationKind::Type);
    let types = [
        "u8", "i8", "u16", "i16", "u32", "i32", "fx", "px", "bool", "v2", "vel2",
    ];
    for (from, to) in &p {
        assert!(["u8", "fx", "bool"].contains(&from.as_str()), "{from}");
        assert!(types.contains(&to.as_str()) && to != from, "{to}");
    }
    assert!(has(&p, "u8", "i8") && has(&p, "fx", "px") && has(&p, "bool", "u8"));
}

#[test]
fn an_operator_becomes_another_of_its_family() {
    let src = "let y = a + b\nlet z = a < b\nlet w = -a\nx += 1\nlet q = c && d\n";
    let p = pairs(src, MutationKind::Operator);
    let numeric = [
        "+", "-", "*", "/", "%", "+%", "-%", "*%", "+|", "-|", "&", "|", "^", "<<", ">>",
    ];
    for (from, to) in &p {
        assert_ne!(from, to);
        match from.as_str() {
            "+" => assert!(numeric.contains(&to.as_str()), "{to}"),
            "<" => assert!(["<=", ">", ">=", "==", "!="].contains(&to.as_str()), "{to}"),
            "+=" => assert!(to.ends_with('='), "{to}"),
            "&&" => assert_eq!(to, "||"),
            other => panic!("edited {other:?}: a unary minus is no binary operator"),
        }
    }
    assert!(has(&p, "+", "*") && has(&p, "+", "+%") && has(&p, "+", "<<"));
    assert!(has(&p, "<", "==") && has(&p, "+=", "-=") && has(&p, "+=", "+|="));
}

#[test]
fn the_optional_forms_come_and_go() {
    let src = "actor K 8x8 {}\nfn f(a: K, b: u8?) -> u8 {\n  let c = a.x\n  let d = b ?? 1\n  let e = none\n  return d\n}\n";
    let p = pairs(src, MutationKind::Optional);
    assert!(has(&p, "K", "K?"), "a type made optional: {p:?}");
    assert!(has(&p, "?", ""), "an optional type made plain");
    assert!(has(&p, ".", "?."), "a field read through a chain");
    assert!(has(&p, "1", "none"), "a value made none");
    assert!(has(&p, "none", "0"), "none made a value");
    assert!(has(&p, "d", "d ?? 0"), "a default added");
    for (from, _) in &p {
        assert!(
            !["fn", "let", "return", "actor"].contains(&from.as_str()),
            "{from}"
        );
    }
}

#[test]
fn the_pool_forms_come_and_go() {
    let src = "actor Shot 8x8 {}\nactor Rock 8x8 {}\npool shots: Shot[4]\npool rocks: Rock[2] recycle\nproc fire(into: pool Shot) {\n  spawn Shot\n  spawn Rock in rocks\n}\n";
    let p = pairs(src, MutationKind::Pool);
    assert!(has(&p, "]", "] recycle"), "recycle added: {p:?}");
    assert!(has(&p, " recycle", ""), "recycle removed");
    assert!(has(&p, "Shot", "Shot in shots") && has(&p, "Shot", "Shot in rocks"));
    assert!(has(&p, " in rocks", ""), "a spawn's pool removed");
    assert!(
        has(&p, "Shot", "Rock"),
        "a pool's kind, or a pool parameter's, swapped"
    );
    assert!(has(&p, "Shot", "Actor"), "a pool parameter of any kind");
}

#[test]
fn a_value_is_wrapped_in_a_form_that_keeps_it() {
    let src = "let y = a + 1\n";
    let p = pairs(src, MutationKind::Wrap);
    assert!(!p.is_empty());
    for (from, to) in &p {
        assert!(from == "a" || from == "1", "{from}");
        assert!(to.contains(from.as_str()) && to != from, "{to}");
    }
    assert!(p.iter().any(|(_, t)| t.starts_with("max(")));
    assert!(p.iter().any(|(_, t)| t.starts_with("abs(")));
    assert!(p.iter().any(|(_, t)| t.contains(" as ")));
    assert!(has(&p, "a", "-a"));
}

#[test]
fn a_value_name_becomes_another_name_of_the_program() {
    let src = "var hp: u8 = 3\nvar mp: u8 = 4\nfn f() -> u8 { return hp }\n";
    let p = pairs(src, MutationKind::Name);
    assert!(has(&p, "hp", "mp"), "{p:?}");
    for (from, to) in &p {
        assert_eq!(
            from, "hp",
            "only a value's name is renamed, not a declaration's"
        );
        assert!(!ldh_syntax::is_reserved(to) && to != from, "{to}");
    }
}

#[test]
fn mutate_once_makes_one_of_the_edits() {
    let src = "var x: u8 = 5\nlet y = x + 2\n";
    for kind in [MutationKind::Literal, MutationKind::Operator] {
        let all = edits(src, kind);
        for seed in 0..10 {
            let (out, e) = mutate_once(src, kind, &mut Rng::new(seed)).expect("a site");
            assert!(all.contains(&e));
            assert_eq!(out, e.apply(src));
        }
    }
    assert_eq!(
        mutate_once(src, MutationKind::Pool, &mut Rng::new(0)),
        None,
        "no pool to mutate"
    );
}

#[test]
fn one_seed_gives_one_mutant() {
    let src = std::fs::read_to_string(super::corpus::root().join("fixtures/programs/pong.ldh"))
        .expect("pong");
    let a = mutate(&src, &mut Rng::new(11));
    let b = mutate(&src, &mut Rng::new(11));
    assert_eq!(a, b);
    assert!((1..=3).contains(&a.1.len()), "{} edits", a.1.len());
    assert_ne!(a.0, src);
    let outs: std::collections::HashSet<String> =
        (0..20).map(|s| mutate(&src, &mut Rng::new(s)).0).collect();
    assert!(outs.len() > 15, "{} distinct mutants of 20", outs.len());
}

#[test]
fn most_mutants_still_parse() {
    let seeds = super::corpus::seeds();
    let mut parsed = 0;
    let n = 300u64;
    for case in 0..n {
        let mut rng = Rng::for_case(5, case);
        let seed = &seeds[rng.below(seeds.len())];
        let (out, _) = mutate(&seed.source, &mut rng);
        if ldh_syntax::check("m.ldh", &out).errors().is_empty() {
            parsed += 1;
        }
    }
    // The seeds that parse themselves: the corpus holds a few that do not.
    assert!(parsed * 10 >= n * 6, "{parsed} of {n} mutants parse");
}
