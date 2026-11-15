//! D-PROC-IN-EXPRESSION where no body stands: an actor's or scene's field
//! default, a parameter's default, a top-level `var`'s initializer and a
//! raster band's value (leaf `FmVzKb`). The effect pass walks bodies only,
//! so none of these was judged.
//!
//! A proc call (`rand` included) or a ring's pop inside a larger
//! expression is never a statement or the whole right-hand side of a `let`
//! or an assignment (03 ▸ Where a proc may be called), so it is refused in
//! each of these. A parameter's default is an argument of every call that
//! omits it, inside the call's expression, and a band is read as the
//! screen is drawn and must be `fn`-pure (04 §7 ▸ Raster bands), so a call
//! there is refused even as the whole value. As the whole value of a field
//! default or a top-level `var`'s initializer it is question 413, built
//! provisionally: a field's stands, since a spawn (or a scene's start)
//! sets the defaults at its statement in declaration order (04 ▸ 3); a
//! top-level `var`'s is refused, since it would run at power-on, outside
//! every trail (04 ▸ Power-on). There is no line before to hoist to, so
//! no fix, and the remedy says where the call can go instead.
//!
//! A record's or a union payload's field default is a field's default
//! too (03 ▸ Where a proc may be called): judged as an actor's, its whole
//! call standing, set at each construction that leaves the field out. But
//! a top-level `var`'s start, its initializer's left-out fields or with
//! none its type's defaults, runs at power-on outside every trail, so a
//! proc a default reaches there is refused even as the default's whole
//! value, at the `var` (question 558 (b), rulings ▸ Eighty-ninth round 2;
//! start_reach.rs), directly or through a `fn` the start calls (review
//! rv108 F6), once per `var` and call, the call labeled. Such a `fn` is
//! D-FN-IMPURE too, at its construction (effects/starts.rs).
//!
//! A top-level `let` is evaluated at compile time, so a proc there is
//! D-LET-NOT-CONSTANT's, and a hole of a top-level `let`'s or `var`'s
//! template is const_let.rs's; neither is reported here. A proc that
//! declares no result is D-NO-RESULT's alone (rulings ▸ Forty-seventh
//! round 1). A task called in one of these places is not judged here.

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Item, ItemKind, Node};

use crate::const_let::{TOP_PROC_REMEDY, descendants, hole_callee};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::{Defaults, Of};
use crate::start_walk::{Body, Found, Reach, Visits};
use crate::symbols::{Def, FieldSig};
use crate::tile_handles::label;
use crate::ty::Ty;

/// A call in a default: its file and range.
type Call = (usize, (usize, usize));

/// Each body's own [`Call`]s, whether it reaches any, and the walks'
/// visited set.
type StartCalls<'a> = (Vec<Vec<Found<'a, Call>>>, Vec<Option<()>>, Visits);

/// The longest declaration a message quotes before cutting it with an
/// ellipsis, as hoist.rs quotes a statement's head.
const QUOTE_MAX: usize = 60;

const PARAM_REMEDY: &str =
    "drop the default and pass the value at each call, computed on the line before it";

const RECORD_REMEDY: &str =
    "drop the default and pass the value at each construction, computed on the line before it";

const BAND_REMEDY: &str = "a band is fn-pure: compute the value in a script, keep it in a var, and name the var in the band";

/// Where an expression no body holds stands.
#[derive(Clone, Copy)]
enum Place<'a> {
    /// The default of field `name` of an actor or scene.
    Field {
        name: &'a str,
    },
    /// The default of a record's or a union payload's field.
    RecordField,
    Param,
    /// The initializer of top-level `var` `name`.
    Global {
        name: &'a str,
    },
    Band,
}

/// The diagnostics of every such expression in `program`.
pub(crate) fn check<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    reach: &Reach<'_, 'a>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    // Each body's own proc calls in a record's or payload's default, and
    // whether it reaches one, found once (review rv108 F1, rv111 F2).
    let mut calls = None;
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            for (decl, value, place) in values(&item) {
                out.extend(calls_in(program, file, &item, decl, value, place));
            }
            if item.kind == ItemKind::Var {
                let calls = calls.get_or_insert_with(|| {
                    let own = reach.own(|body, file, node| {
                        let Body::Default(i) = body else { return None };
                        (!matches!(defaults.list[i].of, Of::Param { .. })
                            && node.kind() == NodeKind::CallExpr
                            && writes_from_an_expression(program, file, node, &[]))
                        .then(|| (file, node.range()))
                    });
                    let any = reach.reachable_max(|i| (!own[i].is_empty()).then_some(()));
                    (own, any, reach.visits())
                });
                out.extend(start_calls(program, defaults, reach, calls, file, &item));
            }
        }
    }
    out
}

/// D-PROC-IN-EXPRESSION at top-level `var` `item` in `file` for each proc
/// call or ring pop in a record's or payload's default its start reaches,
/// directly or through the `fn`s it calls (review rv108 F6): at the
/// construction or call in the initializer that reaches it, or at the
/// `var`'s name, the call labeled. A parameter's default is refused where
/// it is declared, whatever reaches it, and a `fn`'s own proc call is the
/// `fn`'s D-FN-IMPURE. A `fn` whose construction reaches a proc is
/// D-FN-IMPURE as well (effects/starts.rs; leaf `Tm5MuV`).
fn start_calls<'a>(
    program: &CheckedProgram<'a>,
    defaults: &Defaults<'a>,
    reach: &Reach<'_, 'a>,
    (own, any, visits): &mut StartCalls<'a>,
    file: usize,
    item: &Item<'a>,
) -> Vec<Diagnostic> {
    let Some(var) = item.binding().and_then(|b| b.name()).map(|n| n.text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    visits.begin();
    for root in reach.roots(file, item) {
        reach.walk(
            visits,
            &root.reached,
            |b| any[b].is_some(),
            |b| {
                for f in &own[b] {
                    let Body::Default(i) = f.body else { continue };
                    if seen.insert(f.key) {
                        found.push((root.root, f.key, (i, f.node)));
                    }
                }
            },
        );
    }
    let parse = &program.files[file];
    found
        .into_iter()
        .map(|(root, (call_file, (s, e)), (i, call))| {
            let d = &defaults.list[i];
            let field = d.field().unwrap_or_default();
            Diagnostic::from_catalog_also(
                Code::ProcInExpression,
                parse.span(root.0, root.1),
                &[("call", call.text()), ("field", &field), ("var", var), ("local", "v")],
            )
            .expect("08's second wording for D-PROC-IN-EXPRESSION")
            .with_remedy(format!(
                "give var {var} an initializer that sets {field} to a constant, and call {} in a script",
                call.text()
            ))
            .with_label(program.files[call_file].span(s, e), d.describe())
            .with_item(label(item, root.0))
        })
        .collect()
}

/// Each expression of `item` that no body holds: the declaration that
/// holds it (quoted by the message), the expression, and where it stands.
fn values<'a>(item: &Item<'a>) -> Vec<(Node<'a>, Node<'a>, Place<'a>)> {
    let mut out = Vec::new();
    match item.kind {
        ItemKind::Actor | ItemKind::Scene => {
            for f in item.fields() {
                if let (Some(name), Some(d)) = (f.name(), f.default()) {
                    out.push((f.0, d.syntax(), Place::Field { name: name.text }));
                }
            }
        }
        ItemKind::Record => {
            for f in item.record_fields() {
                if let Some(d) = f.default() {
                    out.push((f.0, d.syntax(), Place::RecordField));
                }
            }
        }
        ItemKind::Union => {
            for v in item.variants() {
                for f in v.fields() {
                    if let Some(d) = f.default() {
                        out.push((f.0, d.syntax(), Place::RecordField));
                    }
                }
            }
        }
        ItemKind::Fn | ItemKind::Proc | ItemKind::Task => {
            if let Some(c) = item.callable() {
                for p in c.params() {
                    if let Some(d) = p.default() {
                        out.push((p.0, d.syntax(), Place::Param));
                    }
                }
            }
        }
        ItemKind::Var => {
            if let Some(b) = item.binding()
                && let (Some(name), Some(init)) = (b.name(), b.init())
            {
                out.push((b.0, init.syntax(), Place::Global { name: name.text }));
            }
        }
        ItemKind::Raster => {
            let node = Node::new(item.syntax(), item.source_text());
            for band in node.children().filter(|c| c.kind() == NodeKind::Band) {
                if let Some(e) = band
                    .children()
                    .find(|c| ldh_syntax::ast::Expr::cast(*c).is_some())
                {
                    out.push((band, e, Place::Band));
                }
            }
        }
        _ => {}
    }
    out
}

/// D-PROC-IN-EXPRESSION at each proc call and ring pop in `value`, held by
/// declaration `decl` of `item` in `file`.
fn calls_in<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    item: &Item<'a>,
    decl: Node<'a>,
    value: Node<'a>,
    place: Place<'a>,
) -> Vec<Diagnostic> {
    let parse = &program.files[file];
    let mut out = Vec::new();
    for call in descendants(value).filter(|d| d.kind() == NodeKind::CallExpr) {
        let hole = enclosing_hole(value, call);
        // A hole of a top-level `var`'s template is const_let.rs's.
        if hole.is_some() && matches!(place, Place::Global { .. }) {
            continue;
        }
        // A field default that is the call whole stands (question 413),
        // and so does one heading the `??` of the whole value (03 ▸
        // Optional chaining, Revision 82; review rv39 F1).
        if matches!(place, Place::Field { .. } | Place::RecordField) && stands_whole(value, call) {
            continue;
        }
        if !writes_from_an_expression(program, file, call, owner_fields(program, item, place)) {
            continue;
        }
        let expr = match hole {
            Some(h) => h.text().to_owned(),
            None => quote(decl.text()),
        };
        let (start, end) = call.range();
        let d = Diagnostic::from_catalog(
            Code::ProcInExpression,
            parse.span(start, end),
            &[("call", call.text()), ("expr", &expr), ("local", "v")],
        )
        .expect("08's template for D-PROC-IN-EXPRESSION")
        // A field set in a script to the same template would hold the
        // call in a hole again.
        .with_remedy(match hole {
            Some(_) => TOP_PROC_REMEDY.to_owned(),
            None => remedy(place, value.text()),
        })
        .with_item(label(item, start));
        out.push(d);
    }
    out
}

/// Whether `call` stands as the whole of `value` as a body counts a whole
/// right-hand side (effects/local_chain.rs): `value` itself, or the head
/// of the `??` of such a whole, through the fields, `?.` links and
/// subscripts of the chain it heads (`pick().mate ?? x`).
fn stands_whole(value: Node<'_>, call: Node<'_>) -> bool {
    let mut cur = value;
    let mut head = false;
    loop {
        if cur.kind() == NodeKind::CallExpr && cur.range() == call.range() {
            return true;
        }
        let next = match cur.kind() {
            NodeKind::CoalesceExpr => {
                head = true;
                cur.children().next()
            }
            NodeKind::FieldExpr | NodeKind::OptFieldExpr | NodeKind::IndexExpr if head => {
                cur.children().next()
            }
            _ => None,
        };
        match next {
            Some(n) => cur = n,
            None => return false,
        }
    }
}

/// The fields of the actor or scene whose field default `place` is, which
/// a bare name there reads before a top-level `var` (review rv39 F2, F3).
fn owner_fields<'p, 'a>(
    program: &'p CheckedProgram<'a>,
    item: &Item<'a>,
    place: Place<'a>,
) -> &'p [FieldSig<'a>] {
    if !matches!(place, Place::Field { .. }) {
        return &[];
    }
    let Some(name) = item.name() else { return &[] };
    let fields = match item.kind {
        ItemKind::Actor => program.symbols.kinds.get(name.text).map(|k| &k.fields),
        ItemKind::Scene => program.symbols.scenes.get(name.text),
        _ => None,
    };
    fields.map_or(&[], Vec::as_slice)
}

/// Whether `call` is a proc call (`rand` included, and a proc of an
/// embedded std module) that gives a value, or a ring's pop; `owner` is
/// the fields a bare receiver names first.
fn writes_from_an_expression(
    program: &CheckedProgram<'_>,
    file: usize,
    call: Node<'_>,
    owner: &[FieldSig<'_>],
) -> bool {
    match hole_callee(program, file, call).or_else(|| unresolved_proc(program, file, call)) {
        // A proc with no result is D-NO-RESULT alone.
        Some((Def::Proc, name)) => {
            program.expr_types.get(&NodeKey::of(file, call)) != Some(&Ty::Unit)
                && program
                    .symbols
                    .callables
                    .get(name)
                    .is_none_or(|sig| sig.ret != Ty::Unit)
        }
        Some(_) => false,
        None => ring_pop(program, file, call, owner),
    }
}

/// The proc `call` calls by a bare name the checker recorded no
/// resolution for: the checker does not walk a parameter's default, so
/// its names are resolved here against the top level.
fn unresolved_proc<'a>(
    program: &CheckedProgram<'a>,
    file: usize,
    call: Node<'a>,
) -> Option<(Def, &'a str)> {
    let callee = call.children().next()?;
    if callee.kind() != NodeKind::NameRef
        || program.resolutions.contains_key(&NodeKey::of(file, callee))
    {
        return None;
    }
    let name = callee.text();
    (program.symbols.def(name) == Some(Def::Proc)).then_some((Def::Proc, name))
}

/// Whether `call` is `r.pop()` with `r` a ring; `owner` is the fields a
/// bare `r` names before a top-level `var`.
fn ring_pop(
    program: &CheckedProgram<'_>,
    file: usize,
    call: Node<'_>,
    owner: &[FieldSig<'_>],
) -> bool {
    let Some(callee) = call.children().next() else {
        return false;
    };
    if callee.kind() != NodeKind::FieldExpr || callee.words().next().is_none_or(|m| m.text != "pop")
    {
        return false;
    }
    let Some(recv) = callee.children().next() else {
        return false;
    };
    if let Some(Ty::Ring(..)) = program.expr_types.get(&NodeKey::of(file, recv)) {
        return true;
    }
    // The checker may record no type for a method's receiver: a bare name
    // is then the owner's field it names, else the top-level `var`, unless
    // it resolves elsewhere.
    if recv.kind() != NodeKind::NameRef
        || !matches!(
            program.resolutions.get(&NodeKey::of(file, recv)),
            None | Some(Resolution::Item(Def::Var))
        )
    {
        return false;
    }
    let name = recv.text().trim();
    let ty = match owner.iter().find(|f| f.name == name) {
        Some(f) => Some(&f.ty),
        None => program.symbols.globals.get(name),
    };
    matches!(ty, Some(Ty::Ring(..)))
}

/// The template hole of `value` that holds `call`, if any.
fn enclosing_hole<'a>(value: Node<'a>, call: Node<'a>) -> Option<Node<'a>> {
    let (start, end) = call.range();
    descendants(value)
        .filter(|d| d.kind() == NodeKind::Hole)
        .filter(|h| h.range().0 <= start && end <= h.range().1)
        .last()
}

/// A declaration's first line, cut at [`QUOTE_MAX`] characters.
fn quote(text: &str) -> String {
    let line = text.lines().next().unwrap_or("").trim_end();
    match line.char_indices().nth(QUOTE_MAX) {
        Some((cut, _)) => format!("{} …", line[..cut].trim_end()),
        None => line.to_owned(),
    }
}

/// Where the call can go instead, for an expression at `place` whose text
/// is `value`.
fn remedy(place: Place<'_>, value: &str) -> String {
    match place {
        Place::Field { name } => {
            format!("drop the default and set the field in a script: {name} = {value}")
        }
        Place::RecordField => RECORD_REMEDY.to_owned(),
        Place::Param => PARAM_REMEDY.to_owned(),
        Place::Global { name } => {
            format!("start {name} at a constant and set it in a script: {name} = {value}")
        }
        Place::Band => BAND_REMEDY.to_owned(),
    }
}
