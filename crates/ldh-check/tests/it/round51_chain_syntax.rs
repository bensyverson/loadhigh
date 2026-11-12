//! Rulings ▸ Fifty-first round 12 to 16: ldh-syntax parses `?.` and `??`
//! (leaf 5cLxUf), and until leaf 5MZetN types them the checker treats each
//! as Unknown with no diagnostic of its own, checking only the operands
//! (src/optional_chain.rs): a read, a default, a write, a compound write
//! and a ring call through a chain, in a proc and in a test.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line`.
fn codes(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

const KINDS: &str =
    "actor K 8x8 {\n  hp: u8 = 3\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nvar x: u8 = 0\n";

#[test]
fn chains_and_defaults_draw_no_diagnostic() {
    let src = format!(
        "{KINDS}proc p(b: K?) {{
  x = b?.hp ?? 0
  b?.hp = 2
  b?.hp -= 1
  b?.trail.push(1)
  ks[0]?.hp = 1
  ks[0]?.pos.x +|= 2
  if let h = ks[0]?.hp {{
    x = h
  }}
  x = b?.trail.pop() ?? 0
  if b?.hp == 3 {{
    x = 1
  }}
}}
test t \"chains\" {{
  set ks[0]?.hp = 2
  expect ks[0]?.hp == 2
}}
"
    );
    assert_eq!(codes(&src), Vec::<String>::new());
}

#[test]
fn a_chains_base_is_still_checked() {
    let src = format!("{KINDS}proc p() {{\n  x = nope?.hp ?? 0\n}}\n");
    assert_eq!(codes(&src), ["D-UNKNOWN-NAME :8"]);
}

#[test]
fn a_defaults_fallback_is_still_checked() {
    let src = format!("{KINDS}proc p(b: K?) {{\n  x = b?.hp ?? nope\n}}\n");
    assert_eq!(codes(&src), ["D-UNKNOWN-NAME :8"]);
}
