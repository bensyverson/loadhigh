"""Re-freezes the platformer's three traces for std.platformer's hazard report.

The kernel audit's P2 (a) (project/2026-11-22-kernel-audit-platformer.md, Ben's ruling of
2026-11-22) moved the hazard out of `platformer.State.hurt`, which `touch_row` latched, into
`Hit.hazard`, which the game reads into a flag of its own, `Hero.hurt`
(fixtures/programs/plat.ldh). The traces were frozen by spike S2's interpreter, which is
retired, so this edits them instead of re-running it, and changes only what moved:

- each Hero record's field `body.hurt` is `hurt`, with the same value on every tick;
- the write the kernel logged, `body.hurt` at `@K236`, is the game's `hurt` at `@H1`
  (`if hit.hazard { hurt = true }`, the statement after `step`, so the write keeps its
  place in the tick's log), and `body = platformer.State()`'s write of `body.hurt` at
  `@L97` is `hurt` at `@H2` (`hurt = false`, the statement after it);
- `layout.json`'s path for the flag is renamed, its S7 address kept;
- `MANIFEST.json`'s byte count for each case is the new file's.

`@H1` and `@H2` are tags of this re-freeze, not S2 lines; crates/ldh-interp/tests/it/plat_lines.rs
maps them to their statements. Every other byte is S2's. Running it again changes nothing.

    python3 -B -I scripts/plat_hazard_refreeze.py
"""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
CASES = ("plat-run", "plat-mash", "plat-exit")
OLD, NEW = "body.hurt", "hurt"
HERO = "actors.Hero[0]."
TAGS = {"@K236": "@H1", "@L97": "@H2"}


def record(line: str) -> str:
    r = json.loads(line)
    for a in r["actors"]:
        f = a["fields"]
        if OLD in f:
            f[NEW] = f.pop(OLD)
    if r.get("wrote"):
        moved = []
        for path, tag in r["wrote"]:
            if path == HERO + OLD:
                path, tag = HERO + NEW, TAGS[tag]
            moved.append([path, tag])
        r["wrote"] = moved
    return json.dumps(r, sort_keys=True)


def layout(text: str) -> str:
    d = json.loads(text)
    out = {(HERO + NEW if k == HERO + OLD else k): v for k, v in d.items()}
    return json.dumps(out, indent=2, ensure_ascii=False) + "\n"


def main() -> None:
    manifest_path = ROOT / "fixtures/MANIFEST.json"
    manifest = json.loads(manifest_path.read_text())
    for case in CASES:
        d = ROOT / "fixtures/traces" / case
        trace = d / "trace.jsonl"
        text = "".join(record(l) + "\n" for l in trace.read_text().splitlines())
        trace.write_text(text)
        lay = d / "layout.json"
        lay.write_text(layout(lay.read_text()))
        manifest["traces"]["cases"][case]["bytes"] = len(text.encode())
    manifest_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
