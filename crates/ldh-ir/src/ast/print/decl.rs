//! Printing declarations, in [`Program`]'s field order.

use super::words::button;
use super::{Printer, Scope};
use crate::ast::decl::{
    CallableKind, Edge, FieldDecl, Handler, HitTarget, KindDecl, Owner, Pass, Program,
    RasterTarget, SceneDecl, SceneSetting, Trigger, Voice,
};
use crate::ast::stmt::{Body, Mutability};
use crate::ast::ty::{CallableId, KindId, SceneId, Type};

impl Printer<'_> {
    pub(super) fn write_program(&self, out: &mut String) {
        let p: &Program = self.program;
        if let Some(game) = &p.game {
            let mut settings = vec![format!("target: {}", game.target.name())];
            if let Some(e) = game.edition {
                settings.push(format!("edition: {e}"));
            }
            if let Some(r) = game.rom.spelling() {
                settings.push(format!("rom: {r}"));
            }
            if let Some(s) = game.sram {
                settings.push(format!("sram: {s}"));
            }
            if let Some(n) = game.save_slots {
                settings.push(format!("save_slots: {n}"));
            }
            if let Some(f) = game.font {
                settings.push(format!("font: {}", self.asset(f.0 as usize)));
            }
            if let Some(title) = &game.title {
                settings.push(format!("title: {}", literal(title)));
            }
            let text = format!("game {} {{ {} }}", game.name, settings.join(", "));
            self.line(out, 0, &text, Some(&game.origin));
        }
        for d in &p.enums {
            let text = format!("enum {} {{ {} }}", d.name, d.members.join(", "));
            self.line(out, 0, &text, Some(&d.origin));
        }
        for d in &p.unions {
            let variants: Vec<_> = d
                .variants
                .iter()
                .map(|v| match v.fields.is_empty() {
                    true => v.name.clone(),
                    false => format!("{}({})", v.name, self.fields(&v.fields)),
                })
                .collect();
            let text = format!("union {} {{ {} }}", d.name, variants.join(", "));
            self.line(out, 0, &text, Some(&d.origin));
        }
        for d in &p.records {
            let text = format!("record {} {{ {} }}", d.name, self.fields(&d.fields));
            self.line(out, 0, &text, Some(&d.origin));
        }
        for d in &p.protocols {
            let text = format!("protocol {} {{ {} }}", d.name, self.fields(&d.fields));
            self.line(out, 0, &text, Some(&d.origin));
        }
        for (i, d) in p.kinds.iter().enumerate() {
            self.kind(out, KindId(i as u32), d);
        }
        for (i, d) in p.scenes.iter().enumerate() {
            self.scene(out, SceneId(i as u32), d);
        }
        for d in &p.globals {
            let word = match d.mutability {
                Mutability::Let => "let",
                Mutability::Var => "var",
            };
            let mut text = format!("{word} {}: {}", d.name, self.ty(&d.ty));
            if let Some(v) = &d.value {
                text.push_str(&format!(" = {}", self.write_expr(v)));
            }
            if d.saved {
                text.push_str(" saved");
            }
            self.line(out, 0, &text, Some(&d.origin));
        }
        for d in &p.rngs {
            let text = match d.seed {
                Some(n) => format!("rng {} seeded {n}", d.name),
                None => format!("rng {}", d.name),
            };
            self.line(out, 0, &text, Some(&d.origin));
        }
        for d in &p.tables {
            let record = Type::Record(d.record);
            let columns: Vec<_> = d.columns.iter().map(|c| self.field(&record, *c)).collect();
            let head = format!(
                "table {}: {} ({}) {{",
                d.name,
                self.ty(&record),
                columns.join(", ")
            );
            self.line(out, 0, &head, Some(&d.origin));
            for row in &d.rows {
                let cells: Vec<_> = row.cells.iter().map(|c| self.write_expr(c)).collect();
                let text = match &row.name {
                    Some(n) => format!("{n}: {}", cells.join(" ")),
                    None => cells.join(" "),
                };
                self.line(out, 1, &text, Some(&row.origin));
            }
            self.line(out, 0, "}", None);
        }
        for d in &p.assets {
            let mut text = format!("{} {}", d.kind.word(), d.name);
            if let Some(path) = &d.path {
                text.push_str(&format!(" from {path:?}"));
            }
            if !d.members.is_empty() {
                let word = match d.kind {
                    crate::ast::AssetKind::Sprite => "frames",
                    _ => "kinds",
                };
                text.push_str(&format!(" {word} {}", d.members.join(", ")));
            }
            if !d.anims.is_empty() {
                text.push_str(&format!(" anims {}", d.anims.join(", ")));
            }
            for part in &d.parts {
                let ty = self.ty(&crate::ast::Type::Enum(part.ty));
                text.push_str(&format!(" part {}: {ty}", part.name));
                for sh in &part.shifts {
                    let frames: Vec<String> = sh
                        .frames
                        .iter()
                        .map(|f| format!("{}: ({}, {})", f.frame, f.dx, f.dy))
                        .collect();
                    text.push_str(&format!(" shift {} ({})", sh.when, frames.join(", ")));
                    if !sh.except.is_empty() {
                        let except: Vec<String> = sh.except.iter().map(u16::to_string).collect();
                        text.push_str(&format!(" except ({})", except.join(", ")));
                    }
                }
            }
            self.line(out, 0, &text, Some(&d.origin));
            self.asset_data(out, d);
        }
        for (i, d) in p.callables.iter().enumerate() {
            let id = CallableId(i as u32);
            let defaults = self.scoped(Scope {
                owner: None,
                callable: Some(id),
                locals: &[],
            });
            let params: Vec<_> = d
                .params
                .iter()
                .map(|q| {
                    let pass = match q.pass {
                        Pass::Value => "",
                        Pass::Inout => "inout ",
                    };
                    let mut text = format!("{pass}{}: {}", q.name, self.ty(&q.ty));
                    if let Some(e) = &q.default {
                        text.push_str(&format!(" = {}", defaults.write_expr(e)));
                    }
                    text
                })
                .collect();
            let word = match d.kind {
                CallableKind::Fn => "fn",
                CallableKind::Proc => "proc",
                CallableKind::Task => "task",
            };
            let mut head = format!("{word} {}({})", d.name, params.join(", "));
            if d.returns != Type::Unit {
                head.push_str(&format!(" -> {}", self.ty(&d.returns)));
            }
            let body = self.scoped(Scope {
                owner: None,
                callable: Some(id),
                locals: &d.body.locals,
            });
            body.blocks(out, 0, &head, Some(&d.origin), &[("", &d.body.block)]);
        }
        for d in &p.pools {
            let mut text = format!(
                "pool {}: {}[{}]",
                d.name,
                self.ty(&Type::Kind(d.kind)),
                d.capacity
            );
            if d.recycle {
                text.push_str(" recycle");
            }
            self.line(out, 0, &text, Some(&d.origin));
        }
        for d in &p.events {
            let text = match d.payload.is_empty() {
                true => format!("event {}", d.name),
                false => {
                    let types: Vec<_> = d.payload.iter().map(|t| self.ty(t)).collect();
                    format!("event {}({})", d.name, types.join(", "))
                }
            };
            self.line(out, 0, &text, Some(&d.origin));
        }
        for d in &p.rasters {
            let target = match d.target {
                RasterTarget::ScrollX => "scroll.x",
                RasterTarget::ScrollY => "scroll.y",
                RasterTarget::Show => "show",
            };
            self.line(
                out,
                0,
                &format!("raster {} {target} {{", d.name),
                Some(&d.origin),
            );
            for band in &d.bands {
                let text = format!(
                    "lines {}..{}: {}",
                    band.from,
                    band.to,
                    self.write_expr(&band.value)
                );
                self.line(out, 1, &text, Some(&band.origin));
            }
            self.line(out, 0, "}", None);
        }
        for d in &p.tests {
            let mut head = format!("test {} {:?}", d.name, d.description);
            if let Some(s) = d.scene {
                head.push_str(&format!(
                    " in {}",
                    super::nth(&p.scenes, s.index(), |x| &x.name)
                ));
            }
            let body = self.scoped(Scope {
                owner: None,
                callable: None,
                locals: &d.body.locals,
            });
            body.blocks(out, 0, &head, Some(&d.origin), &[("", &d.body.block)]);
        }
        if !p.tile_props.is_empty() {
            self.line(
                out,
                0,
                &format!("tileprops {}", p.tile_props.join(", ")),
                None,
            );
        }
        if let Some(s) = p.start {
            let text = format!("start {}", super::nth(&p.scenes, s.index(), |x| &x.name));
            self.line(out, 0, &text, None);
        }
    }

    /// `hp: u8 = 1u8, atk: u8`, defaults in no owner's scope.
    fn fields(&self, fields: &[FieldDecl]) -> String {
        let plain = self.scoped(Scope::default());
        fields
            .iter()
            .map(|f| plain.field_decl(f))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn field_decl(&self, f: &FieldDecl) -> String {
        let mut text = format!("{}: {}", f.name, self.ty(&f.ty));
        if let Some(e) = &f.default {
            text.push_str(&format!(" = {}", self.write_expr(e)));
        }
        text
    }

    fn kind(&self, out: &mut String, id: KindId, d: &KindDecl) {
        let p = self.program;
        let mut head = format!("actor {}", d.name);
        if !d.conforms.is_empty() {
            let names: Vec<_> = d
                .conforms
                .iter()
                .map(|c| self.ty(&Type::Protocol(c.protocol)))
                .collect();
            head.push_str(&format!(": {}", names.join(", ")));
        }
        head.push_str(&format!(" {}x{}", d.size.width, d.size.height));
        if let Some(h) = d.hitbox {
            head.push_str(&format!(" hitbox {}x{}", h.size.width, h.size.height));
            if let Some((x, y)) = h.at {
                head.push_str(&format!(" at ({x}, {y})"));
            }
        }
        if let Some(s) = d.sprite {
            head.push_str(&format!(" sprite {}", self.asset(s.index())));
        }
        self.line(out, 0, &format!("{head} {{"), Some(&d.origin));
        let owner = Owner::Kind(id);
        let defaults = self.scoped(Scope {
            owner: Some(owner),
            callable: None,
            locals: &[],
        });
        for f in &d.fields {
            let mut text = defaults.field_decl(&f.decl);
            if f.root.is_some() {
                text.push_str(" (root)");
            }
            self.line(out, 1, &text, Some(&f.decl.origin));
        }
        let kind = Type::Kind(id);
        for c in &d.conforms {
            let fields: Vec<_> = c.fields.iter().map(|f| self.field(&kind, *f)).collect();
            let name = super::nth(&p.protocols, c.protocol.index(), |x| &x.name);
            self.line(
                out,
                1,
                &format!("conforms {name}: {}", fields.join(", ")),
                None,
            );
        }
        self.owner_body(out, owner, &d.handlers, &d.script);
    }

    fn scene(&self, out: &mut String, id: SceneId, d: &SceneDecl) {
        let tear = if d.allow_tear { " allow tear" } else { "" };
        self.line(
            out,
            0,
            &format!("scene {}{tear} {{", d.name),
            Some(&d.origin),
        );
        let owner = Owner::Scene(id);
        let plain = self.scoped(Scope {
            owner: Some(owner),
            callable: None,
            locals: &[],
        });
        for s in &d.settings {
            self.line(out, 1, &plain.setting(s), None);
        }
        for f in &d.fields {
            self.line(out, 1, &plain.field_decl(f), Some(&f.origin));
        }
        self.owner_body(out, owner, &d.handlers, &d.script);
    }

    fn setting(&self, s: &SceneSetting) -> String {
        match s {
            SceneSetting::Map(map) => format!("map {}", self.write_expr(map)),
            SceneSetting::Hud {
                edge,
                rows,
                overlay,
            } => {
                let edge = match edge {
                    Edge::Top => "top",
                    Edge::Bottom => "bottom",
                };
                match *overlay {
                    None => format!("hud {edge} {rows}"),
                    Some((at, 1)) => format!("hud {edge} {rows} overlay {at}"),
                    Some((at, n)) => {
                        let end = u16::from(at) + u16::from(n);
                        format!("hud {edge} {rows} overlay {at}..{end}")
                    }
                }
            }
            SceneSetting::Messages { rows, at_row, font } => {
                let mut text = format!("messages rows {rows} at row {at_row}");
                if let Some(f) = font {
                    text.push_str(&format!(" font {}", self.asset(f.index())));
                }
                text
            }
            SceneSetting::SpritesCycle { keep } if keep.is_empty() => "sprites cycle".into(),
            SceneSetting::SpritesCycle { keep } => {
                let names: Vec<_> = keep.iter().map(|k| self.ty(&Type::Kind(*k))).collect();
                format!("sprites cycle keep {}", names.join(", "))
            }
            SceneSetting::Voices(None) => "voices all".into(),
            SceneSetting::Voices(Some(voices)) => {
                let names: Vec<_> = voices
                    .iter()
                    .map(|v| match v {
                        Voice::Pulse1 => "pulse1",
                        Voice::Pulse2 => "pulse2",
                        Voice::Wave => "wave",
                        Voice::Noise => "noise",
                    })
                    .collect();
                format!("voices {}", names.join(", "))
            }
            SceneSetting::Raster(r) => {
                format!(
                    "raster {}",
                    super::nth(&self.program.rasters, r.index(), |x| &x.name)
                )
            }
        }
    }

    /// An owner's handlers, then its script, then its closing brace.
    fn owner_body(&self, out: &mut String, owner: Owner, handlers: &[Handler], script: &Body) {
        for h in handlers {
            let scope = self.scoped(Scope {
                owner: Some(owner),
                callable: None,
                locals: &h.body.locals,
            });
            let mut head = scope.trigger(&h.trigger);
            if let Some(w) = &h.when {
                head.push_str(&format!(" when {}", scope.write_expr(w)));
            }
            scope.blocks(out, 1, &head, Some(&h.origin), &[("", &h.body.block)]);
        }
        let body = self.scoped(Scope {
            owner: Some(owner),
            callable: None,
            locals: &script.locals,
        });
        body.write_block(out, &script.block, 1);
        self.line(out, 0, "}", None);
    }

    fn trigger(&self, t: &Trigger) -> String {
        match t {
            Trigger::Press(b) => format!("on press {}", button(*b)),
            Trigger::Release(b) => format!("on release {}", button(*b)),
            Trigger::Hit { target, binder } => {
                let named = match target {
                    HitTarget::Kind(k) => Type::Kind(*k),
                    HitTarget::Protocol(p) => Type::Protocol(*p),
                };
                let mut text = format!("on hit {}", self.ty(&named));
                if let Some(b) = binder {
                    text.push_str(&format!(" as {}", self.local(b.slot)));
                }
                text
            }
            Trigger::Event { event, binders } => {
                let name = super::nth(&self.program.events, event.index(), |d| &d.name);
                if binders.is_empty() {
                    format!("on {name}")
                } else {
                    let names: Vec<_> = binders.iter().map(|b| self.local(b.slot)).collect();
                    format!("on {name}({})", names.join(", "))
                }
            }
            Trigger::EveryFrame => "every frame".to_owned(),
            Trigger::Every(n) => format!("every {n}"),
            Trigger::When(e) => format!("when {}", self.write_expr(e)),
        }
    }
}

/// A `title:` as source writes it: the quote, the backslash and the braces
/// escaped.
fn literal(title: &str) -> String {
    let mut out = String::from("\"");
    for c in title.chars() {
        if matches!(c, '"' | '\\' | '{' | '}') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}
