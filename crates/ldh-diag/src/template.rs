//! Message and remedy templates: 08's wording with named holes.

/// Why [`fill`] could not fill a template from its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FillError {
    /// The template names a hole the arguments do not fill.
    MissingArg(String),
    /// An argument fills no hole the template names: misspelled, or left
    /// over from another template.
    UnusedArg(String),
    /// Two arguments give the same name.
    DuplicateArg(String),
    /// A brace pair around a name that is not a hole name (`{Task}`,
    /// `{task-name}`), given as written. Double its braces to print it.
    MalformedHole(String),
}

/// `template` with each `{name}` hole replaced by the value `args` gives
/// `name`; every argument must fill a hole, and no name may be given twice.
///
/// A hole is a brace pair around a hole name: ASCII lowercase letters,
/// digits and `_`. A brace pair around a word that has an ASCII uppercase
/// letter or `-` but is otherwise made of those characters (`{Task}`,
/// `{task-name}`) is a misspelled hole and an error. Any other brace is
/// literal text (`{ … }`, `{atk * 2}`), and `{{` and `}}` are a literal `{`
/// and `}` where one would otherwise open a hole.
pub fn fill(template: &str, args: &[(&str, &str)]) -> Result<String, FillError> {
    let mut used = vec![false; args.len()];
    let out = fill_marking(template, args, &mut used)?;
    check_args(args, &used)?;
    Ok(out)
}

/// Checks that no argument name repeats and that each one filled a hole
/// (`used[i]` for `args[i]`).
pub(crate) fn check_args(args: &[(&str, &str)], used: &[bool]) -> Result<(), FillError> {
    for (i, (key, _)) in args.iter().enumerate() {
        if args[..i].iter().any(|(earlier, _)| earlier == key) {
            return Err(FillError::DuplicateArg(key.to_string()));
        }
    }
    match args.iter().zip(used).find(|(_, used)| !**used) {
        Some(((key, _), _)) => Err(FillError::UnusedArg(key.to_string())),
        None => Ok(()),
    }
}

/// [`fill`] without the argument checks: it sets `used[i]` for each
/// `args[i]` that fills a hole, so a caller filling several templates from
/// one argument list can check the list against all of them.
pub(crate) fn fill_marking(
    template: &str,
    args: &[(&str, &str)],
    used: &mut [bool],
) -> Result<String, FillError> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            out.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        match braced(tail) {
            Some(Braced::Hole(name)) => {
                let index = args
                    .iter()
                    .position(|(key, _)| *key == name)
                    .ok_or_else(|| FillError::MissingArg(name.to_string()))?;
                used[index] = true;
                out.push_str(args[index].1);
                rest = &tail[name.len() + 2..];
            }
            Some(Braced::Malformed(word)) => {
                return Err(FillError::MalformedHole(format!("{{{word}}}")));
            }
            None => {
                out.push_str(&tail[..1]);
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

/// What a brace pair at the start of a text holds.
enum Braced<'a> {
    Hole(&'a str),
    Malformed(&'a str),
}

/// The hole, or misspelled hole, at the start of `text` (`{name}…`), if one
/// is there.
fn braced(text: &str) -> Option<Braced<'_>> {
    let inner = text.strip_prefix('{')?;
    let end = inner.find('}')?;
    let word = &inner[..end];
    let hole_byte = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    let misspelled_byte = |b: u8| b.is_ascii_uppercase() || b == b'-';
    if word.is_empty() || !word.bytes().all(|b| hole_byte(b) || misspelled_byte(b)) {
        None
    } else if word.bytes().all(hole_byte) {
        Some(Braced::Hole(word))
    } else {
        Some(Braced::Malformed(word))
    }
}
