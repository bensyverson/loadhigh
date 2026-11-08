"""Reproduces every S11 figure: python3 -I run_all.py WORKDIR

WORKDIR must not exist (it is created). Needs gbcli (env GBCLI, default
/Users/ben/git/gbcli/target/release/gbcli) and RGBDS on PATH. gbcli may need
the Bash sandbox off (it runs a local server for `run`).

Steps: (1) font + flipped sheet + 212-tile map through `gbcli build`, counts
compared; (2) a tiny ROM that draws the sheet from ldh's metasprite table,
screenshot checked, then the same with flips dropped from the table (must
FAIL: calibration of the check); (3) the 256-tile limit and the 257th tile.
"""

import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")


def sh(*args, expect=0):
    print("$", " ".join(args))
    p = subprocess.run(list(args), capture_output=True, text=True)
    out = (p.stdout + p.stderr).strip()
    # `gbcli new` lists ten files; the point is only that it ran.
    print(out.splitlines()[-3] if args[1:2] == ("new",) and p.returncode == 0 else out)
    print(f"[exit {p.returncode}]\n")
    if expect is not None and p.returncode != expect:
        sys.exit(f"unexpected exit {p.returncode} (wanted {expect})")
    return p.returncode, out


def py(script, *args, expect=0):
    return sh(sys.executable, "-I", os.path.join(HERE, script), *args, expect=expect)


def main(work):
    os.makedirs(work)
    main_dir = os.path.join(work, "main")
    sh(GBCLI, "new", main_dir)
    py("make_inputs.py", "main", main_dir)
    sh(GBCLI, "build", main_dir)
    print("== (1) counts: ldh from the PNGs vs gbcli's build output ==")
    py("ldh_assets.py", "counts", main_dir)

    print("== (2) metasprite table on hardware ==")
    for tag, flags in (("good", []), ("dropflips", ["--drop-flips"])):
        rom = os.path.join(work, "rom-" + tag)
        sh(GBCLI, "new", rom)
        for d in ("src", "assets/music"):
            shutil.rmtree(os.path.join(rom, d))
        os.makedirs(os.path.join(rom, "src"))
        os.makedirs(os.path.join(rom, "assets/sprites"))
        shutil.copy(os.path.join(HERE, "rom_main.asm"), os.path.join(rom, "src/main.asm"))
        shutil.copy(os.path.join(main_dir, "assets/sprites/hero.16x16.png"),
                    os.path.join(rom, "assets/sprites/hero.16x16.png"))
        py("ldh_assets.py", "meta", rom, os.path.join(rom, "src/meta.asm"), *flags)
        sh(GBCLI, "build", rom)
        shot = os.path.join(work, f"s11-{tag}.png")
        sh(GBCLI, "run", os.path.join(rom, "build", f"rom-{tag}.gb"), "--session", f"s11{tag}",
           "--dir", rom, "--frames", "10")
        sh(GBCLI, "shot", shot, "--scale", "1", "--session", f"s11{tag}", "--dir", rom)
        print(f"-- shotcheck {tag} (the dropflips run must differ) --")
        py("ldh_assets.py", "shotcheck", rom, shot, *flags, expect=0)
        if tag == "dropflips":
            # the screenshot is of the flip-less table; checking it against the
            # *correct* expectation must fail: that is the calibration.
            py("ldh_assets.py", "shotcheck", rom, shot, expect=1)

    print("== (3) the limit: 256 fits, the 257th is named ==")
    for kind in ("big256", "big257", "all257"):
        d = os.path.join(work, kind)
        sh(GBCLI, "new", d)
        py("make_inputs.py", kind, d)
        sh(GBCLI, "build", d, "--json", expect=None)
        sh(GBCLI, "build", d, expect=None)


if __name__ == "__main__":
    main(sys.argv[1])
