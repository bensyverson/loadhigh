//! Review rv47's fixes beside its probes (rv47_probes.rs): `x is Q.v`
//! reported by one source under shadow mode (S3), and each caller of
//! chain_misuse.rs's guarded helper that the inventory marks non-typing
//! still reports D-OPTIONAL-RESULT in either build, so a gap in the
//! elaborator's cover would show under `--features ldh-check/core-typing`.

fn codes(src: &str) -> Vec<String> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn reports(src: &str, code: &str) {
    let d = codes(src);
    assert!(d.iter().any(|d| d.starts_with(code)), "want {code}: {d:?}");
}

const B: &str = "actor B 8x8 {\n  hp: u8 = 1\n  ok: bool = false\n  loop { yield }\n}\nvar b: B? = none\nvar x: u8 = 0\nvar w: u16 = 0\nvar flag: bool = false\n";

#[test]
fn an_is_test_of_another_union_is_reported() {
    let d = codes(
        "union P { A, B }\nunion Q { C, D }\nvar p: P = .A\nvar ok: bool = false\nproc go() {\n  ok = p is Q.C\n}\n",
    );
    let n = d
        .iter()
        .filter(|d| d.starts_with("D-TYPE-MISMATCH"))
        .count();
    assert_eq!(n, 1, "{d:?}");
}

#[test]
fn a_chain_in_a_template_hole_is_reported() {
    reports(
        &format!("{B}scene S {{\n  await say \"hp {{b?.hp}}\"\n}}\n"),
        "D-OPTIONAL-RESULT",
    );
}

#[test]
fn a_chain_cast_is_reported() {
    reports(
        &format!("{B}proc go() {{\n  w = b?.hp as u16\n}}\n"),
        "D-OPTIONAL-RESULT",
    );
}

#[test]
fn a_chain_as_a_for_loops_iterable_is_reported() {
    reports(
        &format!("{B}proc go() {{\n  for i in b?.hp {{ x = i }}\n}}\n"),
        "D-OPTIONAL-RESULT",
    );
}

#[test]
fn a_chain_as_a_condition_is_reported() {
    reports(
        &format!("{B}proc go() {{\n  if b?.ok {{ x = 1 }}\n}}\n"),
        "D-OPTIONAL-RESULT",
    );
}
