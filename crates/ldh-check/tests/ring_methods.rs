//! A ring method that changes its ring is a write (03 ▸ ring, 03 ▸
//! Parameters): D-PARAM-READONLY on a read-only parameter, and an unplaced
//! write in a fn when the receiver cannot be placed (review of a05d2be,
//! F1, F2 and F5, beyond the reviewer's probes).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<(String, u32, u32, String)> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            let (l, c) = (d.primary.line, d.primary.col);
            (d.code.name().to_owned(), l, c, d.message.clone())
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[test]
fn popping_a_read_only_ring_parameter_in_an_expression_is_refused() {
    let src = "fn w(h: ring<u8, 4>) -> u8 {\n  let t = h.pop() else {\n    return 0\n  }\n  return t\n}\n";
    let got = diags(src);
    assert!(
        got.iter().any(|(c, l, k, m)| c == "D-PARAM-READONLY"
            && *l == 2
            && *k == 11
            && m.contains("it writes h")),
        "{got:#?}"
    );
}

#[test]
fn clearing_a_read_only_record_parameters_ring_names_the_ring() {
    let src = "record R { h: ring<u8, 4> }\nproc w(r: R) {\n  r.h.clear()\n}\n";
    let got = diags(src);
    assert!(
        got.iter().any(|(c, l, k, m)| c == "D-PARAM-READONLY"
            && *l == 3
            && *k == 3
            && m.contains("it writes r.h")),
        "{got:#?}"
    );
}

#[test]
fn pushing_onto_an_inout_ring_parameter_is_accepted() {
    clean("proc w(inout h: ring<u8, 4>) {\n  h.push(1)\n}\n");
}

#[test]
fn reading_a_read_only_ring_parameters_size_is_accepted() {
    clean("fn w(h: ring<u8, 4>) -> u8 {\n  return h.size()\n}\n");
}

#[test]
fn pushing_onto_an_actors_ring_through_a_read_only_reference_is_accepted() {
    clean(
        "actor K 8x8 {\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nproc w(k: K) {\n  k.trail.push(1)\n}\n",
    );
}

#[test]
fn a_fn_reading_a_rings_size_through_a_computed_receiver_is_pure() {
    clean(
        "actor K 8x8 {\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nfn w(a: K, b: K, c: bool) -> u8 {\n  return (if c { a } else { b }).trail.size()\n}\n",
    );
}
