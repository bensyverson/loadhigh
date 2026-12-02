//! A later part's `shift` (04 §7 ▸ Sprite parts, shifts; rulings ▸ Ninetieth
//! round 1): `shift who.froggy (sing: (0, -5), change: (0, -3)) except
//! (shades)` moves the part's drawing by whole pixels in the named frames
//! while variant `froggy` of the sprite's first part is worn, and leaves the
//! variants after `except` where they are.
//!
//! [`read`] resolves a sprite's shifts to indices, for the typed AST, and
//! finds what is wrong with them; the post-pass (decl_items.rs) turns each
//! [`Refusal`] into its diagnostic. A shift with a refusal in it is left out
//! of the resolved ones, so the tree never holds a shift the build cannot
//! apply.

use ldh_syntax::ast::{Item, Name, PartShift, SpritePart};

/// One resolved shift: the first part's variant that keys it, the offsets
/// by frame index, and the part's own variants it leaves alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftSig {
    pub when: u16,
    pub frames: Vec<(u16, i16, i16)>,
    pub except: Vec<u16>,
}

/// What is wrong with a shift, with the words to say it.
#[derive(Debug, Clone)]
pub(crate) enum Refusal<'a> {
    /// A shift on the first part, which draws nothing over another sheet.
    OnFirstPart { name: Name<'a>, shift: String },
    /// A key that is a later part of the sprite.
    KeyNotFirst {
        name: Name<'a>,
        shift: String,
        first: &'a str,
    },
    /// A key that is no part of the sprite; `parts` is what it may be, the
    /// first part's name.
    UnknownPart { name: Name<'a>, parts: Vec<&'a str> },
    /// A variant the first part (the key) or the part (`except`) lacks.
    UnknownVariant {
        name: Name<'a>,
        variants: Vec<&'a str>,
    },
    /// A frame the sprite lacks; `anim` where the name is an animation's.
    UnknownFrame { name: Name<'a>, anim: bool },
    /// A name written twice in `owner`.
    Twice { name: Name<'a>, owner: String },
    /// An offset as large as the frame: no pixel stays.
    TooLarge {
        name: Name<'a>,
        shift: String,
        offset: (i64, i64),
        size: (u32, u32),
    },
}

/// One part's shifts, resolved, and what was refused.
#[derive(Debug, Default)]
pub(crate) struct PartShifts<'a> {
    pub shifts: Vec<ShiftSig>,
    pub refusals: Vec<Refusal<'a>>,
}

/// Every part of sprite `item`, in order, with its shifts read.
pub(crate) fn read<'a>(item: &Item<'a>) -> Vec<PartShifts<'a>> {
    let frames = item.sprite_frames();
    let anims = item.sprite_anims();
    let parts = item.sprite_parts();
    let sprite = item.name().map_or("", |n| n.text);
    let size = item.sprite_size();
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            let mut out = PartShifts::default();
            let shifts = part.shifts();
            if i == 0 {
                for s in shifts {
                    if let Some(name) = s.by_part() {
                        out.refusals.push(Refusal::OnFirstPart {
                            name,
                            shift: label(&s, part),
                        });
                    }
                }
                return out;
            }
            let ctx = Ctx {
                sprite,
                parts: &parts,
                part,
                frames: &frames,
                anims: &anims,
                size,
            };
            let mut keyed: Vec<&str> = Vec::new();
            for s in shifts {
                if let Some(sig) = ctx.one(&s, &mut keyed, &mut out.refusals) {
                    out.shifts.push(sig);
                }
            }
            out
        })
        .collect()
}

/// `shift who.froggy of part hat`.
fn label(s: &PartShift<'_>, part: &SpritePart<'_>) -> String {
    format!(
        "shift {}.{} of part {}",
        s.by_part().map_or("", |n| n.text),
        s.by_variant().map_or("", |n| n.text),
        part.name().map_or("", |n| n.text)
    )
}

struct Ctx<'a, 'p> {
    sprite: &'a str,
    parts: &'p [SpritePart<'a>],
    part: &'p SpritePart<'a>,
    frames: &'p [Name<'a>],
    anims: &'p [Name<'a>],
    size: Option<(u32, u32)>,
}

impl<'a> Ctx<'a, '_> {
    /// Shift `s` resolved, or None where something in it is refused. Every
    /// refusal in it is reported, not only the first.
    fn one(
        &self,
        s: &PartShift<'a>,
        keyed: &mut Vec<&'a str>,
        refusals: &mut Vec<Refusal<'a>>,
    ) -> Option<ShiftSig> {
        let before = refusals.len();
        let shift = label(s, self.part);
        let owner = format!(
            "part {} of sprite {}",
            self.part.name().map_or("", |n| n.text),
            self.sprite
        );
        let when = self.key(s, &shift, keyed, &owner, refusals);
        let mut frames: Vec<(u16, i16, i16)> = Vec::new();
        for e in s.entries() {
            let (Some(frame), Some((dx, dy))) = (e.frame(), e.offset()) else {
                continue;
            };
            let at = self.frames.iter().position(|f| f.text == frame.text);
            let Some(at) = at.and_then(|i| u16::try_from(i).ok()) else {
                refusals.push(Refusal::UnknownFrame {
                    name: frame,
                    anim: self.anims.iter().any(|a| a.text == frame.text),
                });
                continue;
            };
            if frames.iter().any(|(f, ..)| *f == at) {
                refusals.push(Refusal::Twice {
                    name: frame,
                    owner: shift.clone(),
                });
                continue;
            }
            if let Some((w, h)) = self.size
                && (dx.unsigned_abs() >= u64::from(w) || dy.unsigned_abs() >= u64::from(h))
            {
                refusals.push(Refusal::TooLarge {
                    name: frame,
                    shift: shift.clone(),
                    offset: (dx, dy),
                    size: (w, h),
                });
                continue;
            }
            match (i16::try_from(dx), i16::try_from(dy)) {
                (Ok(dx), Ok(dy)) => frames.push((at, dx, dy)),
                _ => refusals.push(Refusal::TooLarge {
                    name: frame,
                    shift: shift.clone(),
                    offset: (dx, dy),
                    size: self.size.unwrap_or((0, 0)),
                }),
            }
        }
        let variants = self.part.variants();
        let mut except: Vec<u16> = Vec::new();
        let mut written: Vec<&str> = Vec::new();
        for name in s.except() {
            if written.contains(&name.text) {
                refusals.push(Refusal::Twice {
                    name,
                    owner: format!("the except of {shift}"),
                });
                continue;
            }
            written.push(name.text);
            match variants.iter().position(|v| v.text == name.text) {
                Some(i) => except.extend(u16::try_from(i)),
                None => refusals.push(Refusal::UnknownVariant {
                    name,
                    variants: variants.iter().map(|v| v.text).collect(),
                }),
            }
        }
        let when = when?;
        (refusals.len() == before).then_some(ShiftSig {
            when,
            frames,
            except,
        })
    }

    /// The first part's variant that keys `s`, index; the refusals if not.
    fn key(
        &self,
        s: &PartShift<'a>,
        shift: &str,
        keyed: &mut Vec<&'a str>,
        owner: &str,
        refusals: &mut Vec<Refusal<'a>>,
    ) -> Option<u16> {
        let (by, variant) = (s.by_part()?, s.by_variant()?);
        let first = self.parts.first()?;
        let first_name = first.name().map_or("", |n| n.text);
        if by.text != first_name {
            refusals.push(
                if self
                    .parts
                    .iter()
                    .any(|p| p.name().is_some_and(|n| n.text == by.text))
                {
                    Refusal::KeyNotFirst {
                        name: by,
                        shift: shift.to_owned(),
                        first: first_name,
                    }
                } else {
                    Refusal::UnknownPart {
                        name: by,
                        parts: vec![first_name],
                    }
                },
            );
            return None;
        }
        let variants = first.variants();
        let Some(at) = variants.iter().position(|v| v.text == variant.text) else {
            refusals.push(Refusal::UnknownVariant {
                name: variant,
                variants: variants.iter().map(|v| v.text).collect(),
            });
            return None;
        };
        if keyed.contains(&variant.text) {
            refusals.push(Refusal::Twice {
                name: variant,
                owner: owner.to_owned(),
            });
            return None;
        }
        keyed.push(variant.text);
        u16::try_from(at).ok()
    }
}

impl<'a> crate::decl_checks::Decls<'a, '_> {
    /// Each refusal in sprite `item`'s shifts, as D-PART-SHIFT or the code
    /// that already says it: D-UNKNOWN-NAME for a part or a variant,
    /// D-UNKNOWN-FRAME for a frame, D-MEMBER-TWICE for a name written twice.
    pub(crate) fn part_shifts(&mut self, item: &Item<'a>, sprite: &str) {
        let first = item
            .sprite_parts()
            .first()
            .and_then(|p| p.name())
            .map_or("", |n| n.text);
        for part in read(item) {
            for r in part.refusals {
                self.shift_refusal(r, sprite, first);
            }
        }
    }

    fn shift_refusal(&mut self, r: Refusal<'a>, sprite: &str, first: &str) {
        use ldh_diag::{Code, Diagnostic};
        let refuse = |this: &mut Self, name: Name<'a>, shift: &str, why: &str, fix: &str| {
            this.report(
                Code::PartShift,
                name.token.start,
                name.token.end(),
                &[("shift", shift), ("why", why), ("fix", fix)],
            );
        };
        match r {
            Refusal::OnFirstPart { name, shift } => refuse(
                self,
                name,
                &shift,
                &format!(
                    "part {first} is sprite {sprite}'s first, whose sheet is the sprite's own"
                ),
                "put the shift on a later part, or delete it",
            ),
            Refusal::KeyNotFirst { name, shift, first } => refuse(
                self,
                name,
                &shift,
                &format!(
                    "{} is not sprite {sprite}'s first part, {first}, the only one a shift is keyed by",
                    name.text
                ),
                &format!("key it by a variant of {first}, the first part"),
            ),
            Refusal::TooLarge {
                name,
                shift,
                offset: (dx, dy),
                size: (w, h),
            } => {
                let side = if w > 0 && dx.unsigned_abs() >= u64::from(w) {
                    "width"
                } else {
                    "height"
                };
                refuse(
                    self,
                    name,
                    &shift,
                    &format!(
                        "({dx}, {dy}) moves the {w}x{h} frame by its whole {side} or more, so no pixel stays"
                    ),
                    "write an offset smaller than the frame",
                );
            }
            Refusal::UnknownPart { name, parts } => {
                self.unknown_among(name, parts.into_iter());
            }
            Refusal::UnknownVariant { name, variants } => {
                self.unknown_among(name, variants.into_iter());
            }
            Refusal::UnknownFrame { name, anim } => {
                let span = self.parse.span(name.token.start, name.token.end());
                let d = if anim {
                    Diagnostic::from_catalog_also(
                        Code::UnknownFrame,
                        span,
                        &[("sprite", sprite), ("look", "frame"), ("name", name.text)],
                    )
                    .expect("08's second wording for D-UNKNOWN-FRAME")
                } else {
                    crate::looks::unknown_look(
                        self.syms,
                        span,
                        sprite,
                        crate::looks::Expected::Frame,
                        name.text,
                    )
                };
                self.push(d);
            }
            Refusal::Twice { name, owner } => self.report(
                Code::MemberTwice,
                name.token.start,
                name.token.end(),
                &[("member", name.text), ("owner", &owner)],
            ),
        }
    }

    /// D-UNKNOWN-NAME for `name`, with the nearest of `among`.
    fn unknown_among(&mut self, name: Name<'a>, among: impl Iterator<Item = &'a str>) {
        let nearest = crate::nearest::closest(name.text, among).join(", ");
        let d = crate::nearest::unknown_name(
            self.syms,
            self.parse,
            name.text,
            &nearest,
            (name.token.start, name.token.end()),
        );
        self.push(d);
    }
}
