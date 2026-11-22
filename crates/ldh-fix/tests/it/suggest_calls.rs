//! The suggestions of the diagnostics audit ▸ Part 1 §3, Calls, arguments
//! and parameters: each is left by plain `ldh fix`, applied by `--all`,
//! and the game then checks without its code.

use ldh_diag::Code;

use crate::support::{suggested, suggestions_of};

fn bump(calls: &str, inout: &str) -> String {
    format!(
        "record Cell {{ n: u8 }}\nvar a: Cell = Cell(n: 0)\nvar b: Cell = Cell(n: 0)\nproc bump({inout}c: Cell) {{\n  c.n = 1\n}}\nscene Main {{\n{calls}}}\n"
    )
}

#[test]
fn a_written_parameter_becomes_inout_and_each_call_passes_a_place() {
    let src = bump("  bump(a)\n  bump(b)\n", "");
    assert_eq!(
        suggested(Code::ParamReadonly, &src),
        bump("  bump(&a)\n  bump(&b)\n", "inout ")
    );
}

#[test]
fn a_call_passing_a_value_takes_no_edit() {
    let src = bump("  bump(a)\n  bump(Cell(n: 2))\n", "");
    assert_eq!(suggestions_of(Code::ParamReadonly, &src), 0);
}
