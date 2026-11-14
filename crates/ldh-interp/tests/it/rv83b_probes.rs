//! Review rv83b of `a9a89019` (report.rs ▸ one_line): checked sound. A
//! CRLF source's statement keeps no `\r` in the quoted first line, and a
//! statement of one line is quoted whole.

use ldh_interp::{RunError, Unsupported};

#[test]
fn a_crlf_statement_is_quoted_to_its_first_line_without_its_carriage_return() {
    let u = Unsupported::new("this statement", "while x {\r\n  y\r\n}");
    let text = RunError::Unsupported(u).to_string();
    assert_eq!(
        text,
        "the interpreter does not run this statement yet, at `while x { …`"
    );
    assert!(!text.contains('\r') && !text.contains('\n'), "{text:?}");
}

#[test]
fn a_one_line_statement_is_quoted_whole() {
    let u = Unsupported::new("this statement", "n = 1");
    assert_eq!(
        RunError::Unsupported(u).to_string(),
        "the interpreter does not run this statement yet, at `n = 1`"
    );
}
