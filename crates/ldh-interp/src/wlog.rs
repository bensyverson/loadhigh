//! What a record carries beyond the compared state the program gives
//! (06 ▸ Trace format): the `ram` map cells it traces, whether it has the
//! write queue's `display`, and whether statements are named by source
//! line, with the tick's write log (`wrote`); and the write log itself.

use ldh_ir::Layout;
use ldh_ir::LayoutItem;
use ldh_ir::ast::Stmt;

use crate::exec::Exec;
use crate::place::{PlaceRef, Root, Seg};
use crate::value::{Storage, Val};

/// How `camera` is stored: a `v2` of `px`.
const CAMERA: Storage = Storage::Vec2(ldh_tables::Scalar::Px);
/// A part's variant, an enum member.
const PART: Storage = Storage::Scalar(ldh_tables::Scalar::U8);

/// The parts of the record a run asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TraceShape {
    /// `maps`: each traced cell, by map name, row and column (06: present
    /// when the layout lists any).
    pub cells: Vec<(String, u16, u16)>,
    /// `display`, the write queue's state (06: present when the program
    /// declares a write queue, which the ROM's layout says by listing
    /// `$display`).
    pub display: bool,
    /// `stream`, streaming's state (06 ▸ Streaming in the trace).
    pub stream: bool,
    /// Every array's leaves, `name[i]` and below (06 ▸ Trace format;
    /// rulings ▸ Hundred-eighteenth round 1): present when the layout
    /// places an element.
    pub arrays: bool,
    /// `at` and `wrote` name each statement by its source line (`@L61`, or
    /// `@<module>:L140` in a std module), and the record carries `wrote`;
    /// otherwise `at` names a statement by its kind (`set`, `if`), as the
    /// S2 prototype did for a program that asked for no lines.
    pub lines: bool,
}

impl TraceShape {
    /// The cells, `display`, `stream` and arrays a ROM's layout lists:
    /// every `maps.NAME.rRcC` path, `$display`, any `stream.` path (a
    /// sprite part's byte) and any element's path. The layout says nothing
    /// of lines, which the caller chooses.
    pub fn from_layout(layout: &Layout) -> Self {
        let mut shape = TraceShape::default();
        for item in &layout.items {
            match item {
                LayoutItem::Field { path, .. } => {
                    if let Some(cell) = cell_path(path) {
                        shape.cells.push(cell);
                    }
                    // A part's byte: the look is in `stream` (06 ▸ Trace
                    // format ▸ Streaming in the trace).
                    shape.stream |= path.starts_with("stream.");
                    shape.arrays |= element_path(path);
                }
                LayoutItem::Display(_) => shape.display = true,
                _ => {}
            }
        }
        shape
    }
}

/// Whether a layout path names an array's element (`vars.log[0]`,
/// `actors.Hero[0].bag[1]`): a `[` past an actor's slot.
fn element_path(path: &str) -> bool {
    let below = match path.strip_prefix("actors.") {
        Some(rest) => rest.split_once("].").map_or("", |(_, f)| f),
        None => path,
    };
    below.contains('[')
}

/// `maps.level.r11c19` as (`level`, 11, 19).
fn cell_path(path: &str) -> Option<(String, u16, u16)> {
    let rest = path.strip_prefix("maps.")?;
    let (map, cell) = rest.split_once('.')?;
    let (r, c) = cell.strip_prefix('r')?.split_once('c')?;
    Some((map.to_owned(), r.parse().ok()?, c.parse().ok()?))
}

impl<'a> Exec<'_, 'a> {
    /// Logs a write to `path` by the statement running now.
    pub(crate) fn log_path(&mut self, path: String) {
        if let Some(st) = self.world.cur {
            self.world.wlog.push((path, st));
        }
    }

    /// Logs a store of `value` at `p`, a compared field's leaves each once
    /// in declaration order (a `v2`'s `x` then `y`, a record's fields, a
    /// union's tag then its variant's payload), as
    /// the S2 prototype's `assign` logged them, an array's elements each
    /// as `name[i]` where the shape traces arrays. A local is not logged,
    /// nor is a ring's item, which the record does not trace.
    #[inline(never)]
    pub(crate) fn log_write(&mut self, p: &PlaceRef, value: &Val) {
        let (mut path, storage) = match p.root {
            Root::Local(_) | Root::BgPal => return,
            Root::Camera => ("camera".to_owned(), &CAMERA),
            Root::Part(a, part) => {
                let a = &self.model.typed.assets[a];
                let name = crate::rom_reads::part_path(&a.name, &a.parts[usize::from(part)].name);
                (name, &PART)
            }
            Root::Var(i) => {
                let f = &self.model.vars[i];
                (format!("vars.{}", f.name), &f.storage)
            }
            Root::Field(crate::memory::OwnerId::Scene, i) => {
                let f = &self.model.scenes[self.world.scene_index].fields[i];
                (format!("scene_fields.{}", f.name), &f.storage)
            }
            Root::Field(crate::memory::OwnerId::Actor { group, slot }, i) => {
                let def = &self.model.kinds[self.model.groups[group].kind];
                let f = &def.fields[i];
                (
                    format!("actors.{}[{slot}].{}", def.name, f.name),
                    &f.storage,
                )
            }
        };
        let mut storage = storage;
        for seg in &p.path {
            match (seg, storage) {
                (Seg::X, _) => {
                    path.push_str(".x");
                    break;
                }
                (Seg::Y, _) => {
                    path.push_str(".y");
                    break;
                }
                (Seg::Field(i), Storage::Record(id, fields)) => {
                    let name = &self.model.typed.records[id.index()].fields[*i].name;
                    path.push('.');
                    path.push_str(name);
                    storage = &fields[*i];
                }
                (Seg::Index(i), Storage::Array(elem, _)) if self.world.shape.arrays => {
                    path.push_str(&format!("[{i}]"));
                    storage = elem;
                }
                _ => return,
            }
        }
        let mut leaves = Vec::new();
        self.leaves(&path, value, storage, &mut leaves);
        for l in leaves {
            self.log_path(l);
        }
    }

    /// The written leaves under `path`, in order: a worklist, so a value
    /// nested deep costs heap, not stack (a write is logged at any depth).
    fn leaves(&self, path: &str, value: &Val, storage: &Storage, out: &mut Vec<String>) {
        let mut todo = vec![(path.to_owned(), value, storage)];
        while let Some((path, value, storage)) = todo.pop() {
            match (value, storage) {
                (Val::Vec2(..), _) => {
                    out.push(format!("{path}.x"));
                    out.push(format!("{path}.y"));
                }
                (Val::Record(vals), Storage::Record(id, fields)) => {
                    let decl = &self.model.typed.records[id.index()];
                    let parts = decl.fields.iter().zip(vals).zip(fields);
                    let parts: Vec<_> = parts
                        .map(|((f, v), s)| (format!("{path}.{}", f.name), v, s))
                        .collect();
                    todo.extend(parts.into_iter().rev());
                }
                // The tag, then the current variant's payload (trace.rs ▸
                // flatten).
                (Val::Variant(tag, payload), Storage::Union(id, variants)) => {
                    out.push(path.clone());
                    let Some((decl, storages)) = self.model.typed.unions[id.index()]
                        .variants
                        .get(*tag as usize)
                        .zip(variants.get(*tag as usize))
                    else {
                        continue;
                    };
                    let parts = decl.fields.iter().zip(payload).zip(storages);
                    let parts: Vec<_> = parts
                        .map(|((f, v), s)| (format!("{path}.{}", f.name), v, s))
                        .collect();
                    todo.extend(parts.into_iter().rev());
                }
                (Val::Array(items), Storage::Array(elem, _)) if self.world.shape.arrays => {
                    let parts: Vec<_> = items
                        .iter()
                        .enumerate()
                        .map(|(i, v)| (format!("{path}[{i}]"), v, &**elem))
                        .collect();
                    todo.extend(parts.into_iter().rev());
                }
                // Not traced (trace.rs ▸ flatten), so not a written leaf.
                (Val::Array(_) | Val::Ring(_) | Val::Variant(..) | Val::Text(_), _) => {}
                _ => out.push(path),
            }
        }
    }
}

/// How a record names statement `st`: its source line, or its kind.
pub fn statement_name(model: &crate::model::Model<'_>, st: &Stmt, lines: bool) -> String {
    if !lines {
        return crate::stmts::stmt_label(st).to_owned();
    }
    let o = &st.origin;
    let files = &model.program.files;
    match files.get(o.file.0 as usize) {
        Some(f) => {
            let line = f.source()[..(o.span.start as usize).min(f.source().len())]
                .matches('\n')
                .count()
                + 1;
            if files.len() == 1 {
                format!("@L{line}")
            } else {
                format!("@{}:L{line}", f.file_name())
            }
        }
        None => std_statement_name(model, st),
    }
}

/// A std module's statement: `@<module>:L<line>`, by the module's
/// embedded source.
fn std_statement_name(model: &crate::model::Model<'_>, st: &Stmt) -> String {
    let o = &st.origin;
    match model.program.std_source(o.file) {
        Some((module, source)) => {
            let line = source[..(o.span.start as usize).min(source.len())]
                .matches('\n')
                .count()
                + 1;
            format!("@{module}:L{line}")
        }
        None => format!("@file{}:{}", o.file.0, o.span.start),
    }
}
