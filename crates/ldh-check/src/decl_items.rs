//! The declaration-level checks of a manifest `game` and a sprite's part
//! names, in the post-pass after the walk (decl_checks.rs): D-UNKNOWN-TARGET,
//! D-ROM-LAYOUT, D-SRAM-SIZE, D-PART-NAME-TAKEN, and D-MEMBER-TWICE for a
//! variant named twice in one part.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, Name};

use crate::decl_checks::Decls;
use crate::parts::{PENDING, enum_name};

impl<'a> Decls<'a, '_> {
    /// D-UNKNOWN-TARGET, in its second wording: manifest `game`'s `target:`
    /// names no target this toolchain builds (rulings ▸ Twenty-ninth round
    /// 5).
    pub(crate) fn game_target(&mut self, game: &Item<'a>, name: &str) {
        let Some(value) = crate::check_sources::target_value(game) else {
            return;
        };
        let written = value.text().trim();
        if written.parse::<ldh_target::Target>().is_ok() {
            return;
        }
        let targets: Vec<&str> = ldh_target::Target::ALL.iter().map(|t| t.name()).collect();
        let (start, end) = value.range();
        let span = self.parse.span(start, end);
        let d = Diagnostic::from_catalog_also(
            Code::UnknownTarget,
            span.clone(),
            &[
                ("kind", "game"),
                ("name", name),
                ("target", written),
                ("valid", &targets.join(", ")),
            ],
        )
        .expect("08's second wording for D-UNKNOWN-TARGET");
        let d = crate::nearest::with_nearest(d, span, written, targets.into_iter());
        self.push(d);
    }

    /// D-UNKNOWN-EDITION: manifest `game`'s `edition:` is a count of
    /// kibibytes (`1k`), which the parser keeps for any setting and no
    /// edition is; the elaborator sees no expression there and judges
    /// nothing (rv146 F3), so the number's own refusal is given here.
    pub(crate) fn game_edition_unit(&mut self, game: &Item<'a>, name: &str) {
        let Some(value) = crate::check_sources::field_value(game, "edition") else {
            return;
        };
        if value.kind() != ldh_syntax::NodeKind::Kilobytes {
            return;
        }
        let (start, end) = value.range();
        let valid: Vec<String> = crate::core_lang::elab::EDITIONS
            .iter()
            .map(u32::to_string)
            .collect();
        let span = self.parse.span(start, end);
        let d = Diagnostic::from_catalog(
            Code::UnknownEdition,
            span.clone(),
            &[
                ("name", name),
                ("edition", value.text().trim()),
                ("valid", &valid.join(", ")),
            ],
        )
        .expect("08's template, filled with its holes");
        let d = crate::core_lang::elab::only_edition(d, span, value.text());
        self.push(d);
    }

    /// D-ROM-LAYOUT: manifest `game`'s `rom:` names no cartridge layout of
    /// its target's (rulings ▸ Eighty-fifth round 1): `32k` is the one
    /// spelled, MBC5 the default and unspelled. A value the parser stopped
    /// inside is its syntax error's.
    pub(crate) fn game_rom(&mut self, game: &Item<'a>) {
        let Some(value) = crate::check_sources::field_value(game, "rom") else {
            return;
        };
        if !crate::check_sources::field_closed(game, "rom") {
            return;
        }
        let written = value.text().trim();
        let target = crate::check_sources::target_value(game)
            .and_then(|v| v.text().trim().parse::<ldh_target::Target>().ok())
            .unwrap_or(crate::check_sources::DEFAULT_TARGET);
        let profile = target.profile();
        if ldh_target::RomLayout::from_spelling(written)
            .is_some_and(|l| profile.rom_layouts.contains(&l))
        {
            return;
        }
        let (start, end) = value.range();
        self.report(
            Code::RomLayout,
            start,
            end,
            &[("value", written), ("target", profile.target.name())],
        );
    }

    /// D-TITLE: manifest `game`'s `title:` is no title the cartridge
    /// header holds (title.rs). A value the parser stopped inside is its
    /// syntax error's.
    pub(crate) fn game_title(&mut self, game: &Item<'a>) {
        let Some(value) = crate::check_sources::field_value(game, "title") else {
            return;
        };
        if !crate::check_sources::field_closed(game, "title") {
            return;
        }
        let Err(why) = crate::title::read(value) else {
            return;
        };
        let (start, end) = value.range();
        let at = self.parse.span(start, end);
        self.push(crate::title::diagnostic(at, value.text().trim(), &why));
    }

    /// D-SRAM-SIZE: manifest `game`'s `sram:` is not a byte count from the
    /// sizes its target's cartridge offers (rulings ▸ Forty-second round 2).
    /// A value the parser stopped inside (`sram: 8 k`, a syntax error at
    /// `k`) is not judged: its syntax error is the one diagnostic.
    pub(crate) fn game_sram(&mut self, game: &Item<'a>) {
        let Some(value) = crate::check_sources::field_value(game, "sram") else {
            return;
        };
        if !crate::check_sources::field_closed(game, "sram") {
            return;
        }
        let written = value.text().trim();
        // The manifest's own target where it names one this toolchain
        // builds; an unknown one is D-UNKNOWN-TARGET's, and the default's
        // sizes stand in.
        let target = crate::check_sources::target_value(game)
            .and_then(|v| v.text().trim().parse::<ldh_target::Target>().ok())
            .unwrap_or(crate::check_sources::DEFAULT_TARGET);
        let profile = target.profile();
        if crate::expr::parse_int(written)
            .is_some_and(|n| u32::try_from(n).is_ok_and(|n| profile.sram_sizes.contains(&n)))
        {
            return;
        }
        // Each size written whole, with its KiB (diagnostics audit ▸ Part
        // 1): `one of 8192, 32768, a byte count` read as three choices.
        let sizes: Vec<String> = profile
            .sram_sizes
            .iter()
            .map(|n| format!("sram: {n} ({} KiB)", n / 1024))
            .collect();
        let sizes = match sizes.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
            None => String::new(),
        };
        let (start, end) = value.range();
        let d = Diagnostic::from_catalog(
            Code::SramSize,
            self.parse.span(start, end),
            &[
                ("value", written),
                ("target", profile.target.name()),
                ("sizes", &sizes),
            ],
        )
        .expect("08's template, filled with its holes");
        // The next size up holds what was asked for, and spends more save
        // RAM, so a suggestion (rulings ▸ Hundred-twenty-first round 4).
        // None past the largest, where rounding down would hold less.
        let up = crate::expr::parse_int(written).and_then(|n| {
            profile
                .sram_sizes
                .iter()
                .copied()
                .filter(|&s| i64::from(s) >= n)
                .min()
        });
        let d = match up {
            Some(size) => d
                .clone()
                .with_suggestion(
                    self.parse.span(start, end),
                    &self.parse.source()[start..end],
                    size.to_string(),
                )
                .unwrap_or(d),
            None => d,
        };
        self.push(d);
    }

    /// D-PART-NAME-TAKEN: a part named `pending`, like one of the sprite's
    /// frames or animations, or like an earlier part, or whose enum's name
    /// an earlier part's has (02 ▸ Revision 23); and D-MEMBER-TWICE for a
    /// variant named twice in one part.
    pub(crate) fn part_names(&mut self, item: &Item<'a>, sprite: &str) {
        let frames = item.sprite_frames();
        let anims = item.sprite_anims();
        let mut seen: Vec<&str> = Vec::new();
        for part in item.sprite_parts() {
            let Some(name) = part.name() else { continue };
            let n = name.text;
            self.names_twice(&part.variants(), &format!("part {n} of sprite {sprite}"));
            let enum_of = enum_name(sprite, n);
            let same_enum = seen.iter().find(|s| enum_name(sprite, s) == enum_of);
            let other = if n == PENDING {
                Some(format!("its built-in {n}"))
            } else if frames.iter().any(|f| f.text == n) {
                Some(format!("its frame {n}"))
            } else if anims.iter().any(|a| a.text == n) {
                Some(format!("its animation {n}"))
            } else if seen.contains(&n) {
                Some(format!("its part {n}"))
            } else {
                same_enum.map(|s| format!("its part {s} (both enums would be {enum_of})"))
            };
            if let Some(other) = other {
                self.report(
                    Code::PartNameTaken,
                    name.token.start,
                    name.token.end(),
                    &[("part", n), ("sprite", sprite), ("other", &other)],
                );
            }
            seen.push(n);
        }
        if !seen.is_empty() {
            self.look_named_pending(&frames, "frame", sprite);
            self.look_named_pending(&anims, "animation", sprite);
        }
    }

    /// D-PART-NAME-TAKEN's second wording for a frame or an animation (its
    /// `kind`) named `pending` on a sprite with parts, which would hide the
    /// built-in a program waits on: the builder's choice awaiting Ben (open
    /// question 113, option a). A sprite without parts may have one.
    fn look_named_pending(&mut self, looks: &[Name<'a>], kind: &str, sprite: &str) {
        for look in looks.iter().filter(|l| l.text == PENDING) {
            let d = Diagnostic::from_catalog_also(
                Code::PartNameTaken,
                self.parse.span(look.token.start, look.token.end()),
                &[("kind", kind), ("sprite", sprite)],
            )
            .expect("08's second wording for D-PART-NAME-TAKEN")
            .with_remedy(format!("rename the {kind}"));
            self.push(d);
        }
    }
}
