//! Field defaults the lowering cannot fold (leaf IH2f7A): a default that
//! calls a `fn` or a `proc`, reads an earlier field or `self`, or holds a
//! reference. The owner's start image holds zero for each such field
//! (statics.rs), and a routine per owner computes them in declaration
//! order, as the interpreter's `start_fields` does (ldh-interp
//! lifecycle.rs): a kind's spawn routine calls it with the new slot as its
//! base, after the image and before the spawner's arguments are stored, so
//! a default reads the new actor's earlier fields and never an argument
//! (04 ▸ 3 ▸ Spawn at the statement: defaults, then the arguments, which
//! are evaluated after the defaults too, spawn_args.rs); a
//! scene's start calls it after the record's image and before its map's
//! legend spawns (ldh-interp lifecycle.rs ▸ start_scene). Like power-on's
//! starts (power_on.rs), the code is lowered with the trails, so the
//! callables it calls are lowered as routines, then taken out as the
//! owner's routine (program.rs; lir::Program::field_defaults).
//!
//! A default whose code kills, spawns or emits is lowered like any code of
//! the owner (procs that do are placed in it, placed.rs), `Base` the new
//! slot: a kill of the new actor ends the routine after zeroing the folded
//! fields below the field being computed (those it computed are zero
//! already), as the interpreter's defaults leave every field below the
//! kill zero (04 ▸ 3), and a kill of the spawner is seen by the spawner's
//! own code at the end of its statement holding the spawn (kills.rs ▸
//! stop_after_spawn; question 366). One that goes to a scene, runs a
//! `cut`, awaits a task or suspends is D-DEFAULT-NEEDS-TRAIL (question 952
//! (a); rulings ▸ Hundred-seventeenth round 1); the refusal by name here
//! stays behind the checker, as defense in depth.

use ldh_ir::ast::{self, ExprKind, Name, PlaceBase, StmtKind};
use ldh_ir::lir::{EndAction, ScriptOwner, Term};

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::model::Model;
use crate::statics::Statics;

/// Each owner with computed defaults and its code: kinds in walk order,
/// then scenes. A kind no slot group holds is never spawned, so it has
/// none.
pub(crate) fn code(
    m: &Model<'_>,
    statics: &Statics,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<Vec<(ScriptOwner, ScriptCode)>, LowerError> {
    let p = m.p;
    let mut out = Vec::new();
    let kinds = statics
        .kind_defaults
        .iter()
        .enumerate()
        .filter_map(|(ki, fs)| {
            let spawned = statics.groups.iter().any(|g| g.kind == ki);
            (spawned && !fs.is_empty()).then_some((ScriptOwner::Kind(ki), fs))
        });
    let scenes = (statics.scene_defaults.iter().enumerate())
        .filter(|(_, fs)| !fs.is_empty())
        .map(|(si, fs)| (ScriptOwner::Scene(si), fs));
    for (owner, fields) in kinds.chain(scenes).collect::<Vec<_>>() {
        let decls: Vec<&ast::FieldDecl> = match owner {
            ScriptOwner::Kind(k) => p.kinds[m.kinds[k].index()]
                .fields
                .iter()
                .map(|f| &f.decl)
                .collect(),
            ScriptOwner::Scene(s) => p.scenes[m.scenes[s].index()].fields.iter().collect(),
        };
        let stmts: ast::Block = fields
            .iter()
            .map(|&fi| assign(decls[fi], fi))
            .collect::<Result<_, _>>()
            .map_err(|o| LowerError::Internal(format!("{}: a computed default", m.at(&o))))?;
        refuse_effects(m, &stmts)?;
        let o = stmts[0].origin;
        let mut l = Lower::new(
            m,
            statics,
            owner,
            EndAction::Ret,
            site_count,
            site_pooled,
            literals,
        );
        l.turn = Turn::NESTED;
        let entry = l.new_block(&o);
        l.enter(entry);
        for (&fi, stmt) in fields.iter().zip(&stmts) {
            l.stops.zero = zeroed_below(statics, owner, fi);
            l.block(&vec![stmt.clone()])?;
        }
        if l.reached() {
            l.finish(&o, Term::Return);
        }
        out.push((owner, l.finish_script(entry)));
    }
    Ok(out)
}

/// The leaves of the folded fields below field `fi` of a kind: the start
/// image holds their defaults, which a kill of the new actor must undo
/// (ldh-interp lifecycle.rs ▸ start_fields zeroes every field below it).
/// A computed field's image is zero already.
fn zeroed_below(
    statics: &Statics,
    owner: ScriptOwner,
    fi: usize,
) -> Vec<(u16, ldh_tables::Scalar)> {
    let ScriptOwner::Kind(k) = owner else {
        return Vec::new();
    };
    let computed = &statics.kind_defaults[k];
    (fi + 1..)
        .map_while(|i| {
            statics
                .kind_slot(k, ast::FieldIx(i as u32))
                .ok()
                .map(|s| (i, s))
        })
        .filter(|(i, _)| !computed.contains(i))
        .flat_map(|(_, slot)| slot.leaves.iter().map(|l| (slot.offset + l.rel, l.ty)))
        .collect()
}

/// `field = its default`, the statement the owner's start runs for it;
/// the field's origin when it has no default (never, for a field
/// statics.rs found computed).
pub(crate) fn assign(d: &ast::FieldDecl, fi: usize) -> Result<ast::Stmt, ast::Origin> {
    let value = d.default.clone().ok_or(d.origin)?;
    let name = Name::OwnerField(ast::FieldIx(fi as u32));
    Ok(ast::Stmt {
        origin: value.origin,
        kind: StmtKind::Assign {
            place: ast::Place::base(d.ty.clone(), d.origin, PlaceBase::Name(name)),
            value,
        },
    })
}

/// Refuses defaults whose code can go to a scene, run a `cut`, `await` a
/// task or `suspend`, through any chain of calls: the checker refuses them
/// (D-DEFAULT-NEEDS-TRAIL, question 952 (a); rulings ▸ Hundred-seventeenth
/// round 1), so only a tree whose verdict was forced reaches this, and the
/// interpreter stops the run at them (a stop outside any trail, ldh-interp
/// error.rs ▸ outside_trail; a `suspend` with no trail to issue as,
/// control.rs ▸ suspend_stmt), so there is nothing to agree with. A
/// `suspend` lowered here took a site numbered for the defaults' routine,
/// which is no script, and ldh-gb read past its scripts (review rv186 F3).
fn refuse_effects(m: &Model<'_>, stmts: &ast::Block) -> Result<(), LowerError> {
    for d in stmts {
        let mut effect = false;
        crate::reach::visit_reach(m, &vec![d.clone()], &mut |s| {
            effect |= matches!(
                s.kind,
                StmtKind::Goto { .. } | StmtKind::Cut { .. } | StmtKind::Suspend { .. }
            ) || crate::reach::stmt_roots(s).into_iter().any(awaits);
        });
        if effect {
            return Err(LowerError::Unsupported {
                what: "a field default whose code can go to a scene, run a `cut`, await a task or suspend (D-DEFAULT-NEEDS-TRAIL: the checker refuses it)".into(),
                at: m.at(&d.origin),
            });
        }
    }
    Ok(())
}

/// Whether `e` holds an `await`.
fn awaits(e: &ast::Expr) -> bool {
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        if matches!(e.kind, ExprKind::Await(_)) {
            return true;
        }
        stack.extend(crate::reach::expr_children(e));
    }
    false
}
