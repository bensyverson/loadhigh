//! Leaf 16wyem: an array rule's binder is read at its own type, the
//! smallest the checker found to hold the range (`0..256` gives a `u8`),
//! though its bounds are a `u16` pair (the checker's `range_binder_type`),
//! so a `fn` taking a `u8` is called with it.

use crate::support::{input, parse_clean, run};

#[test]
fn a_binder_over_zero_to_256_is_a_u8_where_it_is_read() {
    let src = "fn f(x: u8) -> u8 {\n  return x +% 1\n}\nlet b: u8[256] = [for i in 0..256: f(i)]\nvar b0: u8 = 9\nvar b255: u8 = 9\nscene S {\n  b0 = b[0]\n  b255 = b[255]\n  loop { yield }\n}\nstart S\n";
    let r = run(&parse_clean("t.ldh", src), &input(2, &[])).expect("the run");
    let last = r.last().expect("a record");
    assert_eq!((last.vars["b0"], last.vars["b255"]), (1, 0));
}

#[test]
fn a_binder_over_a_range_below_256_keeps_its_bounds_type() {
    let src = "fn f(x: u8) -> u8 {\n  return x + 1\n}\nlet b: u8[10] = [for i in 5..15: f(i)]\nvar b0: u8 = 0\nvar b9: u8 = 0\nscene S {\n  b0 = b[0]\n  b9 = b[9]\n  loop { yield }\n}\nstart S\n";
    let r = run(&parse_clean("t.ldh", src), &input(2, &[])).expect("the run");
    let last = r.last().expect("a record");
    assert_eq!((last.vars["b0"], last.vars["b9"]), (6, 15));
}
