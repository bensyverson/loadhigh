//! Prints the sites rulings ▸ Eighty-first round changes in the programs
//! named on the command line, for `scripts/strict_types_survey.py`: events
//! whose payload types are inferred from their `emit`s, literal-only
//! locals, and top-level `let`s and `var`s with no written type. Read-only:
//! it reads the elaborator's results (the typed AST, and the literal-only
//! locals' types through `core_lang::debug::literal_locals`).
//!
//! Each file is parsed and checked alone, as `ldh check FILE` checks it.
//! Rows:
//!
//! ```text
//! file    PATH  ERRORS  TYPED                (checker errors; TYPED yes/no)
//! skip    PATH  REASON                       (a syntax error: nothing typed)
//! local   PATH  LINE  INIT  OWN  TY  WRITES  VALUE  TEXT
//!                                            (a literal-only local)
//! global  PATH  LINE  NAME  OWN  TY  TEXT    (a top-level `let` or `var`
//!                                             with no written type)
//! event   PATH  LINE  NAME  PAYLOAD          (an event that carries values)
//! emit    PATH  LINE  EVENT  ARGS  TEXT      (one `emit` with values)
//! diag    PATH  LINE  CODE  MESSAGE          (a W-WIDENED-LOCAL or
//!                                             D-ANNOTATION-NEEDED)
//! ```
//!
//! INIT is the local's initializer's own type (the smallest holding its
//! literals, 03:17), OWN that with its later literal writes, TY the type
//! the elaborator gave it, `?` where none; WRITES is `-` or a `+`-joined
//! set of `lit` (literal writes), `step` (`k = k + 1`) and `typed` (a
//! typed value, or `&k` to an `inout` parameter); VALUE is the
//! initializer's text and TEXT its line's. A global's OWN is its
//! value's own type when the value is one literal, else `?`. PAYLOAD is
//! the event's inferred types, `,`-joined; ARGS the `emit`'s values as
//! today's walk types them, `lit` for a literal, `;`-joined; an event's
//! LINE is its earliest `emit`'s. LINE is 1-based in PATH.
//!
//! Run: `cargo run -q -p ldh-check --example strict_types_survey -- FILE...`

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ldh_check::NodeKey;
use ldh_check::ty::Ty;
use ldh_diag::{Code, Severity};
use ldh_ir::ast::{Printer, Type};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Node};
use ldh_tables::Scalar;

fn main() {
    let mut out = String::new();
    for path in std::env::args().skip(1) {
        match std::fs::read_to_string(&path) {
            Ok(source) => survey(&path, &source, &mut out),
            Err(e) => {
                let _ = writeln!(out, "skip\t{path}\tunreadable: {e}");
            }
        }
    }
    print!("{out}");
}

fn survey(path: &str, source: &str, out: &mut String) {
    let parse = ldh_syntax::check(path, source);
    if let Some(e) = parse.errors().first() {
        let _ = writeln!(out, "skip\t{path}\tsyntax: {}", flat(&e.message));
        return;
    }
    let parses = [parse];
    let (checked, locals) = ldh_check::core_lang::debug::literal_locals(&parses);
    let errors = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let typed = if checked.runnable().is_some() {
        "yes"
    } else {
        "no"
    };
    let _ = writeln!(out, "file\t{path}\t{errors}\t{typed}");
    let line = |at: usize| 1 + source[..at.min(source.len())].matches('\n').count();
    let line_text = |at: usize| {
        let at = at.min(source.len());
        let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = source[at..].find('\n').map_or(source.len(), |i| at + i);
        flat(source[start..end].trim())
    };
    // A std module the program uses is elaborated too: its locals are its
    // own group's.
    for l in locals.iter().filter(|l| l.file_name == path) {
        let mut writes = Vec::new();
        if l.literal_writes {
            writes.push("lit");
        }
        if l.steps {
            writes.push("step");
        }
        if l.typed_writes {
            writes.push("typed");
        }
        let writes = if writes.is_empty() {
            "-".to_owned()
        } else {
            writes.join("+")
        };
        let at = l.start as usize;
        let _ = writeln!(
            out,
            "local\t{path}\t{}\t{}\t{}\t{}\t{writes}\t{}\t{}",
            line(at),
            scalar(l.init),
            scalar(l.own),
            scalar(l.ty),
            flat(&l.text),
            line_text(at),
        );
    }
    let typed_ast = &checked.typed;
    let printer = Printer::new(typed_ast);
    for g in &typed_ast.globals {
        if g.origin.file.0 != 0 {
            continue;
        }
        let at = g.origin.span.start as usize;
        let text = line_text(at);
        let Some(value) = untyped_value(&text) else {
            continue;
        };
        let own = literal_type(value).map_or("?", Scalar::name);
        let _ = writeln!(
            out,
            "global\t{path}\t{}\t{}\t{own}\t{}\t{text}",
            line(at),
            g.name,
            printer.ty(&g.ty),
        );
    }
    let parse = &parses[0];
    let root = Node::new(parse.root(), parse.source());
    let mut first_emit: BTreeMap<&str, usize> = BTreeMap::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(n.children());
        if n.kind() != NodeKind::EmitStmt {
            continue;
        }
        let Some(event) = n.words().nth(1) else {
            continue;
        };
        let args: Vec<String> = n
            .child(NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children().filter_map(Arg::cast))
            .filter_map(|a| a.value())
            .map(
                |v| match checked.program.expr_types.get(&NodeKey::of(0, v.syntax())) {
                    Some(Ty::IntLit(_) | Ty::FixedLit) => "lit".to_owned(),
                    Some(Ty::Unknown) | None => "?".to_owned(),
                    Some(t) => flat(&t.to_string()),
                },
            )
            .collect();
        if args.is_empty() {
            continue;
        }
        let at = n.range().0;
        let first = first_emit.entry(event.text).or_insert(at);
        *first = (*first).min(at);
        let _ = writeln!(
            out,
            "emit\t{path}\t{}\t{}\t{}\t{}",
            line(at),
            event.text,
            args.join(";"),
            line_text(at),
        );
    }
    // The typed AST gives an event no origin of its own: its earliest
    // `emit` with values stands for it.
    for e in &typed_ast.events {
        if e.payload.is_empty() {
            continue;
        }
        let payload: Vec<String> = e.payload.iter().map(|t| show(&printer, t)).collect();
        let at = first_emit.get(e.name.as_str()).copied().unwrap_or(0);
        let _ = writeln!(
            out,
            "event\t{path}\t{}\t{}\t{}",
            line(at),
            e.name,
            payload.join(","),
        );
    }
    for d in &checked.diagnostics {
        if matches!(d.code, Code::WidenedLocal | Code::AnnotationNeeded) {
            let _ = writeln!(
                out,
                "diag\t{path}\t{}\t{}\t{}",
                line(d.primary.start),
                d.code.name(),
                flat(&d.message),
            );
        }
    }
}

fn scalar(s: Option<Scalar>) -> &'static str {
    s.map_or("?", Scalar::name)
}

fn show(printer: &Printer<'_>, t: &Type) -> String {
    flat(&printer.ty(t))
}

/// The value of a top-level `let NAME = VALUE` or `var NAME = VALUE` with
/// no written type, from its line.
fn untyped_value(line: &str) -> Option<&str> {
    let rest = line
        .strip_prefix("let ")
        .or_else(|| line.strip_prefix("var "))?
        .trim_start();
    let name_end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    let after = rest[name_end..].trim_start();
    let value = after.strip_prefix('=')?;
    let value = value.split("//").next().unwrap_or("").trim();
    Some(value)
}

/// The own type of `text` when it is one number literal (03:17): the
/// smallest integer type holding it, unsigned where it is not negative;
/// fixed point in `fx` where it fits, else `px`.
fn literal_type(text: &str) -> Option<Scalar> {
    let (neg, digits) = match text.strip_prefix('-') {
        Some(d) => (true, d.trim_start()),
        None => (false, text),
    };
    let digits = digits.replace('_', "");
    if digits.contains('.') {
        let v: f64 = digits.parse().ok()?;
        let v = if neg { -v } else { v };
        let raw = (v * 256.0).round() as i64;
        return Some(if (Scalar::Fx.lo()..=Scalar::Fx.hi()).contains(&raw) {
            Scalar::Fx
        } else {
            Scalar::Px
        });
    }
    let v = if let Some(h) = digits.strip_prefix("0x") {
        i64::from_str_radix(h, 16).ok()?
    } else if let Some(b) = digits.strip_prefix("0b") {
        i64::from_str_radix(b, 2).ok()?
    } else {
        digits.parse().ok()?
    };
    let v = if neg { -v } else { v };
    let widths = if v >= 0 {
        [Scalar::U8, Scalar::U16, Scalar::U32]
    } else {
        [Scalar::I8, Scalar::I16, Scalar::I32]
    };
    widths.into_iter().find(|s| s.lo() <= v && v <= s.hi())
}

fn flat(s: &str) -> String {
    s.replace(['\t', '\n'], " ")
}
