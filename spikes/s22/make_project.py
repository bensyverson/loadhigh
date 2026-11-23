"""S22: a copy of this spike's project with another instrument's chord baked in, to bake and test it.

Run: python3 -B -I spikes/s22/make_project.py pluck16     # then: S22_PROJECT=local/s22/pluck16 python3 -B -I spikes/s22/bake.py ...

Copies src/ and include/ to local/s22/PRESET/ and has make_data.py write that preset's chord (case records, peak, header,
the model's expected bytes) and make_rows.py its rows over the copy, so spikes/s22 itself is untouched. The goldens
(`chord-ctrl16-*.bin`) are not copied: the per-sample kernel makes them for the new chord (bake.py with KERNEL 0).
"""
import glob
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))


def main(argv: list[str]) -> int:
    preset = argv[0]
    dest = os.path.join(ROOT, "local", "s22", preset)
    shutil.rmtree(dest, ignore_errors=True)
    shutil.copytree(os.path.join(HERE, "src"), os.path.join(dest, "src"))
    shutil.copytree(os.path.join(HERE, "include"), os.path.join(dest, "include"),
                    ignore=shutil.ignore_patterns("chord-ctrl16*", "rows-*"))
    subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "make_data.py"), "--preset", preset, "--out",
                    os.path.join(dest, "include")], check=True)
    for name in ("rows-amp.bin", "rows-mod.bin"):
        if os.path.exists(os.path.join(HERE, "include", name)):
            shutil.copy(os.path.join(HERE, "include", name), os.path.join(dest, "include", name))
    print(f"project at {dest}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
