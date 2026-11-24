//! L-UNUSED (08 ▸ Lint catalog): a declaration nothing reads.
//!
//! Reach, each in the program's own files:
//! - an actor's or a scene's own field (not a root field such as `pos`,
//!   which the runtime reads, nor one a protocol conformance names, which
//!   is read through the protocol), read nowhere in the typed AST: bare in
//!   its owner (`combo`), through a reference (`h.combo`, `h?.combo`), as a
//!   scene's field (`Level.combo`), in any body, default or test;
//! - a local `let` or `var` declared by a statement, never read in its
//!   body (passing it `inout`, or calling a ring method on it, reads it);
//!   where its initializer is a proc call or an awaited task, "delete it"
//!   would drop the call's effect, so the remedy is the call without the
//!   binding, and the fix makes it (08 Revision 1151);
//! - a top-level `let` or `var`, an `sfx`, and a sprite's frame other than
//!   its first (which a sprite shows without being named), whose name no
//!   other token of the program's files spells. A top-level constant's use
//!   is folded to its value in the typed AST, so these are judged on the
//!   text: a name spelled anywhere else counts as used, so a shadowing
//!   local can hide an unused one but never flag a used one.
//!
//! Not judged: a parameter, a pattern's binder, an animation, and a test
//! (08's row names "a test never referenced"; nothing references a test
//! by name, so every test would be flagged).

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Arg, AssetKind, Callee, Expr, ExprKind, FieldIx, GlobalId, KindId, LocalSlot, Mutability, Name,
    Origin, PlaceBase, SceneId, Stmt, StmtKind, Sugar, Type, Wait,
};
use ldh_syntax::TokenKind;

use crate::Ctx;
use crate::walk::{self, Owner, Visit};

/// The fields read anywhere.
#[derive(Default)]
struct Reads<'a> {
    owner: Option<Owner>,
    kind_fields: HashSet<(KindId, FieldIx)>,
    scene_fields: HashSet<(SceneId, FieldIx)>,
    locals: HashSet<LocalSlot>,
    lets: Vec<&'a Stmt>,
    globals: HashSet<GlobalId>,
    /// Where a top-level constant's use was folded to its value.
    constants: Vec<Origin>,
}

impl<'a> Visit<'a> for Reads<'a> {
    fn declaring(&mut self, owner: Option<Owner>) {
        self.owner = owner;
    }

    fn enter(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Let { .. } => self.lets.push(s),
            StmtKind::Call(c) => self.call(c),
            _ => {}
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Name(Name::OwnerField(ix)) => match self.owner {
                Some(Owner::Kind(k)) => {
                    self.kind_fields.insert((k, *ix));
                }
                Some(Owner::Scene(s)) => {
                    self.scene_fields.insert((s, *ix));
                }
                _ => {}
            },
            ExprKind::Name(Name::SceneField(s, ix)) => {
                self.scene_fields.insert((*s, *ix));
            }
            ExprKind::Name(Name::Local(slot)) => {
                self.locals.insert(*slot);
            }
            ExprKind::Name(Name::Global(g)) => {
                self.globals.insert(*g);
            }
            ExprKind::Const(_) if e.origin.sugar == Some(Sugar::Constant) => {
                self.constants.push(e.origin);
            }
            ExprKind::Field { base, field } | ExprKind::OptField { base, field } => {
                if let Some(k) = kind_of(&base.ty) {
                    self.kind_fields.insert((k, *field));
                }
            }
            ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c),
            _ => {}
        }
    }
}

impl Reads<'_> {
    /// An `inout` argument, and the ring a ring method is called on, are
    /// read by the call.
    fn call(&mut self, c: &ldh_ir::ast::Call) {
        for a in &c.args {
            if let Arg::Inout(p) = a {
                self.inout(p);
            }
        }
        if let (Callee::Ring(_), Some(Arg::Value(e))) = (c.callee, c.args.first())
            && let ExprKind::Name(Name::Local(slot)) = e.kind
        {
            self.locals.insert(slot);
        }
    }
}

impl Reads<'_> {
    /// A place passed `inout`, a ring's receiver among them: the callee
    /// may read it.
    fn inout(&mut self, p: &ldh_ir::ast::Place) {
        match &p.base {
            PlaceBase::Name(Name::Local(slot)) => {
                self.locals.insert(*slot);
            }
            PlaceBase::Name(Name::OwnerField(ix)) => match self.owner {
                Some(Owner::Kind(k)) => {
                    self.kind_fields.insert((k, *ix));
                }
                Some(Owner::Scene(s)) => {
                    self.scene_fields.insert((s, *ix));
                }
                _ => {}
            },
            PlaceBase::Name(Name::SceneField(s, ix)) => {
                self.scene_fields.insert((*s, *ix));
            }
            PlaceBase::ActorField { actor, field } => {
                if let Some(k) = kind_of(&actor.ty) {
                    self.kind_fields.insert((k, *field));
                }
            }
            PlaceBase::Name(_) => {}
        }
    }
}

fn kind_of(ty: &Type) -> Option<KindId> {
    match ty {
        Type::Kind(k) => Some(*k),
        Type::Optional(inner) => kind_of(inner),
        _ => None,
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut reads = Reads::default();
    walk::declarations(cx, &mut reads);
    for u in walk::units(cx) {
        reads.owner = Some(u.owner);
        reads.locals.clear();
        reads.lets.clear();
        walk::unit(&u, &mut reads);
        out.extend(unread_locals(cx, &u, &reads));
    }
    out.extend(unread_fields(cx, &reads));
    out.extend(unnamed_tops(cx, &reads));
    out
}

fn unused(cx: &Ctx<'_>, at: Origin, what: &str, item: Option<&str>) -> Diagnostic {
    let d = cx.diag(Code::Unused, at, &[("what", what)]);
    match item {
        Some(i) => d.with_item(i),
        None => d,
    }
}

fn unread_locals(cx: &Ctx<'_>, u: &walk::Unit<'_>, reads: &Reads<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for s in &reads.lets {
        let StmtKind::Let { binder, value, .. } = &s.kind else {
            continue;
        };
        let Some(local) = u.body.locals.get(binder.slot.0 as usize) else {
            continue;
        };
        let Some(name) = &local.name else {
            continue;
        };
        if name.starts_with('_')
            || reads.locals.contains(&binder.slot)
            || !cx.own(s.origin)
            || s.origin.sugar.is_some()
        {
            continue;
        }
        let word = match local.mutability {
            Mutability::Let => "let",
            Mutability::Var => "var",
        };
        let at = if cx.own(binder.origin) {
            binder.origin
        } else {
            s.origin
        };
        let d = unused(cx, at, &format!("{word} {name}"), Some(&u.label));
        out.push(match effectful_call(value) {
            Some(call) => keep_the_call(cx, d, s, call),
            None => d,
        });
    }
    out
}

/// An initializer that is a whole proc call or awaited task: what a
/// statement can say alone, and what drops an effect if the `let` goes.
fn effectful_call(value: &Expr) -> Option<&Expr> {
    match &value.kind {
        ExprKind::Call(c) | ExprKind::ChainCall(c)
            if matches!(c.callee, Callee::Proc(_) | Callee::Task(_)) =>
        {
            Some(value)
        }
        ExprKind::Await(w) if matches!(&**w, Wait::Task(_)) => Some(value),
        _ => None,
    }
}

/// "Delete it" would drop the call's effect: the remedy says to call it
/// without the binding, and the fix does, deleting `let NAME = ` (08
/// Revision 1151).
fn keep_the_call(cx: &Ctx<'_>, d: Diagnostic, s: &Stmt, call: &Expr) -> Diagnostic {
    if !cx.own(call.origin) {
        return d;
    }
    let (start, end) = (
        s.origin.span.start as usize,
        call.origin.span.start as usize,
    );
    let src = cx.parse(s.origin).source();
    let (Some(head), true) = (src.get(start..end), start < end) else {
        return d;
    };
    let text = cx.text(call.origin).trim().to_owned();
    let remedy = format!("call it without the let: {text}");
    match d
        .clone()
        .with_fix(cx.parse(s.origin).span(start, end), head, "")
    {
        Ok(fixed) => Diagnostic {
            remedy: Some(remedy),
            ..fixed
        },
        Err(_) => d,
    }
}

fn unread_fields(cx: &Ctx<'_>, reads: &Reads<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, k) in cx.typed.kinds.iter().enumerate() {
        if !cx.in_program(k.origin) {
            continue;
        }
        let kind = KindId(i as u32);
        let conformed: HashSet<FieldIx> = k
            .conforms
            .iter()
            .flat_map(|c| c.fields.iter().copied())
            .collect();
        for (j, f) in k.fields.iter().enumerate() {
            let ix = FieldIx(j as u32);
            if f.root.is_some()
                || conformed.contains(&ix)
                || reads.kind_fields.contains(&(kind, ix))
                || !cx.own(f.decl.origin)
            {
                continue;
            }
            let what = format!("field {} of actor {}", f.decl.name, k.name);
            out.push(unused(
                cx,
                f.decl.origin,
                &what,
                Some(&format!("actor {}", k.name)),
            ));
        }
    }
    for (i, s) in cx.typed.scenes.iter().enumerate() {
        if !cx.in_program(s.origin) {
            continue;
        }
        let scene = SceneId(i as u32);
        for (j, f) in s.fields.iter().enumerate() {
            let ix = FieldIx(j as u32);
            if reads.scene_fields.contains(&(scene, ix)) || !cx.own(f.origin) {
                continue;
            }
            let what = format!("field {} of scene {}", f.name, s.name);
            out.push(unused(
                cx,
                f.origin,
                &what,
                Some(&format!("scene {}", s.name)),
            ));
        }
    }
    out
}

/// Top-level names judged on the text: how many times each identifier is
/// spelled across the program's files.
fn unnamed_tops(cx: &Ctx<'_>, reads: &Reads<'_>) -> Vec<Diagnostic> {
    let mut spelled: HashMap<&str, usize> = HashMap::new();
    for p in cx.parses {
        let src = p.source();
        for t in ldh_syntax::lex(src).0 {
            if t.kind == TokenKind::Ident {
                *spelled.entry(&src[t.start..t.end()]).or_default() += 1;
            }
        }
    }
    for o in &reads.constants {
        if cx.in_program(*o) {
            *spelled.entry(cx.text(*o).trim()).or_default() += 2;
        }
    }
    let once = |name: &str| spelled.get(name).copied().unwrap_or(0) <= 1;
    let mut out = Vec::new();
    for (i, g) in cx.typed.globals.iter().enumerate() {
        let read = reads.globals.contains(&GlobalId(i as u32));
        if cx.own(g.origin) && !read && once(&g.name) {
            let word = match g.mutability {
                Mutability::Let => "let",
                Mutability::Var => "var",
            };
            out.push(unused(cx, g.origin, &format!("{word} {}", g.name), None));
        }
    }
    let stamped = stamped_sprites(cx.typed);
    for (i, a) in cx.typed.assets.iter().enumerate() {
        if !cx.own(a.origin) {
            continue;
        }
        match a.kind {
            AssetKind::Sfx if once(&a.name) => {
                out.push(unused(cx, a.origin, &format!("sfx {}", a.name), None));
            }
            // `stamp` draws a frame by its number, so a stamped sprite's
            // frames are read without being named.
            AssetKind::Sprite if stamped.reads(i) => {}
            AssetKind::Sprite => {
                for m in a.members.iter().skip(1) {
                    if once(m) {
                        let what = format!("frame {m} of sprite {}", a.name);
                        out.push(unused(cx, a.origin, &what, None));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The sprites a `stamp` draws, which it reads frame by frame number.
enum Stamped {
    /// The sprites (by place in the typed AST's assets) some stamp names.
    Some(HashSet<usize>),
    /// A stamp's sprite is held in a place: any sprite may be drawn.
    Any,
}

impl Stamped {
    fn reads(&self, asset: usize) -> bool {
        match self {
            Stamped::Some(s) => s.contains(&asset),
            Stamped::Any => true,
        }
    }
}

fn stamped_sprites(p: &ldh_ir::ast::Program) -> Stamped {
    let mut named = HashSet::new();
    for c in ldh_ir::canvas::stamps::calls(p) {
        match ldh_ir::canvas::stamps::sprite_of(c) {
            Some(a) => {
                named.insert(a.index());
            }
            None => return Stamped::Any,
        }
    }
    Stamped::Some(named)
}
