//! A protocol no kind conforms to is never live (03 ▸ Protocols, Revision
//! 1366): no value of such a type can be made, so every narrowing of one
//! takes its `none` path, `?.` is absent, and a `for`, `any` or `all` over
//! it visits no member. The interpreter already read them so; these pin
//! it, and the lowering's rule for a never-live optional must agree
//! (crates/ldh-lower/tests/it/never_live.rs). The union's `.A` arms below
//! do not run because `u` starts at `.B`, not because of liveness: a
//! variant's tag is live whatever its payload's type (Revision 1368).

use crate::support::{input, parse_clean, run};

const NEVER: &str = "game G { target: dmg, edition: 1 }
record Cell { x: i8, y: i8 }
protocol P { cell: Cell }
var seen: u8 = 0
var chain: u8 = 0
var walked: u8 = 0
var a: bool = true
var l: bool = false

proc poke(p: P?) {
  if let s = p { seen += 1 }
  guard let g = p else { seen += 10; return }
  seen += 100
}

proc probe_chain(p: P?) {
  if p?.flip ?? false { chain = 1 } else { chain = 2 }
}
union U { A(p: P), B(n: u8) }
var u: U = .B(n: 4)
";

#[test]
fn no_value_of_it_exists_so_every_narrowing_takes_its_none_path() {
    let src = &format!(
        "{NEVER}scene S {{
  poke(none)
  probe_chain(none)
  if let .A(q) = u {{ seen += 1 }} else {{ seen += 30 }}
  match u {{
    .A(q) => {{ seen += 2 }}
    .B(n) => {{ seen += n }}
  }}
  for q in P {{ walked += 1 }}
  a = any(P, it.cell.x == 0)
  l = all(P, it.cell.x == 0)
  wait 10
}}
start S
"
    );
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(1, &[])).unwrap();
    let v = &rs[0].vars;
    assert_eq!(
        v["seen"], 44,
        "the guard's `else` ran, and the `.A` arms never match, so no body did"
    );
    assert_eq!(v["chain"], 2, "`?.` on no value is absent");
    assert_eq!(v["walked"], 0, "`for` over the protocol visits no member");
    assert_eq!(v["a"], 0, "`any` over no member is false");
    assert_eq!(v["l"], 1, "`all` over no member is true");
}
