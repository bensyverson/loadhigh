#!/usr/bin/env python3
"""Records the ldh-apu differential's fixtures: for each fixtures/apu/NAME.ldh,
build it with `ldh build`, run its ROM under gbcli for FRAMES frames from the
boot handoff, and write NAME.log (every sound-register write: gbcli's elapsed
2^23 Hz ticks since the run began, address, value) and NAME.wav (what SameBoy
played: 16-bit stereo, 32,768 Hz).

    python3 -I scripts/apu_fixtures.py --ldh target/debug/ldh --gbcli PATH [--out DIR] [NAME...]

With --out the files go there instead of fixtures/apu/ (the pre-release test
regenerates into a temporary folder and compares). The ROMs are built in a
scratch folder beside the output, never in fixtures/."""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile

FRAMES = 100
HEADER = "# elapsed_ticks(2^23 Hz) address value, from gbcli run --audio-log --json\n"


def record(ldh, gbcli, source, out_dir, name):
    work = tempfile.mkdtemp(prefix="apu-fixture-")
    try:
        game = os.path.join(work, name + ".ldh")
        shutil.copy(source, game)
        env = dict(os.environ, LDH_GBCLI=gbcli)
        subprocess.run([ldh, "build", game], check=True, env=env, stdout=subprocess.DEVNULL)
        rom = os.path.join(work, "build", name + ".gb")
        wav = os.path.join(out_dir, name + ".wav")
        done = subprocess.run(
            [gbcli, "run", rom, "--session", "apu-" + name, "--frames", str(FRAMES),
             "--audio-log", "--wav", wav, "--json"],
            check=True, cwd=work, env=env, capture_output=True, text=True)
        response = json.loads(done.stdout)
        rows = response["result"]["audio"]["log"]
        with open(os.path.join(out_dir, name + ".log"), "w") as log:
            log.write(HEADER)
            for row in rows:
                log.write("%d %04x %02x\n" % (row["elapsed"], row["addr"], row["value"]))
    finally:
        shutil.rmtree(work, ignore_errors=True)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    root = os.path.dirname(here)
    parser = argparse.ArgumentParser()
    parser.add_argument("--ldh", required=True)
    parser.add_argument("--gbcli", required=True)
    parser.add_argument("--out", default=os.path.join(root, "fixtures", "apu"))
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()
    src_dir = os.path.join(root, "fixtures", "apu")
    names = args.names or sorted(f[:-4] for f in os.listdir(src_dir) if f.endswith(".ldh"))
    os.makedirs(args.out, exist_ok=True)
    for name in names:
        record(os.path.abspath(args.ldh), os.path.abspath(args.gbcli),
               os.path.join(src_dir, name + ".ldh"), args.out, name)
        print("recorded", name, file=sys.stderr)


if __name__ == "__main__":
    main()
