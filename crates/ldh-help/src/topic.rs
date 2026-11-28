//! The topics of 07 ▸ Documentation layers, one per area an agent writes
//! code in, each an embedded text but `exit-codes`, which is generated.

use crate::page::{Doc, Row};
use crate::text;

macro_rules! topics {
    ($($variant:ident = $name:literal $(, $file:literal)?;)*) => {
        /// One topic of `ldh help <topic>`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(crate) enum Topic {
            $($variant,)*
        }

        impl Topic {
            /// Every topic, in 07's order, which is the list's order.
            pub(crate) const ALL: &'static [Topic] = &[$(Topic::$variant,)*];

            /// The word typed after `ldh help`.
            pub(crate) const fn name(self) -> &'static str {
                match self {
                    $(Topic::$variant => $name,)*
                }
            }

            /// The embedded text, `None` for a generated topic.
            const fn source(self) -> Option<&'static str> {
                match self {
                    $(Topic::$variant => topics!(@text $($file)?),)*
                }
            }
        }
    };
    (@text $file:literal) => { Some(include_str!(concat!("../text/topics/", $file))) };
    (@text) => { None };
}

/// Words that open a topic under another name: map syntax lives in drawing.
const ALIASES: &[(&str, Topic)] = &[("maps", Topic::Drawing)];

topics! {
    Types = "types", "types.md";
    Numbers = "numbers", "numbers.md";
    Scripts = "scripts", "scripts.md";
    Waiting = "waiting", "waiting.md";
    Actors = "actors", "actors.md";
    Scenes = "scenes", "scenes.md";
    Events = "events", "events.md";
    Input = "input", "input.md";
    Drawing = "drawing", "drawing.md";
    Pixels = "pixels", "pixels.md";
    Canvas = "canvas", "canvas.md";
    Text = "text", "text.md";
    Raster = "raster", "raster.md";
    Palettes = "palettes", "palettes.md";
    Sound = "sound", "sound.md";
    Saving = "saving", "saving.md";
    Tests = "tests", "tests.md";
    Hardware = "hardware", "hardware.md";
    Traps = "traps", "traps.md";
    ExitCodes = "exit-codes";
}

/// The list row of `exit-codes`, which has no text to take a title from.
const EXIT_CODES_TITLE: &str = "What each exit code of ldh means";

impl Topic {
    /// The topic named `name`, if any.
    pub(crate) fn from_name(name: &str) -> Option<Topic> {
        Topic::ALL
            .iter()
            .copied()
            .find(|t| t.name() == name)
            .or_else(|| {
                ALIASES
                    .iter()
                    .find(|(word, _)| *word == name)
                    .map(|&(_, t)| t)
            })
    }

    /// Every topic's name, in list order.
    pub(crate) fn names() -> Vec<&'static str> {
        Topic::ALL.iter().map(|t| t.name()).collect()
    }

    /// The topic's page, `None` for a generated topic.
    pub(crate) fn doc(self) -> Option<Doc> {
        let source = self.source()?;
        let p = text::parse(self.name(), source);
        let title = p
            .title
            .unwrap_or_else(|| panic!("topic {} has no title", self.name()));
        Some(Doc {
            name: self.name(),
            title,
            body: p.body,
            examples: p.examples,
            codes: p.codes,
            see_also: p.see_also,
            run: p.run,
        })
    }

    /// The topic's line in `ldh help`.
    pub(crate) fn row(self) -> Row {
        let title = match self.doc() {
            Some(doc) => doc.title,
            None => EXIT_CODES_TITLE,
        };
        Row {
            name: self.name(),
            title,
        }
    }
}
