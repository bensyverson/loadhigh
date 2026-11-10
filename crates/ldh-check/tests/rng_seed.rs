//! `rng NAME seeded 0` is an error (rulings ▸ Twenty-eighth round 7,
//! open question 34): the xorshift keeps state 0 at 0, so such a stream
//! would return its lower bound forever.

fn diags(src: &str) -> Vec<(String, u32, u32, String, Option<String>)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .into_iter()
        .map(|d| {
            let (l, c) = (d.primary.line, d.primary.col);
            (d.code.name().to_owned(), l, c, d.message, d.remedy)
        })
        .collect()
}

#[test]
fn a_stream_seeded_zero_is_refused_at_the_seed() {
    let got = diags("rng bag seeded 0\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    let (code, line, col, message, remedy) = &got[0];
    assert_eq!((code.as_str(), *line, *col), ("D-RNG-SEED-ZERO", 1, 16));
    assert_eq!(
        message,
        "rng bag seeded 0 never changes: a stream at state 0 stays at 0"
    );
    assert_eq!(
        remedy.as_deref(),
        Some("seed it with any other value, such as seeded 1")
    );
}

#[test]
fn a_zero_written_with_leading_zeros_is_still_zero() {
    let got = diags("rng bag seeded 000\n");
    assert!(got.iter().any(|d| d.0 == "D-RNG-SEED-ZERO"), "{got:#?}");
}

#[test]
fn a_nonzero_seed_and_no_seed_are_accepted() {
    assert!(diags("rng bag seeded 7\n").is_empty());
    assert!(diags("rng bag seeded 10\n").is_empty());
    assert!(diags("rng bag\n").is_empty());
}
