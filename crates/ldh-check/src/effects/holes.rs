//! What a string literal's template holes read (02 ▸ Literals): `"hp {g}"`
//! reads `g` when the string is evaluated. The checker resolves a simple
//! hole's head without recording it (expr.rs ▸ template), so this resolves
//! it again, in the checker's order (a local, a field of the owner, an
//! actor's built-in field, a declaration, a built-in value), and reads the
//! hole's path through storage.rs. A hole this cannot read, and a head
//! bound as a local somewhere in the body that also names something else,
//! a parameter included (shadowing this cannot place without scopes),
//! reads Unknown.

use super::paths::Step;
use super::scope::Scope;
use super::storage::Storage;
use crate::builtins;
use crate::program::Resolution;

impl Scope<'_, '_> {
    /// What the holes of string literal `text` (quotes included) read.
    pub fn template_reads(&self, text: &str) -> Vec<Storage> {
        let mut out = Vec::new();
        for path in holes(text) {
            out.extend(self.hole(path));
        }
        out
    }

    /// What one hole's path (`g`, `b.hp`; the part before any `:`) reads.
    fn hole(&self, path: &str) -> Vec<Storage> {
        let parts: Vec<&str> = path.split('.').collect();
        let simple = parts
            .iter()
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
            && !path.as_bytes().first().is_some_and(u8::is_ascii_digit);
        if !simple {
            return vec![Storage::Unknown];
        }
        let head = parts[0];
        let Some(res) = self.resolve(head) else {
            return vec![Storage::Unknown];
        };
        let steps: Vec<Step<'_>> = parts[1..].iter().map(|f| Step::Field(f)).collect();
        if steps.is_empty() {
            return self.name_read(Some(&res), head).into_iter().collect();
        }
        self.path(Some(&res), head, &steps)
    }

    /// What bare name `name` resolves to, as the checker would resolve it
    /// in this body; None where that cannot be told.
    pub(super) fn resolve(&self, name: &str) -> Option<Resolution> {
        let syms = &self.program.symbols;
        let owner_field = self.actor.map_or_else(
            || self.scene.and_then(|s| syms.scenes.get(s)),
            |a| syms.kinds.get(a).map(|k| &k.fields),
        );
        let is_owner_field = owner_field.is_some_and(|fs| fs.iter().any(|f| f.name == name));
        let is_actor_field = self.actor.is_some() && builtins::actor_field(name).is_some();
        let def = syms.def(name);
        let builtin = builtins::value(name).is_some();
        if self.is_local(name) {
            // A parameter also bound by a statement is the parameter
            // before the binding and the local after it.
            if is_owner_field
                || is_actor_field
                || def.is_some()
                || builtin
                || self.param_and_local(name)
            {
                return None;
            }
            return Some(if self.param(name).is_some() {
                Resolution::Param
            } else {
                Resolution::Local
            });
        }
        if is_owner_field {
            return Some(Resolution::OwnerField);
        }
        if name == "self" && self.actor.is_some() {
            return Some(Resolution::Builtin);
        }
        if is_actor_field {
            return Some(Resolution::ActorField);
        }
        if let Some(d) = def {
            return Some(Resolution::Item(d));
        }
        builtin.then_some(Resolution::Builtin)
    }
}

/// The paths of a template's holes, as the checker reads them (expr.rs ▸
/// template): escapes first (`\\`, `\"`, and `\u{…}`, `\g{…}` to their
/// brace), then each `{…}` up to its `}`, the part before any `:`.
fn holes(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                let braced = matches!(bytes.get(i + 1), Some(b'u' | b'g'))
                    && bytes.get(i + 2) == Some(&b'{');
                i = match (braced, text[i..].find('}')) {
                    (true, Some(close)) => i + close + 1,
                    _ => i + 2,
                };
            }
            b'{' => {
                let Some(close) = text[i..].find('}') else {
                    break;
                };
                let inner = &text[i + 1..i + close];
                out.push(inner.split(':').next().unwrap_or(""));
                i += close + 1;
            }
            _ => i += 1,
        }
    }
    out
}
