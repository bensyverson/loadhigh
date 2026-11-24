//! Review rv193's probes of f3d60b66 (assignment order on the ROM,
//! question 743 (a)): place forms leaf zkgx2s's place_order.rs does not
//! cover. Each is built through gbcli and compared with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

const HEAD: &str = r#"var i: u8 = 0
var j: u8 = 0
var n: u8 = 0
var seen: u8 = 0
proc bump() -> u8 {
  i = 1
  j = 1
  return 7
}
proc bump16() -> u16 {
  i = 1
  return 700
}
proc setj() -> u8 {
  j = 1
  return 5
}
record Q { b: u8 = bump() }
record Q16 { b: u16 = bump16() }
"#;

fn program(name: &str, extra: &str, every: &str) -> String {
    format!(
        "game {name} {{ target: dmg, edition: 1 }}\n{HEAD}{extra}scene S {{\n  every frame {{\n    i = 0\n    j = 0\n    n = 0\n{every}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_u16_element_and_value() {
    let src = program("Rv193U16", "var w: u16[2] = [0, 0]\n", "    w[i] = Q16().b");
    must_agree("rv193-u16", &src, &ticks(3));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_u16_compound() {
    let src = program(
        "Rv193U16Add",
        "var w: u16[2] = [1, 2]\n",
        "    w[i] += Q16().b",
    );
    must_agree("rv193-u16add", &src, &ticks(3));
}

#[test]
fn a_proc_value_alone_is_hoisted_first() {
    let src = program(
        "Rv193Hoist",
        "var xs: u8[4] = [0, 0, 0, 0]\n",
        "    xs[i] = bump()",
    );
    must_agree("rv193-hoist", &src, &ticks(3));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_arithmetic_index() {
    let src = program(
        "Rv193Arith",
        "var xs: u8[4] = [0, 0, 0, 0]\n",
        "    xs[i + 1] = Q().b\n    xs[(i + j) % 4] += Q().b",
    );
    must_agree("rv193-arith", &src, &ticks(3));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_signed_and_bool_array() {
    let src = program(
        "Rv193Signed",
        "var s: i8[2] = [0, 0]\nvar f: bool[2] = [false, false]\nrecord QB { b: bool = flip() }\nproc flip() -> bool {\n  i = 1\n  return true\n}\n",
        "    s[i] = Q().b as i8\n    f[i] = QB().b",
    );
    must_agree("rv193-signed", &src, &ticks(3));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_whole_record_element_from_a_chain() {
    let src = program(
        "Rv193Chain",
        "record Cell { a: u8 = 0, c: u8 = 0 }\nvar recs: Cell[2] = [Cell(a: 1), Cell(a: 2)]\nvar tmp: Cell[2] = [Cell(a: 8), Cell(a: 9)]\n",
        "    recs[i] = tmp[j]\n    recs[j] = tmp[i]\n    recs[i].a = tmp[j].a + Q().b",
    );
    must_agree("rv193-chain", &src, &ticks(3));
}
