//! `ldh budget`'s page (07 ▸ Verbs, the Read row; leaf NL5BTy).

use crate::exit_codes::ExitCode;
use crate::verb::{Class, Flag, VerbPage, Worked, exit};

pub(crate) fn budget_page() -> VerbPage {
    VerbPage {
        verb: "budget",
        summary: "a built ROM's bytes by bank and class, its RAM, and its bank switches",
        usage: "ldh budget [PATH] [--rom] [--wram] [--target T] [--passes LIST] [--json] [--]",
        body: "\
Builds the game as ldh build does, into a folder of its own, and reports
what the linker's map says it holds. ROM: each bank's bytes against its
16,384, by class (code, tables, tiles, text, maps), and the whole against
the cartridge layout: MBC5 (ROM0 and up to 255 banks) or rom: 32k (two
banks, no mapper). WRAM against 8,192 bytes, less the stack's 256 at the
top, with its five largest memory symbols (a var, a pool, a frame, a
scene's fields, the write queue) and the bytes the scene union and the
alignment hold; HRAM against 127, with its five largest sections. In a
game with a canvas, each scene that names one lists its canvases' tiles
and the tile each starts at, against the 256 the background addresses,
and each saved canvas's bytes in the save record. A game past ROM0 and
bank 1 is banked; then each bank switch is listed where it is made: a
scene start mapping its scene's bank, a call through a routine's
trampoline (36 M-cycles over a direct call), a constant table read
through FarRead (41 M plus 12 M a byte, against 2 M a byte unbanked),
and a loop copying a constant array into a var, which is one block copy
through FarCopy (49 M plus 10 M a byte, 47 M over an unbanked copy).
Those cycles are counted from the instructions, not measured: ldh
measure is the measured figure. --rom and --wram choose one report;
with neither, both. A game whose state does not fit WRAM is never built:
--wram (or neither flag) then prints wram over, the region that did not
fit and its bytes, each half's use and the largest symbols placed before
it, and exits 1; --rom alone is unsupported, with the same figures. The
rows end with one rev FILE h-... line per file.",
        class: Class::Read,
        needs: "reads the game; builds a ROM in a temporary folder",
        flags: vec![
            Flag {
                name: "--rom",
                help: "the ROM by bank and class, and the bank switches",
            },
            Flag {
                name: "--wram",
                help: "WRAM and HRAM, and a canvas's tiles and save bytes",
            },
            Flag {
                name: "--target T",
                help: "the machine to build for (default the game's target:; dmg)",
            },
            crate::backend_pages::passes_flag(),
            Flag {
                name: "--json",
                help: "print {ok, result: {target, layout, files, rom, switches, wram, \
                       hram, canvases, over}, warnings} as one line",
            },
        ],
        exits: vec![
            exit(
                ExitCode::Success,
                "reported; every figure is within its limit",
            ),
            exit(
                ExitCode::No,
                "a bank, the WRAM or the HRAM is over its limit, the game's state \
                 does not fit WRAM, or the bank plan cannot place the game (D-ROM-OVERFLOW: \
                 the report gives the plan's figure); nothing was built in the last two",
            ),
            exit(
                ExitCode::Usage,
                "an unknown flag, or --oam, --vram, --writes or --cycles (not built yet)",
            ),
            exit(
                ExitCode::Unreadable,
                "PATH is missing or unreadable, the game has errors (check_failed), or \
                 gbcli could not build the ROM (build_failed, D-ROM-OVERFLOW among them)",
            ),
            exit(
                ExitCode::Environment,
                "unsupported: a construct the backend does not lower yet; io_failed; or \
                 gbcli is missing or failed (toolchain_missing)",
            ),
        ],
        example: Worked {
            command: "ldh budget fixtures/programs/pong.ldh",
            shows: "5,276 ROM bytes in ROM0 and bank 1, no bank switch, 1,399 of 8,192 WRAM bytes",
        },
    }
}
