#!/usr/bin/env python3
"""Builds every game under examples/ into one folder, as <folder>.gb.

    python3 -I scripts/build_examples.py [--out DIR]    (default target/roms)

The ldh is built from this checkout (cargo build --release), never taken from
PATH; ldh finds gbcli as it always does (LDH_GBCLI, else PATH). A folder with no
.ldh file is not a game. A game that does not build is reported with its error
and the rest still build; its ROM from an earlier run is removed. DIR gets the
ROMs alone, so everything in it can be attached to a release. Exits 1 when a
game, or ldh itself, did not build.
"""

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent


def build_ldh():
    """The path of the ldh binary cargo built from this checkout, or None."""
    # cargo names the binary itself, wherever CARGO_TARGET_DIR puts it.
    cargo = subprocess.run(
        ["cargo", "build", "--release", "--locked", "-p", "ldh", "--bin", "ldh",
         "--message-format=json-render-diagnostics"],
        cwd=REPO,
        stdout=subprocess.PIPE,
        text=True,
    )
    if cargo.returncode != 0:
        return None
    for line in cargo.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message["target"]["name"] == "ldh":
            if message.get("executable"):
                return message["executable"]
    return None


def games():
    """The example folders that hold LoadHigh source."""
    return sorted(
        folder for folder in (REPO / "examples").iterdir()
        if folder.is_dir() and any(folder.glob("*.ldh"))
    )


def build_game(ldh, game, rom):
    """Builds game's ROM at rom; returns the error, or None when it built."""
    rom.unlink(missing_ok=True)
    # ldh writes .sym, .map and .layout.json beside the ROM, so it builds apart
    # and only the ROM is copied out.
    with tempfile.TemporaryDirectory() as work:
        built = Path(work) / rom.name
        run = subprocess.run(
            [ldh, "build", str(game), "--out", str(built)],
            capture_output=True,
            text=True,
        )
        if run.returncode != 0:
            return (run.stderr + run.stdout).strip() or f"ldh exited {run.returncode}"
        if not built.is_file():
            return "ldh exited 0 but wrote no ROM"
        shutil.copyfile(built, rom)
    return None


def main():
    parser = argparse.ArgumentParser(description="Builds every example game's ROM.")
    parser.add_argument("--out", type=Path, default=REPO / "target" / "roms",
                        help="the folder to write the ROMs to (default: target/roms)")
    out = parser.parse_args().out.resolve()
    found = games()
    if not found:
        print(f"build_examples: no games under {REPO / 'examples'}", file=sys.stderr)
        return 1
    ldh = build_ldh()
    if ldh is None:
        print("build_examples: cargo could not build ldh", file=sys.stderr)
        return 1
    out.mkdir(parents=True, exist_ok=True)
    failed = []
    for game in found:
        error = build_game(ldh, game, out / f"{game.name}.gb")
        if error is None:
            print(f"built   {game.name}.gb", flush=True)
        else:
            failed.append(game.name)
            print(f"FAILED  {game.name}", flush=True)
            print(f"build_examples: {game.name} did not build:\n{error}", file=sys.stderr, flush=True)
    summary = f"{len(found) - len(failed)} built, {len(failed)} failed"
    print(f"{summary}: {', '.join(failed)}" if failed else summary)
    print(f"ROMs in {out}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
