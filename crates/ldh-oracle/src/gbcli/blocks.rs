//! A boundary's long runs of adjacent fields, read as one block of memory
//! each (gbcli's `view memory`) after the boundary's run instead of a
//! read expression a byte: an array's elements join the trace (rulings ▸
//! Hundred-eighteenth round 1), and the music app's song alone is 1,211
//! bytes (06 ▸ Trace format, Revision 984).

use super::HarnessError;
use super::plan::{FieldRead, Plan, width};

/// A run of adjacent fields, `fields[first..first + count]`, whose bytes
/// a boundary reads as one block (gbcli's `view memory`): `len` bytes
/// from `at`.
#[derive(Clone, Debug)]
pub(super) struct Block {
    pub(super) at: u16,
    pub(super) len: u16,
    pub(super) first: usize,
    pub(super) count: usize,
}

/// The fewest adjacent bytes read as a block: below it, a read
/// expression a byte costs less than another request.
const BLOCK_BYTES: u16 = 64;

/// The runs of fields, in order, each starting where the last ended, at
/// least [`BLOCK_BYTES`] long (an array's elements, a record's leaves).
pub(super) fn blocks(fields: &[FieldRead]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut run: Option<Block> = None;
    for (i, f) in fields.iter().enumerate() {
        let w = width(&f.ty) as u16;
        let extends = run
            .as_ref()
            .is_some_and(|r| u32::from(r.at) + u32::from(r.len) == u32::from(f.at));
        match run.as_mut() {
            Some(r) if extends && r.len.checked_add(w).is_some() => {
                r.len += w;
                r.count += 1;
            }
            _ => {
                out.extend(run.take().filter(|r| r.len >= BLOCK_BYTES));
                run = Some(Block {
                    at: f.at,
                    len: w,
                    first: i,
                    count: 1,
                });
            }
        }
    }
    out.extend(run.filter(|r| r.len >= BLOCK_BYTES));
    out
}

impl Plan {
    /// The runs of adjacent fields a boundary reads as one block of
    /// memory each: the address and the length.
    pub fn blocks(&self) -> Vec<(u16, u16)> {
        self.blocks.iter().map(|b| (b.at, b.len)).collect()
    }

    /// The values [`Plan::decode`] takes: a boundary's read values for
    /// its expressions ([`Plan::boundary`]'s `read`, in order), with each
    /// block's bytes put where its fields are.
    pub fn splice(&self, exprs: &[i64], blocks: &[Vec<u8>]) -> Result<Vec<i64>, HarnessError> {
        if blocks.len() != self.blocks.len() {
            return Err(HarnessError::Pipe(format!(
                "{} blocks read where the layout reads {}",
                blocks.len(),
                self.blocks.len()
            )));
        }
        let mut out = Vec::with_capacity(self.read_count());
        let mut exprs = exprs.iter().copied();
        let mut take = |n: usize, out: &mut Vec<i64>| -> Result<(), HarnessError> {
            for _ in 0..n {
                out.push(exprs.next().ok_or_else(|| {
                    HarnessError::Pipe("fewer read values than the layout reads".into())
                })?);
            }
            Ok(())
        };
        let mut next = 0;
        for (b, bytes) in self.blocks.iter().zip(blocks) {
            if bytes.len() != usize::from(b.len) {
                return Err(HarnessError::Pipe(format!(
                    "{} bytes read at ${:04X} where the layout reads {}",
                    bytes.len(),
                    b.at,
                    b.len
                )));
            }
            let before: usize = self.fields[next..b.first]
                .iter()
                .map(|f| width(&f.ty))
                .sum();
            take(before, &mut out)?;
            out.extend(bytes.iter().map(|&v| i64::from(v)));
            next = b.first + b.count;
        }
        let rest = self.read_count() - out.len();
        take(rest, &mut out)?;
        Ok(out)
    }

    /// How many of a boundary's read values its expressions answer: all
    /// but the blocks' bytes.
    pub fn expr_count(&self) -> usize {
        self.read_count()
            - self
                .blocks
                .iter()
                .map(|b| usize::from(b.len))
                .sum::<usize>()
    }
}
