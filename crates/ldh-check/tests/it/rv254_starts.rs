//! rv254 probes for 4250c3ea (decl_calls' shared start walk) and
//! 73bcafa8 (start_order's `Latest` skip filter).

use ldh_diag::{Code, Diagnostic};

use super::rv101_probes::diags_files;

const BASE: &str = "task t() -> u8 {\n  return 3\n}\nfn f() -> u8 {\n  return 3\n}\nvar cnt: u8 = 0\nproc p() -> u8 {\n  cnt += 1\n  return cnt\n}\nscene S {\n  loop { yield }\n}\nstart S\n";

/// Records `R0..R<n-1>`, each defaulting `a` to `expr` and `p` to the
/// record below.
fn records_of(n: usize, expr: &str) -> String {
    let mut s = String::new();
    for i in 0..n {
        if i == 0 {
            s.push_str(&format!("record R0 {{\n  a: u8 = {expr}\n}}\n"));
        } else {
            s.push_str(&format!(
                "record R{i} {{\n  a: u8 = {expr},\n  p: R{} = R{}()\n}}\n",
                i - 1,
                i - 1
            ));
        }
    }
    s
}

/// More late vars than `Latest` keeps (LATEST = 4): each default reads
/// all five, `var g<i>: R<i>` for each `i`, the five declared last.
fn five_late_chain(n: usize) -> String {
    k_late_chain(n, 5)
}

/// As [`five_late_chain`] with `k` late vars.
fn k_late_chain(n: usize, k: usize) -> String {
    let sum: Vec<String> = (0..k).map(|j| format!("l{j}")).collect();
    let mut s = format!("{BASE}{}", records_of(n, &sum.join(" + ")));
    for i in 0..n {
        s.push_str(&format!("var g{i}: R{i}\n"));
    }
    for k in 0..k {
        s.push_str(&format!("var l{k}: u8 = 1\n"));
    }
    s
}

fn diags(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    diags_files(files)
}

fn of_code(files: &[(&str, &str)], code: Code) -> Vec<(String, Vec<String>)> {
    diags(files)
        .into_iter()
        .filter(|d| d.code == code)
        .map(|d| {
            (
                d.message,
                d.secondary.into_iter().map(|l| l.message).collect(),
            )
        })
        .collect()
}

/// Output pin for the five-late-vars chain: each start reports each of
/// the five reads once, at its own record's default (the conservative
/// `more` branch must not lose any).
#[test]
fn rv254_five_late_vars_each_reported_once_per_var() {
    let src = five_late_chain(3);
    let got = of_code(&[("t.ldh", &src)], Code::VarNotStarted);
    let mut want = Vec::new();
    for i in 0..3 {
        for k in 0..5 {
            want.push((
                format!(
                    "the start of var g{i} reads var l{k}, which has not started: vars start in declaration order, and l{k} is declared after g{i}"
                ),
                vec![format!("the default of R{i}.a reads l{k}")],
            ));
        }
    }
    assert_eq!(got, want);
}

/// The same chain with each default reading a sixth late var only in R0,
/// the deepest: every start must still walk down to it.
#[test]
fn rv254_a_read_only_at_the_bottom_past_five_is_reported_for_every_start() {
    let mut s = String::from(BASE);
    for i in 0..4 {
        if i == 0 {
            s.push_str("record R0 {\n  a: u8 = l0 + l1 + l2 + l3 + l4 + l5\n}\n");
        } else {
            s.push_str(&format!(
                "record R{i} {{\n  a: u8 = l0 + l1 + l2 + l3 + l4,\n  p: R{} = R{}()\n}}\n",
                i - 1,
                i - 1
            ));
        }
    }
    for i in 0..4 {
        s.push_str(&format!("var g{i}: R{i}\n"));
    }
    for k in 0..6 {
        s.push_str(&format!("var l{k}: u8 = 1\n"));
    }
    let got = of_code(&[("t.ldh", &s)], Code::VarNotStarted);
    for i in 0..4 {
        assert!(
            got.iter()
                .any(|(m, l)| m.contains(&format!("var g{i} reads var l5"))
                    && l == &[String::from("the default of R0.a reads l5")]),
            "g{i} lost its l5 read\n{got:#?}"
        );
    }
    assert_eq!(got.len(), 4 * 6, "{got:#?}");
}

/// A var declared in a later file is declared after every var of an
/// earlier one (`At` compares the file first): a default's read of it is
/// still reported through the skip filter.
#[test]
fn rv254_a_late_read_of_a_var_declared_in_a_later_file_is_reported() {
    let a = format!("{BASE}{}var g: R1\n", records_of(2, "x"));
    let b = "var x: u8 = 1\n";
    let got = of_code(&[("a.ldh", &a), ("b.ldh", b)], Code::VarNotStarted);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].1, ["the default of R1.a reads x"], "{got:#?}");
}

/// A scene's map index in the first file and a var in the second reach
/// one proc default: reported once, at the map index, with its wording;
/// swapped, at the var.
#[test]
fn rv254_a_proc_default_reached_from_two_files_is_reported_once_at_the_first() {
    let rec = "record Q {\n  a: u8 = p()\n}\n";
    let var = "var g: Q\n";
    let both = format!("{BASE}{rec}");
    let got: Vec<String> = of_code(&[("a.ldh", &both), ("b.ldh", var)], Code::ProcInExpression)
        .into_iter()
        .map(|(m, _)| m)
        .collect();
    assert_eq!(
        got,
        ["p() in the default of Q.a would run at power-on, when var g starts, outside every trail"]
    );
    let band = "raster road scroll.x {\n  lines 0..16: Q().a + 1\n}\n";
    let got: Vec<String> = of_code(
        &[("a.ldh", &both), ("b.ldh", var), ("c.ldh", band)],
        Code::ProcInExpression,
    )
    .into_iter()
    .map(|(m, _)| m)
    .collect();
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("when var g starts"), "{got:#?}");
}

/// A proc default reached through a fn by one start and directly by an
/// earlier one: once, at the earlier.
#[test]
fn rv254_a_proc_default_through_a_fn_and_directly_is_reported_once() {
    let src = format!(
        "{BASE}record Q {{\n  a: u8 = p()\n}}\nfn mk() -> u8 {{\n  return Q().a\n}}\nvar g: Q\nvar h: u8 = mk()\n"
    );
    let got = of_code(&[("t.ldh", &src)], Code::ProcInExpression);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].0.contains("when var g starts"), "{got:#?}");
}

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// The neighbor 73bcafa8's `Latest` leaves quadratic: five late vars per
/// default, more than it keeps, so `more` enters every body below a start
/// after all five are reported (5n reports, n²/2 bodies). Red probe.
#[test]
#[ignore = "red probe (rv254 F1, backlog): a timing bound; quadratic past 4 late vars a body"]
fn rv254_timing_five_late_vars_chain_is_linear() {
    let small = 200;
    let (a, b) = (
        time(&five_late_chain(small)),
        time(&five_late_chain(small * 8)),
    );
    let a = a.max(std::time::Duration::from_millis(2));
    eprintln!("five late: depth {small} {a:?}, depth {} {b:?}", small * 8);
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}

/// Control for the red probe: four late vars, which `Latest` keeps
/// exactly, is linear, so the five-var growth is the `more` branch.
#[test]
#[ignore = "rv254 control: a timing bound"]
fn rv254_timing_four_late_vars_chain_is_linear_control() {
    let small = 200;
    let (a, b) = (
        time(&k_late_chain(small, 4)),
        time(&k_late_chain(small * 8, 4)),
    );
    let a = a.max(std::time::Duration::from_millis(2));
    eprintln!("four late: depth {small} {a:?}, depth {} {b:?}", small * 8);
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}
