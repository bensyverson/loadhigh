//! The nearest-name suggestion of D-UNKNOWN-NAME, and its report.

use ldh_diag::{Code, Diagnostic};

use crate::symbols::Def;

/// D-UNKNOWN-NAME for `name` over `start..end` in `parse`'s file, with the
/// nearest names when `nearest` is not empty and 08's wording without them
/// when it is (rulings ▸ Twenty-fourth round 1, open question 18); a std
/// module's name or a brought name another file's `use` declares gets the
/// `use` as its remedy and fix (use_scope.rs). Not yet naming the item.
pub(crate) fn unknown_name(
    syms: &crate::symbols::Symbols<'_>,
    parse: &ldh_syntax::Parse,
    name: &str,
    nearest: &str,
    (start, end): (usize, usize),
) -> Diagnostic {
    let d = if nearest.is_empty() {
        Diagnostic::from_catalog_also(Code::UnknownName, parse.span(start, end), &[("name", name)])
            .expect("08's second wording for D-UNKNOWN-NAME")
    } else {
        Diagnostic::from_catalog(
            Code::UnknownName,
            parse.span(start, end),
            &[("name", name), ("nearest", nearest)],
        )
        .expect("08's template for D-UNKNOWN-NAME")
    };
    match syms.missing_use(name) {
        Some(line) => missing_use_fix(d, parse, &line),
        None => d,
    }
}

/// What a name's position takes: the kind of declaration D-UNKNOWN-NAME
/// offers as its nearest names there, and which slips it knows
/// (diagnostics audit ▸ Part 1, 08 Revision 1063). A type was offered a
/// variable (`u9`: `nearest: x`) and a value an enum (`nil`: `nearest:
/// Dir`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Takes {
    /// The head of a qualified name (`Mood.calm`, `tiles.Index`, a
    /// module's member): any declaration may head one.
    Any,
    /// A value named bare: a var, a constant, a pool, a table, an asset,
    /// an rng, a kind, a brought name, or a local.
    Value,
    /// A call's head: a callable, or a record constructed.
    Callee,
    /// A written type's head, a type path of one name.
    Type,
    /// A `goto`'s scene.
    Scene,
    /// A spawned kind, or a pool's: a kind or a protocol.
    Kind,
    /// A protocol an actor conforms to.
    Protocol,
}

/// The built-in types a written type may name (symbols/resolve.rs ▸
/// named_type).
const BUILTIN_TYPES: &[&str] = &[
    "u8", "i8", "u16", "i16", "u32", "i32", "bool", "fx", "px", "v2", "vel2", "text", "Actor",
];

impl Takes {
    /// Whether a declaration of `def` can stand here.
    fn admits(self, def: Def) -> bool {
        match self {
            Takes::Any => true,
            Takes::Value => matches!(
                def,
                Def::Var
                    | Def::Const
                    | Def::Kind
                    | Def::Pool
                    | Def::Table
                    | Def::Asset(_)
                    | Def::Rng
                    | Def::Imported
            ),
            Takes::Callee => def.is_callable() || matches!(def, Def::Record | Def::Imported),
            Takes::Type => matches!(
                def,
                Def::Record | Def::Union | Def::Enum | Def::Protocol | Def::Kind | Def::Imported
            ),
            Takes::Scene => def == Def::Scene,
            Takes::Kind => matches!(def, Def::Kind | Def::Protocol),
            Takes::Protocol => def == Def::Protocol,
        }
    }

    /// Whether a local or parameter can stand here.
    fn admits_locals(self) -> bool {
        matches!(self, Takes::Any | Takes::Value)
    }

    /// The built-in names that can stand here besides the declared ones.
    fn builtins(self) -> &'static [&'static str] {
        match self {
            Takes::Type => BUILTIN_TYPES,
            Takes::Kind | Takes::Protocol => &["Actor"],
            _ => &[],
        }
    }
}

/// The names nearest `name` among those position `takes` admits: the
/// declared ones, the built-ins, and `locals` where a local can stand,
/// joined as D-UNKNOWN-NAME's message lists them.
pub(crate) fn nearest_of<'n>(
    syms: &crate::symbols::Symbols<'n>,
    name: &str,
    takes: Takes,
    locals: impl Iterator<Item = &'n str>,
) -> String {
    let declared = syms
        .defs
        .iter()
        .filter(|(_, d)| takes.admits(**d))
        .map(|(n, _)| *n);
    let locals = locals.filter(|_| takes.admits_locals());
    let builtins = takes.builtins().iter().copied();
    closest(name, declared.chain(builtins).chain(locals)).join(", ")
}

/// D-UNKNOWN-NAME for a bare `name` at `range` in `parse`'s file, where
/// position `takes`: a slip another language teaches named as such
/// ([`slip`]), else the nearest names of the kind the position takes and
/// the missing `use` where one would declare it ([`unknown_name`]).
pub(crate) fn unknown_name_at<'n>(
    syms: &crate::symbols::Symbols<'n>,
    parse: &ldh_syntax::Parse,
    name: &str,
    takes: Takes,
    locals: impl Iterator<Item = &'n str>,
    range: (usize, usize),
) -> Diagnostic {
    if let Some(d) = slip(parse, name, takes, range) {
        return d;
    }
    let nearest = nearest_of(syms, name, takes, locals);
    unknown_name(syms, parse, name, &nearest, range)
}

/// D-UNKNOWN-NAME for a word another language writes where LoadHigh
/// writes another (diagnostics audit ▸ Part 1, 08 Revision 1063), if
/// `name` is one where position `takes`: `null`, `nil` and `None` for
/// `none`, and `True` and `False`, as a value, with the fix that writes
/// LoadHigh's word; `string` as a type, `text` as a suggestion (it is no
/// spelling of one word, but a type whose values may differ); `int` as a
/// type, explained, with no edit, since which integer is the author's.
fn slip(
    parse: &ldh_syntax::Parse,
    name: &str,
    takes: Takes,
    (start, end): (usize, usize),
) -> Option<Diagnostic> {
    let span = parse.span(start, end);
    let bare = || {
        Diagnostic::from_catalog_also(Code::UnknownName, span.clone(), &[("name", name)])
            .expect("08's second wording for D-UNKNOWN-NAME")
    };
    let fixed = |right: &str| {
        bare()
            .with_remedy(format!("write {right}"))
            .with_fix(span.clone(), name, right)
            .expect("D-UNKNOWN-NAME is fixable at a slip")
    };
    Some(match (takes, name) {
        (Takes::Value, "null" | "nil" | "None") => fixed("none"),
        (Takes::Value, "True") => fixed("true"),
        (Takes::Value, "False") => fixed("false"),
        (Takes::Type, "string") => bare()
            .with_remedy("write text")
            .with_suggestion(span.clone(), name, "text")
            .expect("D-UNKNOWN-NAME may carry a suggestion"),
        (Takes::Type, "int") => Diagnostic::new(
            Code::UnknownName,
            span,
            "LoadHigh has no int; integers are u8, i8, u16 and i16",
        )
        .with_remedy("write u8, i8, u16 or i16"),
        _ => return None,
    })
}

/// `d`, D-UNKNOWN-NAME in `parse`'s file for a name `line` (a `use`)
/// declares: that `use` as its remedy, and as its fix, inserted where the
/// file's `use` lines stand (rulings ▸ Seventieth round 1;
/// [`use_insertion`]). Both checkers attach it; a file's second naming of
/// the name keeps the remedy and loses the fix ([`one_fix_per_use`]).
pub(crate) fn missing_use_fix(d: Diagnostic, parse: &ldh_syntax::Parse, line: &str) -> Diagnostic {
    let d = d.with_remedy(crate::use_scope::missing_use_remedy(line));
    let (at, text) = use_insertion(parse, line);
    d.with_fix(parse.span(at, at), "", text)
        .expect("D-UNKNOWN-NAME is fixable where a use declares the name")
}

/// Where a `use` line goes in `parse`'s file, and the text inserted there
/// (review rv62 S1: it went at byte 0, above a header comment and the
/// `game` manifest, where the corpus writes its `use` lines after both).
/// After the file's last `use`; else after its `game` manifest, set apart
/// by a blank line; else above its first declaration and the comment lines
/// touching it, which are that declaration's, below any header set apart.
fn use_insertion(parse: &ldh_syntax::Parse, line: &str) -> (usize, String) {
    use ldh_syntax::ast::ItemKind;
    let source = parse.source();
    let items: Vec<_> = parse.file().items().collect();
    let range = |i: &ldh_syntax::ast::Item<'_>| {
        ldh_syntax::ast::Node::new(i.syntax(), i.source_text()).range()
    };
    let anchor = |kind| items.iter().rev().find(|i| i.kind == kind);
    let after = |end: usize| {
        source[end..]
            .find('\n')
            .map_or(source.len(), |n| end + n + 1)
    };
    let at_end = |at: usize| at == source.len() && !source.ends_with('\n');
    if let Some(u) = anchor(ItemKind::Use) {
        let at = after(range(u).1);
        let lead = if at_end(at) { "\n" } else { "" };
        return (at, format!("{lead}{line}\n"));
    }
    if let Some(g) = anchor(ItemKind::Game) {
        let at = after(range(g).1);
        let lead = if at_end(at) { "\n\n" } else { "\n" };
        return (at, format!("{lead}{line}\n"));
    }
    let first = items.first().map_or(source.len(), |i| range(i).0);
    let mut at = source[..first].rfind('\n').map_or(0, |n| n + 1);
    while at > 0 {
        let above = source[..at - 1].rfind('\n').map_or(0, |n| n + 1);
        if !source[above..at].trim_start().starts_with("//") {
            break;
        }
        at = above;
    }
    (at, format!("{line}\n"))
}

/// `diags` with each `use` insertion kept on the first diagnostic of its
/// file that carries it (review rv62 S2: two namings of a module gave two
/// identical fixes, so applying a file's fixes together wrote the `use`
/// twice). The remedy stays on every one.
pub(crate) fn one_fix_per_use(diags: &mut [Diagnostic]) {
    let mut seen = std::collections::HashSet::new();
    for d in diags.iter_mut().filter(|d| d.code == Code::UnknownName) {
        d.fixes.retain(|f| {
            !f.replacement.trim_start().starts_with("use ")
                || seen.insert((f.span.file.clone(), f.span.start, f.replacement.clone()))
        });
    }
}

/// D-UNKNOWN-NAME's remedy for `.member` where a value of `ty`, a known
/// type with no members, is expected (`let x: u8 = .up`, `-facing == .up`
/// with `-facing` a `v2`): "declare it" cannot be followed, since nothing
/// declares a member of `ty` (review rv60 S4). Both checkers word it so.
pub(crate) fn memberless_remedy(ty: &str, member: &str) -> String {
    format!("{ty} has no members: write a value of {ty} in place of .{member}")
}

/// `d` with the suggestion that writes the one candidate nearest `name`
/// over `span` (which holds `name`), where exactly one is nearest: never a
/// default fix, since the near miss may be another real name whose target
/// went away (rulings ▸ Hundred-twenty-first round 1).
pub(crate) fn with_nearest<'n>(
    d: Diagnostic,
    span: ldh_diag::Span,
    name: &str,
    candidates: impl Iterator<Item = &'n str>,
) -> Diagnostic {
    match closest(name, candidates).as_slice() {
        [one] => d.clone().with_suggestion(span, name, *one).unwrap_or(d),
        _ => d,
    }
}

/// D-UNKNOWN-NAME's nearest name as a suggestion (rulings ▸
/// Hundred-twenty-first round 1), for every report of either checker that
/// names exactly one nearest name and carries no edit yet: its message,
/// 08's first wording, names the one name, and the edit writes it over the
/// span where the span holds the unknown name, or its last segment where
/// the span holds that alone (a member, `s.hpp`).
pub(crate) fn nearest_suggestions(files: &[ldh_syntax::Parse], diags: &mut [Diagnostic]) {
    for d in diags.iter_mut() {
        if d.code != Code::UnknownName || !d.fixes.is_empty() || !d.suggestions.is_empty() {
            continue;
        }
        let Some((name, nearest)) = d
            .message
            .split_once(" is not declared; nearest: ")
            .filter(|(_, n)| !n.contains(", "))
        else {
            continue;
        };
        let Some(parse) = files.iter().find(|p| p.file_name() == d.primary.file) else {
            continue;
        };
        let Some(written) = parse.source().get(d.primary.start..d.primary.end) else {
            continue;
        };
        let head = |s: &str| s.rsplit_once('.').map(|(h, _)| h.to_owned());
        let last = |s: &str| s.rsplit('.').next().unwrap_or(s).to_owned();
        let new = if written == name {
            nearest.to_owned()
        } else if written == last(name) && head(nearest).is_none_or(|h| head(name) == Some(h)) {
            last(nearest)
        } else {
            continue;
        };
        if new == written {
            continue;
        }
        let span = d.primary.clone();
        let old = written.to_owned();
        if let Ok(with) = d.clone().with_suggestion(span, old, new) {
            *d = with;
        }
    }
}

/// The candidates within two edits of `name`, the closest ones only, sorted.
pub(crate) fn closest<'n>(name: &str, candidates: impl Iterator<Item = &'n str>) -> Vec<&'n str> {
    let mut best: Vec<(usize, &str)> = candidates
        .map(|n| (distance(name, n), n))
        .filter(|(d, _)| *d <= 2)
        .collect();
    best.sort();
    best.dedup();
    let Some(&(top, _)) = best.first() else {
        return Vec::new();
    };
    best.into_iter()
        .filter(|(d, _)| *d == top)
        .map(|(_, n)| n)
        .collect()
}

/// Levenshtein distance, for the nearest-name suggestion.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}
