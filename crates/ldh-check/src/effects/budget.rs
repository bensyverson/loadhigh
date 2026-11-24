//! D-WRITES-EXCEED-BUDGET (04 ▸ 7): a constant-size tick whose background
//! writes, charged `length + E` per queue entry plus the visible lane's
//! group header H once in the tick (rulings ▸ Twenty-fifth round 7), sum
//! over the budget B.
//!
//! What this stage can size: `blit` of a named picture at literal
//! coordinates (one entry per tile row, its declared width in bytes, when
//! the row does not cross the map's last column, which is
//! D-BLIT-OUTSIDE-MAP's), `settile` (one byte), and
//! `clear` (rulings ▸ Eighty-eighth round 7 (c), question 520 (c)):
//! `clear(bg)` the whole hardware map, `clear(fixed)` the declared rows of
//! the body's scene (fixed_layer.rs), each as ldh-target shapes it, so in
//! an actor's body, which knows no scene, `clear(fixed)` is not sized.
//! A tick runs from one wait to the next in one body; the first tick of a
//! scene's script is behind the scene's implicit cut, and `cut { }`,
//! `allow tear { }` and `scene … allow tear` are not budgeted.
//!
//! Known gaps, each a missed check rather than a false error: the other
//! trails' writes in the same tick, a scene's worst `animtiles` tick (08's
//! `plus 69`), `text`, writes made in a called proc, writes to a `double`
//! map. They need the
//! write-queue shaping function and the rest of the target profile's cost
//! model (06 ▸ The target seam).

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node, Stmt, StmtKind};
use ldh_target::{FixedLayer, WriteBudget};

use super::body::{Body, BodyKind};
use super::callables::head;
use super::fixed_layer;
use super::local::Local;
use crate::check_sources::DEFAULT_TARGET;
use crate::program::CheckedProgram;

/// The budget B, per-entry charge E and group header H (04 ▸ 7; 06 ▸ The
/// target seam), from the profile of the target the checker checks for, as
/// voices.rs reads its voices.
fn figures() -> &'static WriteBudget {
    &DEFAULT_TARGET.profile().write_budget
}

/// One write's size: bytes and queue entries.
#[derive(Clone, Copy, Default)]
struct Size {
    bytes: u32,
    entries: u32,
}

impl Size {
    fn charge(self) -> u32 {
        self.bytes + self.entries * figures().entry
    }
}

/// `tearing` is [`tearing_scenes`]'s, found once for every body.
pub(crate) fn check(
    program: &CheckedProgram<'_>,
    body: &Body<'_>,
    local: &Local<'_>,
    tearing: &HashSet<&str>,
) -> Vec<Diagnostic> {
    if body.scene.is_some_and(|s| tearing.contains(s)) {
        return Vec::new();
    }
    let mut b = Budget {
        program,
        body,
        local,
        out: Vec::new(),
        reported: false,
        fixed: std::cell::OnceCell::new(),
    };
    let exempt = body.kind == BodyKind::Script && body.scene.is_some();
    b.seq(&body.stmts, Tick { sum: 0, exempt });
    b.out
}

/// The current tick: its constant-size charge so far, and whether it is
/// behind a cut.
#[derive(Clone, Copy)]
struct Tick {
    sum: u32,
    exempt: bool,
}

struct Budget<'c, 'a> {
    program: &'c CheckedProgram<'a>,
    body: &'c Body<'a>,
    local: &'c Local<'a>,
    out: Vec<Diagnostic>,
    /// One report per tick.
    reported: bool,
    /// The body's scene's fixed layer, read once at its first
    /// `clear(fixed)` (review rv107 F5: once per clear was quadratic).
    fixed: std::cell::OnceCell<Option<FixedLayer>>,
}

impl<'a> Budget<'_, 'a> {
    fn seq(&mut self, stmts: &[Stmt<'a>], mut t: Tick) -> Tick {
        for s in stmts {
            t = self.stmt(*s, t);
        }
        t
    }

    fn new_tick(&mut self) -> Tick {
        self.reported = false;
        Tick {
            sum: 0,
            exempt: false,
        }
    }

    fn stmt(&mut self, s: Stmt<'a>, t: Tick) -> Tick {
        let n = s.syntax();
        match s.kind() {
            StmtKind::Wait | StmtKind::Yield | StmtKind::Await => self.new_tick(),
            StmtKind::Cut => self.new_tick(),
            // Text in a variable font is a primitive wait (04 §7 ▸ Fonts in
            // text); the tick its last tile is queued in is charged nothing
            // here, like every `text`.
            StmtKind::Text if self.local.primitive_wait(n) => self.new_tick(),
            // An awaited value, `let n = await t()` or `x = await t()`,
            // splits the tick as an await statement does.
            StmtKind::Let | StmtKind::Var | StmtKind::Assign
                if n.children().any(|c| c.kind() == NodeKind::AwaitExpr) =>
            {
                self.new_tick()
            }
            StmtKind::Allow => t,
            StmtKind::Call => {
                let Some(size) = self.size(n) else { return t };
                let sum = t.sum + size.charge();
                // The tick's writes share one group header.
                if sum + figures().group_header > figures().budget && !t.exempt && !self.reported {
                    self.reported = true;
                    let d = self.report(n, size);
                    // Behind a cut the write lands with the screen off,
                    // which a body that may wait can take: the screen then
                    // blanks for it, so a suggestion (diagnostics audit ▸
                    // Part 1).
                    let d = if self.body.kind.may_wait() {
                        crate::insertion::enclosed(d, self.body.parse, n.range().0, "cut")
                    } else {
                        d
                    };
                    self.out.push(d);
                }
                Tick { sum, ..t }
            }
            _ => {
                let blocks: Vec<_> = s.blocks().collect();
                if blocks.is_empty() {
                    return t;
                }
                // Each branch from the same start; after them, the
                // heaviest end. A loop's body is read once.
                let mut end = t;
                for b in blocks {
                    let e = self.seq(&b.stmts().collect::<Vec<_>>(), t);
                    if e.sum > end.sum || e.exempt != t.exempt {
                        end = e;
                    }
                }
                end
            }
        }
    }

    fn report(&self, n: Node<'a>, size: Size) -> Diagnostic {
        let stmt = head(n.text());
        let stmt = stmt
            .strip_suffix(')')
            .and_then(|s| s.split_once('('))
            .map_or(stmt.clone(), |(f, args)| {
                format!("{f} {}", args.split(',').next().unwrap_or("").trim())
            });
        let (bytes, entries) = (size.bytes.to_string(), size.entries.to_string());
        let f = figures();
        let total = (size.charge() + f.group_header).to_string();
        self.body.at(
            Code::WritesExceedBudget,
            n,
            &[
                ("stmt", &stmt),
                ("bytes", &bytes),
                ("entries", &entries),
                ("e", &f.entry.to_string()),
                ("h", &f.group_header.to_string()),
                ("total", &total),
                ("b", &f.budget.to_string()),
            ],
        )
    }

    /// The constant size of a call statement's background write, when this
    /// stage can know it.
    fn size(&self, call: Node<'a>) -> Option<Size> {
        let callee = call.child(NodeKind::Place)?.words().next()?.text;
        let args: Vec<Node<'a>> = call
            .child(NodeKind::Args)?
            .children()
            .filter_map(|a| a.children().next())
            .collect();
        match callee {
            "settile" | "repaint" => Some(Size {
                bytes: 1,
                entries: 1,
            }),
            "blit" => {
                let [pic, col, _row] = args.as_slice() else {
                    return None;
                };
                let (w, h) = picture_size(self.program, pic.text())?;
                let col: u32 = col.text().parse().ok()?;
                let (cols, rows) = (w / 8, h / 8);
                // A row that crosses the map's last column is
                // D-BLIT-OUTSIDE-MAP's (elab/blit_bounds.rs).
                let width = u32::from(DEFAULT_TARGET.profile().maps.width_tiles);
                (col + cols <= width).then_some(Size {
                    bytes: cols * rows,
                    entries: rows,
                })
            }
            "clear" => {
                let [layer] = args.as_slice() else {
                    return None;
                };
                let p = DEFAULT_TARGET.profile();
                let writes = match layer.text().trim() {
                    "bg" => p.clear_bg(),
                    "fixed" => {
                        let (program, scene) = (self.program, self.body.scene?);
                        let l = self
                            .fixed
                            .get_or_init(|| fixed_layer::of_scene(program, scene))
                            .as_ref()?;
                        p.clear_fixed(&l.rows(&p.screen))
                    }
                    _ => return None,
                };
                let entries: Vec<_> = writes.iter().flat_map(|w| figures().shape(*w)).collect();
                Some(Size {
                    bytes: entries.iter().map(|e| u32::from(e.length)).sum(),
                    entries: u32::try_from(entries.len()).ok()?,
                })
            }
            _ => None,
        }
    }
}

/// A picture's declared size in pixels, `picture NAME WxH …`, or a
/// canvas's, `canvas NAME WxH`, which `blit` shows as it shows a picture
/// (03 ▸ A canvas).
fn picture_size(program: &CheckedProgram<'_>, name: &str) -> Option<(u32, u32)> {
    for parse in program.files {
        for item in parse.file().items() {
            let shown = matches!(item.kind, ItemKind::Picture | ItemKind::Canvas);
            if !shown || item.name().is_none_or(|n| n.text != name) {
                continue;
            }
            let text = Node::new(item.syntax(), item.source_text()).text();
            return text.split_whitespace().find_map(|w| {
                let (a, b) = w.split_once('x')?;
                Some((a.parse().ok()?, b.parse().ok()?))
            });
        }
    }
    None
}

/// Every scene that allows tearing. Found once: a scan of the items for
/// each scene's body made a program of n scenes cost n² (leaf `J5Ak0Y`).
pub(crate) fn tearing_scenes<'a>(program: &CheckedProgram<'a>) -> HashSet<&'a str> {
    let mut out = HashSet::new();
    for p in program.files {
        for i in p.file().items() {
            if i.kind == ItemKind::Scene
                && i.item_words().iter().any(|w| w.text == "tear")
                && let Some(n) = i.name()
            {
                out.insert(n.text);
            }
        }
    }
    out
}
