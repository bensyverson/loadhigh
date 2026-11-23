//! Canvases as both executors lay them out (04 §7 ▸ Canvases; 06 ▸ Memory
//! layout ▸ Canvases, Revision 1545): the one reading the interpreter, the
//! lowering and the oracle share, so a canvas's bytes, its tile order,
//! where it lives and its checksum cannot drift between them.
//!
//! - **The buffer** is 16 bytes a tile in the tile-data format (two bit
//!   planes a pixel row, the low plane first, bit 7 the leftmost pixel; an
//!   ink's bit 0 in the low plane and bit 1 in the high). Its tiles are
//!   numbered column by column, tile (tx, ty) being `tx × rows + ty`, so a
//!   column of pixels is one run of bytes two apart (05-kernel-draw ▸ Cost:
//!   `vline`), and the trickle's tile order is that numbering.
//! - **Where it lives**: in the scene union, reset to ink 0 at each start
//!   of its scene, when it is not `saved` and one scene alone names it;
//!   otherwise with the `var`s, ink 0 from power-on. [`Naming`] is the
//!   reading of "names" 04 Revision 1594 states: a scene's start and code,
//!   the code of each kind it can hold, and every callable and default
//!   those reach. (ldh-check's canvas_size.rs walks the same reading for
//!   D-CANVAS-SIZE.)
//! - **The trace's `sum`** is [`sum`] of the buffer's bytes in order, on
//!   both sides (06 ▸ Trace format ▸ Canvases in the trace).
//! - **Its save record** is its buffer, tagged by its name and size
//!   ([`save_tag`]), after the saved `var`s' records, canvases in
//!   declaration order.

use std::collections::{BTreeSet, HashSet};

use crate::ast::{
    self, AssetData, AssetId, Callee, DefaultOf, ExprKind, Name, Program, SceneId, StmtKind,
};
use crate::reach::{default_of, expr_children, stmt_roots};
use crate::spawns::Spawns;

/// A tile's bytes in the buffer.
pub const TILE_BYTES: usize = 16;

/// One canvas: its asset, its size in tiles, whether it is `saved`, and
/// the scene whose state it is, if it is one scene's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canvas {
    pub asset: AssetId,
    /// Its width in tiles.
    pub cols: u8,
    /// Its height in tiles.
    pub rows: u8,
    pub saved: bool,
    /// The scene whose state it is: the one scene that names it, when it
    /// is not `saved`. None for program state.
    pub scene: Option<SceneId>,
}

impl Canvas {
    /// Its tiles.
    pub fn tiles(&self) -> u16 {
        u16::from(self.cols) * u16::from(self.rows)
    }

    /// Its buffer's bytes.
    pub fn bytes(&self) -> usize {
        usize::from(self.tiles()) * TILE_BYTES
    }

    /// Its width in pixels.
    pub fn width(&self) -> u16 {
        u16::from(self.cols) * 8
    }

    /// Its height in pixels.
    pub fn height(&self) -> u16 {
        u16::from(self.rows) * 8
    }

    /// The tile pixel (`x`, `y`) is in, by the column-by-column numbering;
    /// None outside the canvas.
    pub fn tile_of(&self, x: u16, y: u16) -> Option<u16> {
        (x < self.width() && y < self.height()).then(|| (x / 8) * u16::from(self.rows) + y / 8)
    }

    /// The buffer offset of pixel (`x`, `y`)'s low-plane byte (its high
    /// plane's is the next) and its bit's mask; None outside the canvas.
    pub fn pixel_at(&self, x: u16, y: u16) -> Option<(usize, u8)> {
        let t = self.tile_of(x, y)?;
        let at = usize::from(t) * TILE_BYTES + usize::from(y % 8) * 2;
        Some((at, 0x80 >> (x % 8)))
    }

    /// The map cell of the canvas's tile at (`col`, `row`) of it, as the
    /// tile's number among the canvas's own (what `blit` writes, offset by
    /// the canvas's first slot).
    pub fn tile_at_cell(&self, col: u8, row: u8) -> u16 {
        u16::from(col) * u16::from(self.rows) + u16::from(row)
    }
}

/// A program's canvases, in declaration order, and which scenes name each.
#[derive(Default)]
pub struct CanvasSet {
    pub list: Vec<Canvas>,
    pub naming: Naming,
}

/// Every canvas of `p`, in declaration order, and the scenes naming each.
pub fn canvases(p: &Program) -> CanvasSet {
    let decls: Vec<(AssetId, u8, u8, bool)> = crate::ast::declaration_order(p)
        .into_iter()
        .filter_map(|d| match d.data {
            AssetData::Canvas { size, saved } => {
                let id = p.assets.iter().position(|a| std::ptr::eq(a, d))?;
                let cols = u8::try_from(size.width / 8).ok()?;
                let rows = u8::try_from(size.height / 8).ok()?;
                Some((AssetId(id as u32), cols, rows, saved))
            }
            _ => None,
        })
        .collect();
    if decls.is_empty() {
        return CanvasSet::default();
    }
    let ids: HashSet<AssetId> = decls.iter().map(|d| d.0).collect();
    let naming = Naming::new(p, &ids);
    let list = decls
        .into_iter()
        .map(|(asset, cols, rows, saved)| {
            let mut by = naming.scenes_naming(asset);
            let scene = match (saved, by.next(), by.next()) {
                (false, Some(s), None) => Some(s),
                _ => None,
            };
            Canvas {
                asset,
                cols,
                rows,
                saved,
                scene,
            }
        })
        .collect();
    CanvasSet { list, naming }
}

/// The trace's 16-bit checksum of a canvas's buffer (06 ▸ Trace format ▸
/// Canvases in the trace): CRC-16/CCITT-FALSE over its bytes in order
/// (polynomial 0x1021, from 0xFFFF, no reflection), so a pixel moved, not
/// only one changed, changes it.
pub fn sum(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in bytes {
        crc ^= u16::from(b) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// A `saved` canvas's record tag in the save image: [`crate::sav::tag`]
/// of its name and its size's form (`canvas128x96`), so a canvas resized
/// keeps no old pixels.
pub fn save_tag(name: &str, c: &Canvas) -> u16 {
    crate::sav::tag(name, &format!("canvas{}x{}", c.width(), c.height()))
}

/// Which scenes name which canvases.
#[derive(Default)]
pub struct Naming {
    /// Each scene's named canvases, by scene index.
    named: Vec<BTreeSet<AssetId>>,
}

impl Naming {
    /// The reading for `canvases` over every scene of `p`.
    pub fn new(p: &Program, canvases: &HashSet<AssetId>) -> Naming {
        let spawns = Spawns::new(p);
        let named = (0..p.scenes.len())
            .map(|i| Walk::of_scene(p, &spawns, SceneId(i as u32), canvases))
            .collect();
        Naming { named }
    }

    /// The scenes that name canvas `c`, in index order.
    pub fn scenes_naming(&self, c: AssetId) -> impl Iterator<Item = SceneId> + '_ {
        (self.named.iter().enumerate())
            .filter(move |(_, s)| s.contains(&c))
            .map(|(i, _)| SceneId(i as u32))
    }

    /// The canvases scene `s` names, by asset id.
    pub fn named_by(&self, s: SceneId) -> impl Iterator<Item = AssetId> + '_ {
        self.named.get(s.index()).into_iter().flatten().copied()
    }

    /// Whether scene `s` names canvas `c`.
    pub fn names(&self, s: SceneId, c: AssetId) -> bool {
        self.named.get(s.index()).is_some_and(|n| n.contains(&c))
    }
}

/// One scene's walk: a worklist over its start and code, each kind it can
/// hold, and every callable and default they reach, so a deep expression
/// or a long chain of calls costs heap, not stack. Each callable and
/// default is entered once.
struct Walk<'p> {
    p: &'p Program,
    canvases: &'p HashSet<AssetId>,
    blocks: Vec<&'p ast::Block>,
    exprs: Vec<&'p ast::Expr>,
    entered: Vec<bool>,
    defaults: HashSet<DefaultOf>,
    named: BTreeSet<AssetId>,
}

impl<'p> Walk<'p> {
    fn of_scene(
        p: &'p Program,
        spawns: &Spawns<'p>,
        scene: SceneId,
        canvases: &'p HashSet<AssetId>,
    ) -> BTreeSet<AssetId> {
        let mut w = Walk {
            p,
            canvases,
            blocks: Vec::new(),
            exprs: Vec::new(),
            entered: vec![false; p.callables.len()],
            defaults: HashSet::new(),
            named: BTreeSet::new(),
        };
        let s = &p.scenes[scene.index()];
        w.owner(s.fields.iter(), &s.handlers, &s.script);
        for setting in &s.settings {
            if let ast::SceneSetting::Map(e) = setting {
                w.exprs.push(e);
            }
        }
        let mut kinds: Vec<_> = spawns.scene(scene).into_iter().map(|x| x.kind).collect();
        kinds.sort();
        kinds.dedup();
        for k in kinds {
            let d = &p.kinds[k.index()];
            w.owner(d.fields.iter().map(|f| &f.decl), &d.handlers, &d.script);
        }
        w.run();
        w.named
    }

    fn owner(
        &mut self,
        fields: impl Iterator<Item = &'p ast::FieldDecl>,
        handlers: &'p [ast::Handler],
        script: &'p ast::Body,
    ) {
        self.exprs.extend(fields.filter_map(|f| f.default.as_ref()));
        for h in handlers {
            self.exprs.extend(h.when.as_ref());
            if let ast::Trigger::When(e) = &h.trigger {
                self.exprs.push(e);
            }
            self.blocks.push(&h.body.block);
        }
        self.blocks.push(&script.block);
    }

    fn run(&mut self) {
        loop {
            if let Some(b) = self.blocks.pop() {
                self.block(b);
            } else if let Some(e) = self.exprs.pop() {
                self.expr(e);
            } else {
                return;
            }
        }
    }

    fn block(&mut self, block: &'p ast::Block) {
        let mut found: Vec<&'p ast::Stmt> = Vec::new();
        crate::reach::visit(block, &mut |s| found.push(s));
        for s in found {
            if let StmtKind::Call(c) | StmtKind::Await(ast::Wait::Task(c)) = &s.kind {
                self.call(c);
            }
            self.exprs.extend(stmt_roots(s));
        }
    }

    fn expr(&mut self, e: &'p ast::Expr) {
        match &e.kind {
            ExprKind::Name(Name::Asset(id)) if self.canvases.contains(id) => {
                self.named.insert(*id);
            }
            ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(c),
            ExprKind::Await(w) => {
                if let ast::Wait::Task(c) = &**w {
                    self.call(c);
                }
            }
            ExprKind::Default(d) => {
                if self.defaults.insert(*d)
                    && let Some(x) = default_of(self.p, d)
                {
                    self.exprs.push(x);
                }
            }
            _ => {}
        }
        self.exprs.extend(expr_children(e));
    }

    fn call(&mut self, c: &'p ast::Call) {
        if let Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) = c.callee
            && let Some(seen) = self.entered.get_mut(id.index())
            && !*seen
        {
            *seen = true;
            self.blocks.push(&self.p.callables[id.index()].body.block);
        }
    }
}
