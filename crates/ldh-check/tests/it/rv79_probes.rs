//! Review rv79 of `eb432d78` (rulings ▸ Eighty-first round 2, strict
//! literal-only locals) and `df66021f` (pools of imported std names). Each
//! probe is red when run with `--ignored`.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

fn codes(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

/// `src` with every fix of every diagnostic applied (1-based line and
/// column, edits applied last to first so earlier offsets hold).
fn fixed(src: &str) -> String {
    let parses = [parse_ok(src)];
    let report = ldh_check::check(&parses);
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for d in &report.diagnostics {
        for e in &d.fixes {
            let line_start: usize = src
                .split_inclusive('\n')
                .take(e.span.line as usize - 1)
                .map(str::len)
                .sum();
            let at = line_start + e.span.col as usize - 1;
            edits.push((at, e.old.len(), e.replacement.clone()));
        }
    }
    edits.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut out = src.to_owned();
    for (at, len, new) in edits {
        out.replace_range(at..at + len, &new);
    }
    out
}

mod f1_fix_ignores_other_writes {
    use super::*;

    /// `k = 200` fits the `u8` `k` and is accepted; the fix for `k = -1`
    /// writes `i8`, which holds 1 and -1 but not 200, so the fixed program
    /// is refused at a line that was fine.
    #[test]
    #[ignore = "rv79 F1: the D-LITERAL-RANGE fix's type ignores the local's other literal writes"]
    fn the_fix_holds_every_literal_written_to_the_local() {
        let src = "proc p() {\n  var k = 1\n  k = 200\n  k = -1\n}\n";
        let after = fixed(src);
        assert_eq!(codes(&after), Vec::<String>::new(), "{after}");
    }

    /// Two refused writes give two fixes at one point with different types
    /// (`: i8` and `: u16`); applied together they write `var k: i8: u16`,
    /// and neither alone holds both (i16 does).
    #[test]
    #[ignore = "rv79 F1: two literal writes to one local give two conflicting fixes"]
    fn two_refused_writes_give_one_type_that_holds_both() {
        let src = "proc p() {\n  var k = 1\n  k = -1\n  k = 300\n}\n";
        let after = fixed(src);
        assert_eq!(codes(&after), Vec::<String>::new(), "{after}");
    }

    /// `k = n` (n: u8) is accepted while `k` is a `u8`; the fix for
    /// `k = -1` makes it an `i8`, and the fixed program refuses `k = n`
    /// (D-NARROWING), a line the fix never mentions (i16 holds both).
    #[test]
    #[ignore = "rv79 F1: the D-LITERAL-RANGE fix flips signedness under a typed write it breaks"]
    fn the_fix_breaks_no_typed_write() {
        let src = "proc p(n: u8) {\n  var k = 0\n  k = n\n  k = -1\n}\n";
        let after = fixed(src);
        assert_eq!(codes(&after), Vec::<String>::new(), "{after}");
    }
}
