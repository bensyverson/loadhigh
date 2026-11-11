//! Review rv24's table-driven probe of 04 §6's common-type rows: every pair
//! of the eight number types under each binary arithmetic operator, the
//! expected outcome computed here from the design's text (not from
//! ldh-tables, which both the checker and the interpreter now share, so a
//! wrong row there would be wrong in both).

const TYPES: [&str; 8] = ["u8", "i8", "u16", "i16", "u32", "i32", "fx", "px"];
const OPS: [&str; 10] = ["+", "-", "*", "/", "%", "+|", "-|", "&", "|", "^"];

fn int(t: &str) -> Option<(bool, u32)> {
    Some(match t {
        "u8" => (false, 8),
        "i8" => (true, 8),
        "u16" => (false, 16),
        "i16" => (true, 16),
        "u32" => (false, 32),
        "i32" => (true, 32),
        _ => return None,
    })
}

fn name(signed: bool, bits: u32) -> String {
    format!("{}{bits}", if signed { "i" } else { "u" })
}

/// 04 §6 ▸ the same- and mixed-signedness rows.
fn base(a: (bool, u32), b: (bool, u32)) -> String {
    if a.0 == b.0 {
        return name(a.0, a.1.max(b.1));
    }
    let (s, u) = if a.0 { (a, b) } else { (b, a) };
    if u.1 == 32 {
        return "i32".into();
    }
    // The smallest of i16, i32 holding both ranges.
    if u.1 < 16 && s.1 <= 16 {
        "i16".into()
    } else {
        "i32".into()
    }
}

/// The outcome 04 §6 gives `a op b`: a type, `MIXED` (D-MIXED-WIDTH) or
/// `INT` (D-TYPE-MISMATCH, an integer expected); None where the text says
/// nothing (a saturating operator on fixed point).
fn expected(op: &str, a: &str, b: &str) -> Option<String> {
    let fixed = |t: &str| t == "fx" || t == "px";
    if matches!(op, "%" | "&" | "|" | "^") && (fixed(a) || fixed(b)) {
        return Some("INT".into());
    }
    if let (Some(x), Some(y)) = (int(a), int(b)) {
        return Some(match op {
            "-" if !x.0 && !y.0 => match x.1.max(y.1) {
                8 => "i16".into(),
                _ => "i32".into(),
            },
            "*" => {
                let bits = match x.1.max(y.1) {
                    8 => 16,
                    _ => 32,
                };
                if x.0 == y.0 {
                    name(x.0, bits)
                } else if x.1.max(y.1) == 32 {
                    "i32".into()
                } else {
                    name(true, bits)
                }
            }
            _ => base(x, y),
        });
    }
    if matches!(op, "+|" | "-|") {
        return None;
    }
    let (f, other) = if fixed(a) { (a, b) } else { (b, a) };
    Some(match (f, other) {
        ("fx", "fx") => "fx".into(),
        ("px", "px") | ("fx", "px") | ("px", "fx") => "px".into(),
        ("fx", "i8") => "fx".into(),
        ("fx", _) => "MIXED".into(),
        ("px", "u8" | "i8" | "i16") => "px".into(),
        _ => "MIXED".into(),
    })
}

/// What the checker gives each pair under `op`, by line.
fn found(op: &str) -> Vec<(String, String, String)> {
    let mut src = String::new();
    for t in TYPES {
        let zero = if t == "fx" || t == "px" { "0.0" } else { "0" };
        src.push_str(&format!(
            "var a_{t}: {t} = {zero}\nvar b_{t}: {t} = {zero}\n"
        ));
    }
    src.push_str("proc p() {\n");
    let first = src.lines().count() as u32 + 1;
    let mut cases = Vec::new();
    for a in TYPES {
        for b in TYPES {
            src.push_str(&format!("  let q_{a}_{b}: bool = a_{a} {op} b_{b}\n"));
            cases.push((a, b));
        }
    }
    src.push_str("}\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let ds = ldh_check::check(&[parse]).diagnostics;
    let mut out = Vec::new();
    for (i, (a, b)) in cases.into_iter().enumerate() {
        let line = first + i as u32;
        let here: Vec<_> = ds.iter().filter(|d| d.primary.line == line).collect();
        let got = if here.iter().any(|d| d.code.name() == "D-MIXED-WIDTH") {
            "MIXED".to_owned()
        } else if here
            .iter()
            .any(|d| d.message.starts_with("expected an integer"))
        {
            "INT".to_owned()
        } else if let Some(d) = here.iter().find(|d| d.code.name() == "D-TYPE-MISMATCH") {
            let m = &d.message;
            let t = m.split("found ").nth(1).unwrap_or("");
            t.split(' ').next().unwrap_or("").to_owned()
        } else {
            format!(
                "{:?}",
                here.iter().map(|d| d.code.name()).collect::<Vec<_>>()
            )
        };
        out.push((a.to_owned(), b.to_owned(), got));
    }
    out
}

/// Each pair the checker types otherwise than 04 §6's rows read.
#[test]
fn every_number_pair_takes_04s_common_type() {
    let mut wrong = Vec::new();
    for op in OPS {
        for (a, b, got) in found(op) {
            if let Some(want) = expected(op, &a, &b)
                && want != got
            {
                wrong.push(format!("{a} {op} {b}: 04 gives {want}, checker {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
