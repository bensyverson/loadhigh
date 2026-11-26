//! Leaf 63CJa6: which starts power-on computes (04 ▸ Power-on). A `let`
//! that folds keeps folding, and one no code reads is not computed; a
//! non-folding `let` read by code gets a cell; a long chain of them lowers
//! without deep recursion.

use crate::support::lower_text;

fn has_cell(p: &ldh_ir::lir::Program, name: &str) -> bool {
    p.memory.symbol(&format!("wLet_{name}")).is_some()
}

/// A folding `let`, read: no cell and no power-on routine.
#[test]
fn a_folding_let_keeps_folding() {
    let p = lower_text(
        "fold",
        "let K: u8 = 3 * 4\nvar x: u8 = K + 1\nscene S {\n  every frame { x = K }\n  loop { yield }\n}\nstart S\n",
    )
    .expect("lowers");
    assert!(!has_cell(&p, "K"));
    assert_eq!(p.power_on, None);
}

/// A `let` that calls a `fn` whose body does not fold (it assigns a local,
/// where a table entry only returns; fold_fn.rs), read by a script: a
/// cell, computed by the power-on routine.
#[test]
fn a_non_folding_let_read_by_code_has_a_cell() {
    let p = lower_text(
        "cell",
        "fn two() -> u8 {\n  var a: u8 = 1\n  a += 1\n  return a\n}\nlet T: u8 = two()\nvar x: u8 = 0\nscene S {\n  every frame { x = T }\n  loop { yield }\n}\nstart S\n",
    )
    .expect("lowers");
    assert!(has_cell(&p, "T"));
    assert!(p.power_on.is_some());
}

/// The same `let`, read by no code: no cell, nothing computed.
#[test]
fn an_unread_non_folding_let_is_not_computed() {
    let p = lower_text(
        "unread",
        "fn two() -> u8 {\n  var a: u8 = 1\n  a += 1\n  return a\n}\nlet T: u8 = two()\nvar x: u8 = 0\nscene S {\n  every frame { x += 1 }\n  loop { yield }\n}\nstart S\n",
    )
    .expect("lowers");
    assert!(!has_cell(&p, "T"));
    assert_eq!(p.power_on, None);
}

/// A computed `var` start zero in the image; a folded one keeps its number.
#[test]
fn a_computed_var_start_is_zero_in_the_image() {
    let p = lower_text(
        "image",
        "var a: u8 = 5\nvar b: u8 = a + 1\nscene S {\n  every frame { b += a }\n  loop { yield }\n}\nstart S\n",
    )
    .expect("lowers");
    let start = |n: &str| p.vars.iter().find(|v| v.name == n).map(|v| v.start);
    assert_eq!(start("a"), Some(5));
    assert_eq!(start("b"), Some(0));
    assert!(p.power_on.is_some());
}

/// A chain of 600 constants, each a `fn` (not one that folds) of the one declared after it,
/// read at its head: every cell computed after the one it reads, found
/// with no recursion per link.
#[test]
fn a_long_chain_of_computed_lets_lowers() {
    let n = 600;
    let mut src = String::from("fn inc(v: u16) -> u16 {\n  var r = v\n  r += 1\n  return r\n}\n");
    for i in 0..n {
        src.push_str(&format!("let C{i}: u16 = inc(C{})\n", i + 1));
    }
    src.push_str(&format!("let C{n}: u16 = inc(0)\n"));
    src.push_str(
        "var x: u16 = 0\nscene S {\n  every frame { x = C0 }\n  loop { yield }\n}\nstart S\n",
    );
    let p = lower_text("chain", &src).expect("lowers");
    assert!(has_cell(&p, "C0"));
    assert!(has_cell(&p, &format!("C{n}")));
}

/// A `let` that calls a `fn` of lets, `if`s and `return`s folds, as a table
/// rule's entries do (std.racer's tables): no cell, no routine, the table
/// data in ROM (leaf 16wyem, 06 Revision 1850).
#[test]
fn a_let_calling_a_folding_fn_folds() {
    let p = lower_text(
        "foldfn",
        "fn pick(i: u16) -> u8 {\n  let j = i * 3\n  if j > 400 { return 7 }\n  return (j % 251) as u8\n}\nlet T: u8[300] = [for i in 0..300: pick(i)]\nlet K: u8 = pick(5)\nvar x: u8 = 0\nvar n: u16 = 0\nscene S {\n  every frame { x = T[n] +% K\n    n += 1 }\n  loop { yield }\n}\nstart S\n",
    )
    .expect("lowers");
    assert!(!has_cell(&p, "T"));
    assert!(!has_cell(&p, "K"));
    assert_eq!(p.power_on, None);
}

/// A `fn` whose body calls the next one several times over, several levels
/// deep, costs more steps than a table entry may take to fold (fold_fn.rs'
/// budget): the build stays fast and the `let` is a cell, not a hang.
#[test]
fn a_fn_too_costly_to_fold_stays_a_cell() {
    let (levels, branches) = (6, 6);
    let mut src = format!("fn f{levels}(x: u8) -> u8 {{ return x }}\n");
    for k in (0..levels).rev() {
        src += &format!("fn f{k}(x: u8) -> u8 {{\n");
        for j in 0..branches {
            src += &format!("  let a{j} = f{}(x +% {j})\n", k + 1);
        }
        let all: Vec<String> = (0..branches).map(|j| format!("a{j}")).collect();
        src += &format!("  return {}\n}}\n", all.join(" ^ "));
    }
    src += "let T: u8 = f0(3)\nvar x: u8 = 0\nscene S {\n  every frame { x = T }\n  loop { yield }\n}\nstart S\n";
    let p = lower_text("costly", &src).expect("lowers");
    assert!(has_cell(&p, "T"));
}
