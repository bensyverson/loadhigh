//! Hand-made LIR for ldh-opt's tests: a lowered program whose code a test
//! replaces with the blocks and routines it means to rewrite, so each
//! test states its input exactly.

use ldh_ir::lir::{Arith, Block, BlockId, FrameSpan, Op, Operand, Program, Routine, Term};
use ldh_tables::Scalar;

use crate::support::lower_text;

/// A lowered program, its first script's blocks to be replaced.
pub fn template() -> Program {
    lower_text(
        "p",
        "game P { target: dmg, edition: 1 }\nvar n: i16 = 0\n\
         fn half(p: i16) -> i16 { return p >> 1 }\n\
         scene Level {\n  loop {\n    n = half(n)\n    yield\n  }\n}\n",
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

/// The template with script 0's blocks and every routine replaced.
pub fn program(script: Vec<Block>, routines: Vec<Routine>) -> Program {
    let mut p = template();
    p.scripts[0].blocks = script;
    p.scripts[0].entry = 0;
    p.routines = routines;
    p.sound = None;
    p
}

pub fn tmp(index: u8, ty: Scalar) -> Operand {
    Operand::Tmp { index, ty }
}

pub fn abs(address: u16, ty: Scalar) -> Operand {
    Operand::Abs { address, ty }
}

pub fn imm(value: i64, ty: Scalar) -> Operand {
    Operand::Imm { value, ty }
}

pub fn copy(dst: Operand, src: Operand) -> Op {
    Op::Copy { dst, src }
}

pub fn add(dst: Operand, a: Operand, b: Operand) -> Op {
    Op::Bin {
        op: Arith::Add,
        dst,
        a,
        b,
    }
}

pub fn call(routine: usize, live_temps: u8) -> Op {
    Op::Call {
        routine,
        live_temps,
    }
}

pub fn block(ops: Vec<Op>, term: Term) -> Block {
    Block {
        file: "p.ldh".into(),
        line: 1,
        ops,
        term,
        trail: None,
    }
}

pub fn goto(b: BlockId) -> Term {
    Term::Goto(b)
}

/// A routine whose frame is `bytes` bytes from `address`.
pub fn routine(name: &str, blocks: Vec<Block>, address: u16, bytes: u16) -> Routine {
    Routine {
        name: name.into(),
        entry: 0,
        blocks,
        frame: Some(FrameSpan { address, bytes }),
        first_ptr: None,
    }
}

/// Every op of every block of script 0, in block order.
pub fn script_ops(p: &Program) -> Vec<Op> {
    p.scripts[0]
        .blocks
        .iter()
        .flat_map(|b| b.ops.clone())
        .collect()
}
