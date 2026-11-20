//! Review rv103: probes of f39d01b5 (held_union's worklist, the binder
//! memo, the dialog choice's array rule, collection_compare.rs). Each test
//! here is red against f39d01b5.

use super::rv101_probes::{all, scene};

/// F1: rulings ▸ Eighty-eighth round 16 (question 547): `==` on a record
/// holding a ring field stays refused, as 04 §6's record row ("every field
/// comparable") already read; held_union looks only for a union, so it
/// checks clean, directly, nested, and through an actor's chain.
#[test]
fn f1_a_record_holding_a_ring_field_is_refused() {
    let cases = [
        scene(
            "record R { n: u8, q: ring<u8, 2> }\nvar p: R = R(n: 1, q: [])\n",
            "  b = p == p",
        ),
        scene(
            "record A { q: ring<u8, 2> }\nrecord R { n: u8, a: A }\nvar p: R = R(n: 1, a: A(q: []))\n",
            "  b = p != p",
        ),
        "record R { n: u8, q: ring<u8, 2> }\nactor K 8x8 {\n  r: R = R(n: 1, q: [])\n  loop { yield }\n}\nvar k: K? = none\nvar b: bool = false\nscene S {\n  b = k?.r == k?.r\n  loop { yield }\n}\n".to_owned(),
    ];
    for src in cases {
        let got = all(&src);
        assert_eq!(got.len(), 1, "{src}{got:#?}");
    }
}

/// F3: an array literal of implicit members beside an array of a union
/// takes no type from its partner, as `a == .On` does, so the comparison
/// is two D-ANNOTATION-NEEDED and not the D-UNION-EQUALITY it is.
#[test]
fn f3_an_array_literal_beside_an_array_of_unions_is_one_union_equality() {
    let got = all(&scene(
        "union M { On, Off }\nvar p: M[2] = [.On, .Off]\n",
        "  b = p == [.On, .Off]",
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("D-UNION-EQUALITY"), "{got:#?}");
}

fn chain_compares(depth: usize, compares: usize) -> String {
    let mut decls = String::from("record R0 { m: u8 }\n");
    for i in 1..depth {
        decls.push_str(&format!("record R{i} {{ r: R{} }}\n", i - 1));
    }
    decls.push_str(&format!("var p: R{}\n", depth - 1));
    let stmts: String = (0..compares).map(|_| "  b = p == p\n").collect();
    scene(&decls, &stmts)
}

fn time(src: &str) -> u128 {
    let p = ldh_syntax::check("t.ldh", src);
    let t = std::time::Instant::now();
    let _ = ldh_check::check(&[p]);
    t.elapsed().as_millis()
}

/// F2: record_union_compared runs held_union afresh at every `==` of two
/// records, walking every record the type reaches, so N comparisons of a
/// record reaching N records grow quadratically (debug, Apple M1: 1000 x
/// 1000 2.2 s, 2000 x 2000 9.1 s, 4000 x 4000 33.4 s; `sample` puts 99% of
/// the time in held_union's HashSet). Four times the input may take at
/// most eight times as long.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_timing_rv103_record_compares_over_a_deep_record_graph_are_linear() {
    let small = time(&chain_compares(500, 500)).max(20);
    let big = time(&chain_compares(2000, 2000));
    eprintln!("500 x 500: {small} ms, 2000 x 2000: {big} ms");
    assert!(big <= small * 8, "{small} ms at 500, {big} ms at 2000");
}
