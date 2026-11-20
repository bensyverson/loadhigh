//! Review rv184's probes of a486018f: D-EVENT-CYCLE through defaults that
//! nest (a default spawning a kind whose default emits).

fn codes(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

const HEAD: &str = "game T { target: dmg, edition: 1 }\nvar got: u8 = 0\nvar go: bool = false\n";

#[test]
fn rv184_a_handler_spawning_a_kind_whose_default_spawns_an_emitter_is_a_cycle() {
    let src = format!(
        "{HEAD}proc p() -> u8 {{\n  if go {{\n    emit ping\n  }}\n  return 1\n}}\nactor K 8x8 {{\n  w: u8 = p()\n  loop {{ yield }}\n}}\npool ks: K[2]\nproc mk() -> u8 {{\n  spawn K in ks\n  return 1\n}}\nactor M 8x8 {{\n  m: u8 = mk()\n  loop {{ yield }}\n}}\npool ms: M[2]\nscene S {{\n  on ping {{\n    spawn M in ms\n  }}\n  got = p()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert!(
        codes(&src).iter().any(|c| c == "D-EVENT-CYCLE"),
        "{:?}",
        codes(&src)
    );
}

#[test]
fn rv184_a_handler_spawning_a_kind_whose_default_builds_an_emitting_record_is_a_cycle() {
    let src = format!(
        "{HEAD}proc p() -> u8 {{\n  if go {{\n    emit ping\n  }}\n  return 1\n}}\nrecord R {{ a: u8 = p(), b: u8 = 0 }}\nfn rb(r: R) -> u8 {{\n  return r.b\n}}\nactor K 8x8 {{\n  w: u8 = rb(R(b: 2))\n  loop {{ yield }}\n}}\npool ks: K[2]\nscene S {{\n  on ping {{\n    spawn K in ks\n  }}\n  got = p()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert!(
        codes(&src).iter().any(|c| c == "D-EVENT-CYCLE"),
        "{:?}",
        codes(&src)
    );
}
