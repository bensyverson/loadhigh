//! The Core printer's statements, patterns and declarations (print.rs has
//! the format).

use std::fmt::Write as _;

use super::print::Printer;
use super::stmt::{
    ArmBody, Block, Clause, Item, ItemBody, Param, Pattern, PatternKind, Program, Stmt, StmtKind,
    WaitFor,
};

impl Printer<'_> {
    pub fn program(&self, p: &Program<'_>) -> String {
        let mut out = String::new();
        for items in &p.files {
            for item in items {
                self.item(item, &mut out);
            }
        }
        out
    }

    fn item(&self, item: &Item<'_>, out: &mut String) {
        let name = item.name.map_or("?", |n| n.text);
        let word = item
            .origin
            .cst_key()
            .and_then(|k| self.kinds.get(&k.kind.0))
            .map_or("item", |k| k.as_str())
            .to_lowercase();
        match &item.body {
            ItemBody::Callable { params, ret, body } => {
                let ret = ret.map_or(String::new(), |t| format!(" -> {}", t.0.text()));
                let _ = writeln!(out, "{word} {name}({}){ret} {{", self.params(params));
                if let Some(b) = body {
                    self.stmts(b, 1, out);
                }
                out.push_str("}\n");
            }
            ItemBody::Binding { ty, init } => {
                let ty = ty.map_or(String::new(), |t| format!(": {}", t.0.text()));
                let init = init
                    .as_ref()
                    .map_or(String::new(), |e| format!(" = {}", self.expr(e)));
                let _ = writeln!(out, "{word} {name}{ty}{init}");
            }
            ItemBody::Owner {
                fields,
                settings,
                handlers,
                script,
            } => {
                let _ = writeln!(out, "{word} {name} {{");
                for f in fields {
                    let _ = writeln!(out, "  field {}", self.param(f));
                }
                for s in settings {
                    let index = match s.map.as_ref().map(|m| &m.kind) {
                        Some(super::tree::ExprKind::Index(_, e)) => format!(" [{}]", self.expr(e)),
                        _ => String::new(),
                    };
                    let _ = writeln!(out, "  setting {}{index}", s.node.text());
                }
                for h in handlers {
                    let trigger = h.trigger.map_or("?", |t| t.text());
                    let cond = h
                        .condition
                        .as_ref()
                        .map_or(String::new(), |c| format!(" [{}]", self.expr(c)));
                    let guard = h
                        .guard
                        .as_ref()
                        .map_or(String::new(), |g| format!(" when {}", self.expr(g)));
                    let _ = writeln!(out, "  handler {trigger}{cond}{guard} {{");
                    if let Some(b) = &h.body {
                        self.stmts(b, 2, out);
                    }
                    out.push_str("  }\n");
                }
                self.stmts(script, 1, out);
                out.push_str("}\n");
            }
            ItemBody::Test { script, .. } => {
                let _ = writeln!(out, "test {name} {{");
                self.stmts(script, 1, out);
                out.push_str("}\n");
            }
            ItemBody::Record { fields } | ItemBody::Event { payload: fields } => {
                let _ = writeln!(out, "{word} {name}({})", self.params(fields));
            }
            ItemBody::Union { variants } => {
                let vs: Vec<String> = variants
                    .iter()
                    .map(|(n, ps)| format!("{}({})", n.map_or("?", |n| n.text), self.params(ps)))
                    .collect();
                let _ = writeln!(out, "{word} {name} {{ {} }}", vs.join(", "));
            }
            ItemBody::Table { columns, rows } => {
                let cols: Vec<&str> = columns.iter().map(|c| c.text).collect();
                let _ = writeln!(out, "{word} {name} ({}) {{", cols.join(", "));
                for r in rows {
                    let cells: Vec<String> = r.cells.iter().map(|c| self.expr(c)).collect();
                    let label = r.name.map_or(String::new(), |n| format!("{}: ", n.text));
                    let _ = writeln!(out, "  {label}{}", cells.join(" "));
                }
                out.push_str("}\n");
            }
            ItemBody::Raster { target, bands } => {
                let _ = writeln!(out, "{word} {name} {target} {{");
                for b in bands {
                    let bound = |v: Option<i64>| v.map_or("?".to_owned(), |v| v.to_string());
                    let (from, to) = (bound(b.from), bound(b.to));
                    let _ = writeln!(out, "  lines {from}..{to}: {}", self.expr(&b.value));
                }
                out.push_str("}\n");
            }
            ItemBody::Game { edition: Some(e) } => {
                let _ = writeln!(out, "{word} {name} {{ edition: {} }}", self.expr(e));
            }
            ItemBody::Map { spawns, .. } if !spawns.is_empty() => {
                let _ = writeln!(out, "{word} {name} {{");
                for (ch, s) in spawns {
                    let _ = writeln!(out, "  {ch}: {}", self.spawn(s));
                }
                out.push_str("}\n");
            }
            ItemBody::Game { edition: None } | ItemBody::Map { .. } | ItemBody::Other => {
                let _ = writeln!(out, "{word} {name}");
            }
        }
    }

    fn params(&self, ps: &[Param<'_>]) -> String {
        ps.iter()
            .map(|p| self.param(p))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn param(&self, p: &Param<'_>) -> String {
        let inout = if p.inout { "inout " } else { "" };
        let ty = p.ty.map_or(String::new(), |t| format!(": {}", t.0.text()));
        let default = p
            .default
            .as_ref()
            .map_or(String::new(), |d| format!(" = {}", self.expr(d)));
        format!("{inout}{}{ty}{default}", p.name.map_or("?", |n| n.text))
    }

    fn stmts(&self, b: &Block<'_>, depth: usize, out: &mut String) {
        for s in &b.stmts {
            self.stmt(s, depth, out);
        }
    }

    fn block(&self, b: &Block<'_>, depth: usize, out: &mut String) {
        self.stmts(b, depth + 1, out);
        out.push_str(&"  ".repeat(depth));
        out.push('}');
    }

    fn line(&self, s: &Stmt<'_>, depth: usize, text: &str, out: &mut String) {
        let _ = writeln!(
            out,
            "{}{text}  -- {}",
            "  ".repeat(depth),
            self.origin(&s.origin)
        );
    }

    fn opt(&self, e: Option<&super::tree::Expr<'_>>) -> String {
        e.map_or("?".into(), |e| self.expr(e))
    }

    pub fn pattern(&self, p: &Pattern<'_>) -> String {
        self.seen.borrow_mut().push(p.origin);
        let text = match &p.kind {
            PatternKind::Wildcard => "_".to_owned(),
            PatternKind::Name(n) => n.text.to_owned(),
            PatternKind::Temp(t) => format!("%{}", t.0),
            PatternKind::Keyword(k) | PatternKind::Literal(k) => (*k).to_owned(),
            PatternKind::Path { path, subs } => {
                let path: Vec<&str> = path.iter().map(|n| n.text).collect();
                format!("{}{}", path.join("."), self.subs(subs.as_deref()))
            }
            PatternKind::Member { name, subs } => {
                format!(".{}{}", name.text, self.subs(subs.as_deref()))
            }
            PatternKind::Tuple(ps) => format!("({})", self.subs_list(ps)),
        };
        self.annotated(&p.origin, || text)
    }

    fn subs(&self, subs: Option<&[Pattern<'_>]>) -> String {
        subs.map_or(String::new(), |ps| format!("({})", self.subs_list(ps)))
    }

    fn subs_list(&self, ps: &[Pattern<'_>]) -> String {
        ps.iter()
            .map(|p| self.pattern(p))
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn clauses(&self, cs: &[Clause<'_>]) -> String {
        cs.iter()
            .map(|c| match c {
                Clause::Test(e) => self.expr(e),
                Clause::Let {
                    pattern,
                    value,
                    unwrap_in_place,
                    origin,
                } => {
                    let mark = if *unwrap_in_place { "unwrap " } else { "" };
                    format!(
                        "{mark}let {} = {} [{}]",
                        self.pattern(pattern),
                        self.opt(value.as_ref()),
                        self.origin(origin)
                    )
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn stmt(&self, s: &Stmt<'_>, depth: usize, out: &mut String) {
        let pad = "  ".repeat(depth);
        match &s.kind {
            StmtKind::Let {
                mutable,
                pattern,
                ty,
                value,
            } => {
                let word = if *mutable { "var" } else { "let" };
                let ty = ty.map_or(String::new(), |t| format!(": {}", t.0.text()));
                let value = value
                    .as_ref()
                    .map_or(String::new(), |v| format!(" = {}", self.expr(v)));
                let text = format!("{word} {}{ty}{value}", self.pattern(pattern));
                self.line(s, depth, &text, out);
            }
            StmtKind::Destructure { binders, values } => {
                let text = format!(
                    "let ({}) = ({})",
                    self.subs_list(binders),
                    self.list_of(values)
                );
                self.line(s, depth, &text, out);
            }
            StmtKind::Assign { place, value } => {
                let text = format!("{} = {}", self.place(place), self.expr(value));
                self.line(s, depth, &text, out);
            }
            StmtKind::Set { place, value } => {
                let text = format!("set {} = {}", self.place(place), self.opt(value.as_ref()));
                self.line(s, depth, &text, out);
            }
            StmtKind::Call(c) => self.line(s, depth, &self.call(c), out),
            StmtKind::If {
                branches,
                else_block,
            } => {
                self.line(s, depth, "if", out);
                for b in branches {
                    let _ = writeln!(out, "{pad}| {} {{", self.clauses(&b.clauses));
                    self.block(&b.block, depth, out);
                    out.push('\n');
                }
                if let Some(e) = else_block {
                    let _ = writeln!(out, "{pad}| else {{");
                    self.block(e, depth, out);
                    out.push('\n');
                }
            }
            StmtKind::Guard {
                clauses,
                else_block,
            } => {
                let text = format!("guard {} else {{", self.clauses(clauses));
                self.line(s, depth, &text, out);
                if let Some(e) = else_block {
                    self.block(e, depth, out);
                    out.push('\n');
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                let text = format!("match {} {{", self.opt(scrutinee.as_ref()));
                self.line(s, depth, &text, out);
                for a in arms {
                    let pat = a.pattern.as_ref().map_or("?".into(), |p| self.pattern(p));
                    let guard = a
                        .guard
                        .as_ref()
                        .map_or(String::new(), |g| format!(" if {}", self.expr(g)));
                    match &a.body {
                        ArmBody::Block(b) => {
                            let _ = writeln!(out, "{pad}  {pat}{guard} {{");
                            self.block(b, depth + 1, out);
                            out.push('\n');
                        }
                        ArmBody::Value(v) => {
                            let _ = writeln!(out, "{pad}  {pat}{guard}: {}", self.expr(v));
                        }
                        ArmBody::Missing => {
                            let _ = writeln!(out, "{pad}  {pat}{guard}: ?");
                        }
                    }
                }
                let _ = writeln!(out, "{pad}}}");
            }
            StmtKind::While { cond, max, body } => {
                let max = max
                    .as_ref()
                    .map_or(String::new(), |m| format!(" max {}", self.expr(m)));
                let text = format!("while {}{max} {{", self.expr(cond));
                self.block_stmt(s, depth, &text, body, out);
            }
            StmtKind::Repeat { count, body } => {
                let text = format!("repeat {} {{", self.opt(count.as_ref()));
                self.block_stmt(s, depth, &text, body, out);
            }
            StmtKind::For {
                pattern,
                iterable,
                body,
            } => {
                let pat = pattern.as_ref().map_or("?".into(), |p| self.pattern(p));
                let text = format!("for {pat} in {} {{", self.opt(iterable.as_ref()));
                self.block_stmt(s, depth, &text, body, out);
            }
            StmtKind::Break => self.line(s, depth, "break", out),
            StmtKind::Continue => self.line(s, depth, "continue", out),
            StmtKind::Return(v) => {
                let text = v
                    .as_ref()
                    .map_or("return".into(), |v| format!("return {}", self.expr(v)));
                self.line(s, depth, &text, out);
            }
            StmtKind::Wait(w) => {
                let text = match w {
                    WaitFor::Frames(n) => format!("wait {}", self.opt(n.as_ref())),
                    WaitFor::Until(c) => format!("wait until {}", self.opt(c.as_ref())),
                    WaitFor::Press(b) => format!("wait press {}", b.map_or("?", |b| b.text)),
                    WaitFor::Release(b) => format!("wait release {}", b.map_or("?", |b| b.text)),
                };
                self.line(s, depth, &text, out);
            }
            StmtKind::Yield => self.line(s, depth, "yield", out),
            StmtKind::Await(w) => self.line(s, depth, &format!("await {}", self.wait(w)), out),
            StmtKind::Race {
                par,
                blocks,
                finally,
            } => {
                self.line(s, depth, if *par { "par" } else { "race" }, out);
                for b in blocks {
                    let _ = writeln!(out, "{pad}| {{");
                    self.block(b, depth, out);
                    out.push('\n');
                }
                if let Some(f) = finally {
                    let _ = writeln!(out, "{pad}| finally {{");
                    self.block(f, depth, out);
                    out.push('\n');
                }
            }
            StmtKind::Spawn { spawn, else_block } => {
                let text = self.spawn(spawn);
                match else_block {
                    Some(b) => self.block_stmt(s, depth, &format!("{text} else {{"), b, out),
                    None => self.line(s, depth, &text, out),
                }
            }
            StmtKind::Emit { event, args } => {
                let args: Vec<String> = args.iter().map(|a| self.arg(a)).collect();
                let text = format!(
                    "emit {}({})",
                    event.map_or("?", |e| e.text),
                    args.join(", ")
                );
                self.line(s, depth, &text, out);
            }
            StmtKind::Kill(v) => {
                let text = v
                    .as_ref()
                    .map_or("kill".into(), |v| format!("kill {}", self.expr(v)));
                self.line(s, depth, &text, out);
            }
            StmtKind::Suspend { names, body } => {
                let names: Vec<&str> = names.iter().map(|n| n.text).collect();
                let who = if names.is_empty() {
                    "others".to_owned()
                } else {
                    names.join(", ")
                };
                self.block_stmt(s, depth, &format!("suspend {who} {{"), body, out);
            }
            StmtKind::AllowTear(b) => self.block_stmt(s, depth, "allow tear {", b, out),
            StmtKind::Form {
                node,
                operands,
                blocks,
            } => {
                let first = node.text().split_whitespace().next().unwrap_or("?");
                let text = format!("{first}({})", self.list_of(operands));
                self.line(s, depth, &text, out);
                for b in blocks {
                    let _ = writeln!(out, "{pad}| {{");
                    self.block(b, depth, out);
                    out.push('\n');
                }
            }
        }
    }

    fn block_stmt(&self, s: &Stmt<'_>, depth: usize, head: &str, b: &Block<'_>, out: &mut String) {
        self.line(s, depth, head, out);
        self.block(b, depth, out);
        out.push('\n');
    }

    fn list_of(&self, xs: &[super::tree::Expr<'_>]) -> String {
        xs.iter()
            .map(|x| self.expr(x))
            .collect::<Vec<_>>()
            .join(", ")
    }
}
