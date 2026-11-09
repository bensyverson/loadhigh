//! Message and remedy templates: 08's wording with named holes.

/// A hole the template names that the arguments do not fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingArg(pub String);

/// `template` with each `{name}` hole replaced by the value `args` gives
/// `name`. A hole is a brace pair around an identifier (ASCII lowercase
/// letters, digits and `_`); any other brace is literal text, and `{{` and
/// `}}` are a literal `{` and `}` where one would otherwise open a hole.
pub fn fill(template: &str, args: &[(&str, &str)]) -> Result<String, MissingArg> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
        } else if let Some(name) = hole_name(tail) {
            let value = args
                .iter()
                .find(|(key, _)| *key == name)
                .ok_or_else(|| MissingArg(name.to_string()))?;
            out.push_str(value.1);
            rest = &tail[name.len() + 2..];
        } else {
            out.push_str(&tail[..1]);
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// The identifier in a hole at the start of `text` (`{name}…`), if one is.
fn hole_name(text: &str) -> Option<&str> {
    let inner = text.strip_prefix('{')?;
    let end = inner.find('}')?;
    let name = &inner[..end];
    let is_ident = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    is_ident.then_some(name)
}
