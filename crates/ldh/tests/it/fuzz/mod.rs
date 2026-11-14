//! The fuzzer's tests: crates/ldh-fuzz has no harness of its own, and this
//! binary already links every crate it drives (AGENTS.md: one test binary
//! per crate). `campaign` holds the bounded run of the warm suite and the
//! pre-release suite's long one.

mod campaign;
mod corpus;
mod keys;
mod minimize;
mod mutate;
mod props;
mod rng;
mod rv67c;
mod rv68c;
mod typed_ast;
mod typed_ast_rules;
