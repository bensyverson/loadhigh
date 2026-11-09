"""Exercises gbcli's version and assets ops and a build's tile_map (R21, R12):

    python3 -I ops.py WORKDIR

WORKDIR must not exist (it is created, with its own .gbcli/ store). Needs gbcli
(env GBCLI, default /Users/ben/git/gbcli/target/release/gbcli) and RGBDS on PATH.

(1) `version` on the CLI and over `serve` started with no bundle, checked
    against 07 ▸ gbcli: VersionMade {gbcli, protocol, sameboy, patch_set},
    protocol == 1.
(2) `assets` over S11's main project (font + a 16x16 sheet whose frames hold
    x-, y- and xy-flipped units), by directory over `serve` and by an
    AssetManifest on the CLI, checked against 09 ▸ Shared types.
(3) `build --json` of the same project: the sheet's tile_map must dedupe each
    flipped unit to its kept unit's index with the right flip.
Exits 1 if any check fails.
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
FAILS = []


def check(ok, what):
    print(f"  [{'ok' if ok else 'FAIL'}] {what}")
    if not ok:
        FAILS.append(what)


def run(args, cwd, stdin=None):
    print("$", " ".join(args))
    p = subprocess.run(args, cwd=cwd, input=stdin, capture_output=True, text=True)
    if p.returncode != 0:
        sys.exit(f"exit {p.returncode}: {(p.stdout + p.stderr).strip()[:2000]}")
    return p.stdout


def result(line, key):
    reply = json.loads(line)
    if not reply.get("ok"):
        sys.exit(f"refused: {line}")
    return reply["result"][key]


def check_version(v, via):
    print(f"  {via}: {json.dumps(v)}")
    check(set(v) == {"gbcli", "protocol", "sameboy", "patch_set"},
          f"{via}: fields are exactly gbcli, protocol, sameboy, patch_set")
    check(v.get("protocol") == 1, f"{via}: protocol == 1 (PROTOCOL_VERSION)")
    check(all(isinstance(v.get(k), str) and v[k] for k in ("gbcli", "sameboy", "patch_set")),
          f"{via}: gbcli, sameboy, patch_set are non-empty strings")


# What make_inputs.py's sheet is, unit by unit (8x16 units, 2 per 16x16 frame,
# frames left to right): A B | xB xA | A C | yD xyB. Kept units in first-seen
# order: A=0, B=2, C=4, D=6 (top-tile index, even).
EXPECTED_SHEET = [
    {"index": 0}, {"index": 2},
    {"index": 2, "flip": "x"}, {"index": 0, "flip": "x"},
    {"index": 0}, {"index": 4},
    {"index": 6}, {"index": 2, "flip": "xy"},
]


def check_images(made, via):
    images = {i["label"]: i for i in made["images"]}
    print(f"  {via}: images {sorted(images)}; keys of one: {sorted(next(iter(images.values())))}")
    check("tile_indices" not in json.dumps(made), f"{via}: no tile_indices (replaced by tile_map in 2efed71)")
    font, hero = images.get("Font"), images.get("Hero")
    check(font is not None and hero is not None, f"{via}: Font and Hero converted")
    if not (font and hero):
        return
    check(len(font["tile_map"]) == 96 and all(set(e) == {"index"} for e in font["tile_map"]),
          f"{via}: Font tile_map has 96 entries, index only (no flip/palette on a bg, DMG)")
    check(font["tiles"] == 96, f"{via}: Font tiles == 96 (got {font['tiles']})")
    print(f"  {via}: Hero tiles={hero['tiles']} tile_map={json.dumps(hero['tile_map'])}")
    # D is drawn only y-flipped, so it is kept as drawn: plain index 6.
    check(hero["tile_map"] == EXPECTED_SHEET,
          f"{via}: Hero tile_map dedupes xB, xA, xyB to B/A with flips x, x, xy")
    check(hero["tiles"] == 8, f"{via}: Hero keeps 4 units = 8 tiles (got {hero['tiles']})")


def main(work):
    os.makedirs(os.path.join(work, ".gbcli"))
    proj = os.path.join(work, "main")
    run([GBCLI, "new", proj], work)
    run([sys.executable, "-I", "-B", os.path.join(HERE, "make_inputs.py"), "main", proj], work)

    print("== (1) version ==")
    check_version(result(run([GBCLI, "version", "--json"], work), "version"), "CLI")
    reqs = "\n".join(json.dumps(r) for r in (
        {"id": "v", "op": "version"},
        {"id": "a", "op": "assets", "args": {"dir": "main"}},
    )) + "\n"
    lines = run([GBCLI, "serve"], work, stdin=reqs).strip().splitlines()
    check(len(lines) == 2, "serve (no bundle) answered both requests")
    check_version(result(lines[0], "version"), "serve")

    print("== (2) assets ==")
    by_dir = result(lines[1], "assets")
    check(set(by_dir) == {"target", "images", "diagnostics"} and by_dir["target"] == "dmg",
          f"serve dir: AssetsMade fields {sorted(by_dir)}, target {by_dir.get('target')}")
    check_images(by_dir["images"], "serve dir")
    manifest = {
        "images": [
            {"image": "bg/font.png", "file": "main/assets/bg/font.png"},
            {"image": "sprites/hero.16x16.png", "file": "main/assets/sprites/hero.16x16.png"},
        ],
        "palettes": {},
    }
    mpath = os.path.join(work, "manifest.json")
    with open(mpath, "w") as f:
        json.dump(manifest, f)
    by_manifest = result(run([GBCLI, "assets", "--manifest", mpath, "--json"], work), "assets")
    check_images(by_manifest["images"], "CLI manifest")

    print("== (3) build tile_map ==")
    built = json.loads(run([GBCLI, "build", proj, "--json"], work))
    found = []

    def walk(x):
        if isinstance(x, dict):
            if "images" in x and isinstance(x["images"], list) and x["images"] and "tile_map" in x["images"][0]:
                found.append(x)
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)
    walk(built)
    check(len(found) == 1, "build --json reports one ImagesMade")
    if found:
        check_images(found[0], "build")
        def core(made):  # build adds `preview` and gives absolute sources
            return [(i["label"], i["kind"], i["tiles"], i["tile_map"]) for i in made["images"]]
        check(core(found[0]) == core(by_dir["images"]),
              "build's images match the assets op's in label, kind, tiles and tile_map")

    print(f"== {'ALL CHECKS PASS' if not FAILS else str(len(FAILS)) + ' FAILED'} ==")
    sys.exit(1 if FAILS else 0)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(os.path.abspath(sys.argv[1]))
