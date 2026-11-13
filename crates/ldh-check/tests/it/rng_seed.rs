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

/// A test's `seed 0` sets the default stream to state 0, which never
/// changes, so it is D-RNG-SEED-ZERO in its second wording, which names
/// no stream (rulings ▸ Seventy-first round 2), in both checkers alike.
mod test_seed {
    use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

    fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
        let p = ldh_syntax::check("t.ldh", src);
        assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
        [p]
    }

    /// Today's checker's diagnostics as the elaborator's probe prints its
    /// own: `CODE [text] message | remedy`.
    fn today(src: &str) -> Vec<String> {
        ldh_check::check(&parse(src))
            .diagnostics
            .iter()
            .map(|d| {
                let at = src[d.primary.start..d.primary.end].trim();
                let remedy = d.remedy.as_deref().unwrap_or("");
                format!("{} [{at}] {} | {remedy}", d.code.name(), d.message)
            })
            .collect()
    }

    fn elab(src: &str) -> ProgramProbe {
        elaborated(&parse(src))
    }

    fn want(at: &str) -> String {
        format!(
            "D-RNG-SEED-ZERO [{at}] seed 0 never changes: the default stream at state 0 stays at 0 | seed it with any other value, such as seed 1"
        )
    }

    fn program(seed: &str) -> String {
        format!("test T \"t\" {{\n  seed {seed}\n  tick 1\n}}\n")
    }

    #[test]
    fn a_test_seeded_zero_is_refused_at_the_seed() {
        let src = program("0");
        let d = ldh_check::check(&parse(&src)).diagnostics;
        assert_eq!(d.len(), 1, "{d:#?}");
        assert_eq!((d[0].primary.line, d[0].primary.col), (2, 8), "{d:#?}");
        assert_eq!(d[0].item.as_deref(), Some("test T"), "{d:#?}");
    }

    #[test]
    fn a_test_seeded_zero_is_refused_alike() {
        let src = program("0");
        let e = elab(&src);
        assert_eq!(today(&src), [want("0")]);
        assert_eq!(e.diags, [want("0")], "{e:?}");
        assert!(e.program.is_none(), "{e:?}");
    }

    /// Zero with leading zeros is still 0 (a seed takes a plain decimal
    /// integer token; `seed 0x0` and `seed 0_0` are syntax errors).
    #[test]
    fn a_zero_seed_with_leading_zeros_is_refused_alike() {
        let bad: Vec<String> = ["00", "000"]
            .into_iter()
            .filter_map(|s| {
                let src = program(s);
                let (t, e) = (today(&src), elab(&src).diags);
                (t != [want(s)] || e != [want(s)]).then(|| format!("{s}: today {t:?} elab {e:?}"))
            })
            .collect();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Each zero seed is reported, not only the first.
    #[test]
    fn each_zero_seed_in_a_test_is_refused() {
        let src = "test T \"t\" {\n  seed 0\n  tick 1\n  seed 0\n}\n";
        assert_eq!(today(src), [want("0"), want("0")]);
    }
}
