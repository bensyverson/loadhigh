"""S17e step 1: which byte does a landed write replace, and does the production rate land?

Run: python3 -B -I spikes/s17e/run.py            # SameBoy's levels, and the DMG's ROMs in local/s17e/dmg/
     python3 -B -I spikes/s17e/run.py --take DIR  # Ben's recordings (NNNNNN_NNNN-1-<case>.wav or <case>.wav)

The byte cases use S17d's ROM (x = 1793, block 16,320 T, 257.0 Hz) with the first
write at the landing phase plus one, two and three byte periods (1,020 T each):
SameBoy lands byte 0, 1, 2 and 3 at those (spikes/s17e/emu_map.py). The probe
always addresses byte 0, so if the DMG's four buzz levels differ as SameBoy's do
(the table 8E FE 82 02 gives each byte a different spike height), a write
replaces the byte the channel is fetching; four equal levels mean the address.

x1792-sweep is s17e's ROM at the production rate (x = 1792, 512 T a sample,
block 16,384 T, 256.0 Hz) with the writer's phase slipping 4 T a block: SameBoy
lands nothing there, because every fetch falls on one 4 T residue the CPU
cannot reach; the DMG may differ.
"""

import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import wav_highpass  # noqa: E402
import wav_probe  # noqa: E402

spec = importlib.util.spec_from_file_location("s17d_run", os.path.join(HERE, "..", "s17d", "run.py"))
d = importlib.util.module_from_spec(spec)
spec.loader.exec_module(d)

OUT = os.path.join(ROOT, "local", "s17e")
DMG = os.path.join(OUT, "dmg")
D_ROM = os.path.join(HERE, "..", "s17d", "build", "s17d.gb")
E_ROM = os.path.join(HERE, "build", "s17e.gb")

# label, rom, patches, block Hz.  t = RunDelay * 16 + RunFine * 4 (T after the trigger)
LAND = 368  # the landing phase with RunDelay >= 1 (emu_map.py)


def phase(t: int) -> dict[str, int]:
    return {"RunProbe": 1, "RunDelay": t // 16, "RunFine": (t % 16) // 4}


CASES = [
    ("byte0", D_ROM, phase(LAND), 257.0),
    ("byte1", D_ROM, phase(LAND + 1020), 257.0),
    ("byte2", D_ROM, phase(LAND + 2040), 257.0),
    ("byte3", D_ROM, phase(LAND + 3060), 257.0),
    ("x1792-sweep", E_ROM, {"RunProbe": 1, "RunStep": 1}, 256.0),
]
NAMES = ("RunMarker", "RunProbe", "RunStep", "RunDelay", "RunFine")


def patches(p: dict[str, int]) -> list[str]:
    out: list[str] = []
    for name in NAMES:
        out += ["--patch", f"{name}=${p.get(name, 0):02X}"]
    return out


def series(path: str, hz: float) -> list[float]:
    samples, rate = wav_probe.read_wav(path)
    out, start = [], 0.25
    while start + d.WINDOW <= len(samples) / rate:
        out.append(wav_probe.buzz_db(wav_probe.select(samples, rate, start, d.WINDOW), rate, hz))
        start += d.HOP
    return out


def summary(label: str, values: list[float]) -> str:
    return (f"{label:<12} first {values[0]:+6.1f}  median {sorted(values)[len(values) // 2]:+6.1f}  "
            f"max {max(values):+6.1f} dB")


def main(argv: list[str]) -> int:
    os.makedirs(DMG, exist_ok=True)
    take = argv[1] if argv[:1] == ["--take"] else None
    lines = []
    if take:
        floor_path = d.find(take, "plain")
        floor = None
        if floor_path:
            hp = os.path.join(take, "pcm", "plain-hp.wav")
            wav_highpass.main([d.pcm16(floor_path, take), hp])
            floor = series(hp, 257.0)
            lines.append(summary("plain", floor))
        for label, _, _, hz in CASES:
            path = d.find(take, label) or d.find(take, label.split("-")[-1])  # x1792-sweep may be named sweep
            if path is None:
                lines.append(f"{label:<12} missing")
                continue
            hp = os.path.join(take, "pcm", f"{label}-hp.wav")
            wav_highpass.main([d.pcm16(path, take), hp])
            lines.append(summary(label, series(hp, hz)))
    else:
        d.sh([d.GB, "build", os.path.join(HERE, "..", "s17d")])
        d.sh([d.GB, "build", HERE])
        syms: dict[str, dict[str, int]] = {}
        for rom, sym in ((D_ROM, "s17d"), (E_ROM, "s17e")):
            base = os.path.dirname(rom)
            syms[rom] = {}
            for line in open(os.path.join(base, f"{sym}.sym")):
                parts = line.split()
                if len(parts) == 2 and parts[1] in NAMES:
                    syms[rom][parts[1]] = int(parts[0].split(":")[1], 16)
        for label, rom, p, hz in CASES:
            session = f"{d.TAG}-{label}"
            d.sh([d.GB, "run", rom, "--session", session, "--from", "boot", *patches(p),
                  "--frames", str(d.FRAMES), "--wav", os.path.join(OUT, f"{label}.wav"), "--channels", "each"])
            hp = os.path.join(OUT, f"{label}-wave-hp.wav")
            wav_highpass.main([os.path.join(OUT, f"{label}-wave.wav"), hp])
            lines.append(summary(label, series(hp, hz)))
            data = bytearray(open(rom, "rb").read())
            for name in NAMES:
                data[syms[rom][name]] = p.get(name, 0)
            with open(os.path.join(DMG, f"s17e-{label}.gb"), "wb") as f:
                f.write(data)
    text = "\n".join(lines)
    print(text)
    if not take:
        with open(os.path.join(OUT, "report.txt"), "w") as f:
            f.write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
