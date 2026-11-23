//! Part 2 of the checker: the effect facts (writes, reads, waits) of every
//! body, and the rules that read them (03 ▸ Callables; 04 ▸ 4. Waiting).

mod binders;
mod body;
mod budget;
mod by_value;
mod call_order;
mod callable_waits;
mod callables;
mod calls;
mod cfg;
mod closed;
mod closure;
mod default_spawns;
mod default_trail;
mod emit_cycles;
mod emit_graph;
mod env;
mod facts;
mod finally_effect;
pub(crate) mod fixed_layer;
mod fontwait;
mod held;
mod hoist;
mod local;
mod loop_bound;
mod moves;
mod names;
mod never_waits;
mod off_trail;
mod paths;
mod pool_kills;
mod pool_members;
mod proc_task;
mod reach;
mod refwait;
mod scope;
mod site;
mod starts;
mod stops;
mod storage;
mod strays;
mod test_waits;
mod wait_nodes;
pub(crate) mod walk;

use std::collections::{HashMap, HashSet};

use ldh_diag::Diagnostic;

pub(crate) use by_value::Lent;
pub(crate) use closed::Closed;
pub(crate) use facts::SourceRange;
pub use facts::{Device, EffectFacts, Effects, Target, Waits, builtin_reads};

use body::BodyKind;
use local::Local;

use crate::program::CheckedProgram;

/// Computes every body's effect facts and the diagnostics of the rules
/// that read them.
pub(crate) fn analyze(program: &CheckedProgram<'_>) -> (EffectFacts, Vec<Diagnostic>) {
    let mut bodies = body::bodies(program.files);
    let (starts, defaults) = starts::Starts::collect(program, bodies.len());
    bodies.extend(defaults);
    let env = env::Env::of(program, starts);
    let locals: Vec<Local<'_>> = bodies
        .iter()
        .map(|b| local::local(program, b, &env))
        .collect();
    let index: HashMap<&str, usize> = bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b.kind, BodyKind::Fn | BodyKind::Proc | BodyKind::Task))
        .map(|(i, b)| (b.name, i))
        .collect();
    let external: HashMap<&str, &Effects> = program
        .symbols
        .modules
        .values()
        .flat_map(|m| m.effects.iter().map(|(k, e)| (*k, e)))
        .collect();
    let (effects, cycles) = closure::close(&bodies, &locals, &index, &external);
    // Each test's statements, walked as a body's are but read only by the
    // rules on its calls (callables.rs ▸ check_tests).
    let tests = body::tests(program.files);
    let test_locals: Vec<Local<'_>> = tests
        .iter()
        .map(|b| local::local(program, b, &env))
        .collect();

    let mut diags = Vec::new();
    let calls = callables::calls_by_callee(&locals);
    let ctx = callables::Context {
        bodies: &bodies,
        locals: &locals,
        effects: &effects,
        index: &index,
        expr_types: &program.expr_types,
        external: &external,
        unknown_callees: reach::unknown_callees(&bodies, &locals, &calls),
        unplaced_fns: reach::unplaced_fns(&bodies, &locals, &calls),
        calls,
        strays: strays::by_callee(program, &test_locals),
        param_defaults: env.starts.param_defaults(),
        tests: &tests,
        test_locals: &test_locals,
        start_calls: crate::decl_calls::start_task_calls(program),
    };
    diags.extend(callables::check(&ctx, &cycles));
    diags.extend(emit_cycles::check(&ctx));
    diags.extend(default_spawns::check(&ctx, &env.starts, program));
    diags.extend(default_trail::check(&ctx, &env, program));
    let killable = refwait::killable(program, &bodies, &locals);
    let tearing = budget::tearing_scenes(program);
    let mut stale_refs = HashSet::new();
    let mut lent_overlaps = HashMap::new();
    let mut actor_memo = by_value::ActorMemo::default();
    // A default's body is judged here once, where it is declared, not in
    // each body that runs it: exclusivity (by_value.rs) applies to its
    // calls as to any; it holds no statement, so cfg.rs, fontwait.rs and
    // finally_effect.rs find nothing in it, and it never waits, so
    // refwait.rs and budget.rs do not apply (review rv123 F3).
    for (b, l) in bodies.iter().zip(&locals) {
        lent_overlaps.extend(by_value::lent_overlaps(program, b, l, &ctx));
        diags.extend(cfg::check(b, l, &ctx));
        diags.extend(fontwait::check(b, l, &ctx));
        diags.extend(finally_effect::check(b, l, &ctx));
        diags.extend(by_value::check(program, b, l, &ctx, &mut actor_memo));
        if b.kind.may_wait() {
            let (d, stale) = refwait::check(program, b, l, &ctx, &killable);
            diags.extend(d);
            stale_refs.extend(stale);
            diags.extend(budget::check(program, b, l, &tearing));
        }
    }

    let mut facts = EffectFacts {
        wait_nodes: wait_nodes::wait_nodes(&bodies, &locals, &ctx),
        stop_nodes: stops::stop_nodes(&bodies, &locals, &index),
        whole_calls: call_order::whole_calls(&bodies, &locals, &index),
        callees_first: call_order::callees_first(&bodies, &locals, &index),
        stale_refs,
        killable: killable.into_keys().collect(),
        lent_overlaps,
        ..EffectFacts::default()
    };
    for (b, e) in bodies.iter().zip(effects) {
        // A default's effects reach the facts through each body that runs
        // it.
        if b.kind == BodyKind::Default {
            continue;
        }
        facts.bodies.insert(b.key, e);
        match b.kind {
            BodyKind::Fn | BodyKind::Proc | BodyKind::Task => {
                facts.callables.insert(b.name.to_owned(), b.key);
            }
            BodyKind::Script => {
                facts.owners.insert(b.name.to_owned(), b.key);
            }
            BodyKind::Handler => facts
                .handlers
                .entry(b.name.to_owned())
                .or_default()
                .push(b.key),
            BodyKind::Default | BodyKind::Test => {}
        }
    }
    (facts, diags)
}
