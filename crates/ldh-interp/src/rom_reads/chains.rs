//! Question 925 (a) (rulings ▸ Hundred-eighteenth round 1): a test's read
//! or write through an array's element runs on the ROM where the layout
//! places the array's elements, and is refused by name where it places
//! none, below a field or not. A chain of fields and elements is spelled
//! as the layout spells its paths, each index a `[*]`.

use ldh_ir::ast::{Expr, ExprKind, Mutability, Name, Place, PlaceBase, PlaceSeg, Program, Type};

use super::{Reads, Why};

/// Whether `rest`, what is left of a placed path past a prefix, starts
/// at a boundary: nothing, a field or an element.
pub(super) fn below(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with('.') || rest.starts_with('[')
}

/// What is left of `path` past the prefix `pattern` spells, each `[*]`
/// matching one index; None when `path` does not start so.
fn rest_after<'a>(path: &'a str, pattern: &str) -> Option<&'a str> {
    let mut parts = pattern.split("[*]");
    let mut rest = path.strip_prefix(parts.next().unwrap_or(""))?;
    for part in parts {
        let inner = rest.strip_prefix('[')?;
        let close = inner.find(']')?;
        if close == 0 || !inner[..close].bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        rest = inner[close + 1..].strip_prefix(part)?;
    }
    Some(rest)
}

/// A read or written chain of fields and elements from a `var`, a scene
/// field or an actor's field, as the layout spells its paths: `pattern`
/// with `[*]` for each index (`vars.piece.patterns[*].parts[*].resting`,
/// `actors.Hero[*].bag[*]`), `what` its root as a refusal names it, and
/// the expressions it reads on the way: each index and the actor.
struct Chain<'e> {
    pattern: String,
    what: String,
    reads: Vec<&'e Expr>,
    element: bool,
}

impl Reads<'_> {
    /// Whether the layout names a path `pattern` spells, or one under it:
    /// each `[*]` in it stands for any one index (`vars.tracks[*].note`
    /// names `vars.tracks[2].note`).
    pub(super) fn placed_like(&self, pattern: &str) -> bool {
        self.paths
            .iter()
            .any(|p| rest_after(p, pattern).is_some_and(below))
    }

    /// Whether the layout names an element under a path `pattern` spells:
    /// some placed path past it holds an index.
    pub(super) fn element_placed_like(&self, pattern: &str) -> bool {
        self.paths
            .iter()
            .any(|p| rest_after(p, pattern).is_some_and(|r| below(r) && r.contains('[')))
    }

    /// `e` as a [`Chain`], or None for anything else (a local, a
    /// constant, a call's result, a pool's actor).
    fn chain<'e>(&self, e: &'e Expr) -> Option<Chain<'e>> {
        match &e.kind {
            ExprKind::Name(n) => self.root(n),
            ExprKind::Field { base, field } | ExprKind::OptField { base, field } => {
                let ix = field.index();
                match strip_optional(&base.ty) {
                    Type::Kind(k) => {
                        let kind = &self.p.kinds[k.index()];
                        let name = &kind.fields.get(ix)?.decl.name;
                        Some(Chain {
                            pattern: format!("actors.{}[*].{name}", kind.name),
                            what: format!("{}'s {name}", kind.name),
                            reads: vec![base],
                            element: false,
                        })
                    }
                    Type::Record(r) => {
                        let name = &self.p.records[r.index()].fields.get(ix)?.name;
                        let mut c = self.chain(base)?;
                        c.pattern.push('.');
                        c.pattern.push_str(name);
                        Some(c)
                    }
                    Type::V2 | Type::Vel2 => {
                        let mut c = self.chain(base)?;
                        c.pattern.push_str(if ix == 0 { ".x" } else { ".y" });
                        Some(c)
                    }
                    _ => None,
                }
            }
            ExprKind::Index { base, index }
                if matches!(base.ty, Type::Array(..) | Type::Ring(..)) =>
            {
                let mut c = self.chain(base)?;
                c.pattern.push_str("[*]");
                c.reads.push(index);
                c.element = true;
                Some(c)
            }
            _ => None,
        }
    }

    /// A chain's root: a `var` or a scene field.
    fn root<'e>(&self, n: &Name) -> Option<Chain<'e>> {
        let (pattern, what) = match n {
            Name::Global(g) => {
                let d = &self.p.globals[g.index()];
                if d.mutability != Mutability::Var {
                    return None;
                }
                (format!("vars.{}", d.name), format!("var {}", d.name))
            }
            Name::SceneField(s, f) => {
                let scene = &self.p.scenes[s.index()];
                let name = &scene.fields[f.index()].name;
                (
                    format!("scene_fields.{name}"),
                    format!("{}.{name}", scene.name),
                )
            }
            _ => return None,
        };
        Some(Chain {
            pattern,
            what,
            reads: Vec::new(),
            element: false,
        })
    }

    /// A read through an element (question 925 (a)): the layout must
    /// place the chain, or it is refused by name; then its indexes and
    /// its actor are read. None where `e` is no chain through an element,
    /// which the caller judges.
    pub(super) fn element_read(&self, e: &Expr) -> Option<Why> {
        let c = self.chain(e).filter(|c| c.element)?;
        if !self.placed_like(&c.pattern) {
            return Some(Some(format!(
                "it reads an element of {}, which the layout does not place",
                c.what
            )));
        }
        Some(c.reads.into_iter().find_map(|x| self.expr(x)))
    }

    /// The place `pl` as a [`Chain`]'s pattern, or None for a local's.
    pub(super) fn place_pattern(&self, pl: &Place) -> Option<String> {
        let mut pattern = match &pl.base {
            PlaceBase::Name(n) => self.root(n)?.pattern,
            PlaceBase::ActorField { actor, field } => match strip_optional(&actor.ty) {
                Type::Kind(k) => {
                    let kind = &self.p.kinds[k.index()];
                    let f = kind.fields.get(field.index())?;
                    format!("actors.{}[*].{}", kind.name, f.decl.name)
                }
                _ => return None,
            },
        };
        for s in &pl.segs {
            match s {
                PlaceSeg::Index { .. } => pattern.push_str("[*]"),
                PlaceSeg::Field { base_ty, field } => match strip_optional(base_ty) {
                    Type::Record(r) => {
                        pattern.push('.');
                        pattern
                            .push_str(&self.p.records[r.index()].fields.get(field.index())?.name);
                    }
                    Type::V2 | Type::Vel2 => {
                        pattern.push_str(if field.index() == 0 { ".x" } else { ".y" })
                    }
                    _ => return None,
                },
            }
        }
        Some(pattern)
    }
}

fn strip_optional(t: &Type) -> &Type {
    match t {
        Type::Optional(t) => t,
        t => t,
    }
}

/// Whether a value of type `t` holds an array, at any depth of records
/// and unions.
pub(super) fn holds_array(p: &Program, t: &Type) -> bool {
    let mut todo = vec![t];
    let mut seen = Vec::new();
    while let Some(t) = todo.pop() {
        match t {
            Type::Array(..) => return true,
            Type::Record(r) if !seen.contains(&t) => {
                seen.push(t);
                todo.extend(p.records[r.index()].fields.iter().map(|f| &f.ty));
            }
            Type::Union(u) if !seen.contains(&t) => {
                seen.push(t);
                let variants = &p.unions[u.index()].variants;
                todo.extend(variants.iter().flat_map(|v| v.fields.iter().map(|f| &f.ty)));
            }
            _ => {}
        }
    }
    false
}
