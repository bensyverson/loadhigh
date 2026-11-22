"""Runs every S20 case in gbcli and writes the finding's figures.

Run: python3 -B -I spikes/s20/run.py
Writes the WAVs and report.txt to local/s20 (gitignored), and the listenable
cut clips to local/fm/s20-*.wav.

The ROM is MBC5 with battery-backed 32 KB SRAM, so a session's cart keeps its
arena across `gbcli power-cycle`. A session's patches persist into a
power-cycle, so every run passes the mode it means.
"""

import json
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import wav_highpass  # noqa: E402
import wav_probe  # noqa: E402

def find_gbcli() -> str:
    """LDH_GBCLI, else the sibling checkout, from the main tree or a worktree."""
    env = os.environ.get("LDH_GBCLI")
    if env:
        return env
    candidates = [
        os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"),
        os.path.join(ROOT, "..", "..", "..", "..", "gbcli", "target-p9", "debug", "gbcli"),
        os.path.join(ROOT, "..", "..", "..", "..", "gbcli", "target", "debug", "gbcli"),
    ]
    for path in candidates:
        if os.path.exists(path):
            return os.path.abspath(path)
    return "gbcli"


GB = find_gbcli()
ROM = os.path.join(HERE, "build", "s20.gb")
OUT = os.path.join(ROOT, "local", "s20")
FM = os.path.join(ROOT, "local", "fm")
TAG = f"s20run-{os.getpid()}"

BLOCK_T = 16384             # T-cycles in one 32-sample block at 8,192 Hz
TICKS_PER_SAMPLE = 256      # gbcli renders at 32,768 Hz from 2^23 Hz ticks
ARENA_CAPACITY = 0x7E00 - 0x2000
BASS_PAYLOAD = 0x2010
CHORD_PAYLOAD = 0x2820
DIR_PAYLOAD = 16
CUT_BLOCK = 250

# This spike's short sounds and the plan's rounded sizes, in bytes.
SHORTS = {"bass": 2064, "lead": 2304, "bell": 800, "pluck": 650}
PLAN_SHORTS = 2800 + 2300 + 800 + 650

lines: list[str] = []


def emit(text: str) -> None:
    print(text)
    lines.append(text)


def sh(args: list[str], check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=check)


def gb(*args: str, json_out: bool = False) -> dict:
    cmd = [GB, *args]
    if json_out:
        cmd.append("--json")
    out = sh(cmd).stdout
    return json.loads(out) if json_out else {"text": out}


def run(session: str, patches: dict[str, str], frames: int, extra: list[str] | None = None,
        to: str | None = None) -> dict:
    args = ["run", ROM, "--session", session, "--frames", str(frames)]
    for key, value in patches.items():
        args += ["--patch", f"{key}={value}"]
    if to:
        args += ["--to", to]
    args += extra or []
    return gb(*args, json_out=True)


def read(session: str, exprs: list[str]) -> dict[str, int]:
    result = gb("read", *exprs, "--session", session, "--allow-uninit", json_out=True)
    return {row["expr"]: row.get("value") for row in result["result"]["reads"]}


def status(session: str) -> dict[str, int]:
    expr = ["[wStatus]", "[wDirOk]", "[wFresh]", "[wBCount]", "[wBValid]", "[wBDropped]",
            "[wPlayed]", "[wFallback]", "[wRefused]", "u16[wFree]", "u16[wNext]",
            "u16[wEntryOff]", "u16[wEntryLen]"]
    return read(session, expr)


def view(session: str, addr: str, length: int, path: str | None = None) -> bytes:
    target = path or os.path.join(OUT, "_view.bin")
    args = ["view", "memory", addr, str(length), "--session", session,
            "--allow-uninit", "--out", target]
    sh([GB, *args])
    with open(target, "rb") as f:
        return f.read()


def wave_rows(result: dict) -> list[dict]:
    log = result["result"]["audio"]["log"]
    return [r for r in log if 0xFF30 <= r["addr"] <= 0xFF3F]


def wave_blocks(result: dict) -> list[bytes]:
    writes = wave_rows(result)
    return [bytes(r["value"] for r in writes[i:i + 16]) for i in range(0, len(writes), 16)]


def dac_gaps(result: dict) -> list[float]:
    """T-cycles the DAC is off around each reload (ticks are 2 per T)."""
    log = result["result"]["audio"]["log"]
    gaps, off = [], None
    for row in log:
        if row["addr"] != 0xFF1A:
            continue
        if row["value"] == 0:
            off = row["ticks"]
        elif row["value"] == 128 and off is not None:
            gaps.append((row["ticks"] - off) / 2.0)
            off = None
    return gaps


def chord_blocks(count: int) -> tuple[list[bytes], list[int], list[int]]:
    """The streamed chord's blocks, the reloads at which $4000 is crossed, and
    the reloads at which the slice wraps, from the packed file's own bounds."""
    data = open(os.path.join(HERE, "include", "chord.bin"), "rb").read()
    payload = data[DIR_PAYLOAD:]
    start = int.from_bytes(data[4:6], "little") // 2
    length = int.from_bytes(data[6:8], "little") // 2
    end = start + length
    pos, blocks, crossings, wraps = 0, [], [], []
    for k in range(count):
        if CHORD_PAYLOAD + pos == 0x4000:
            crossings.append(k)
        blocks.append(payload[pos:pos + 16])
        pos += 16
        if pos == end:
            wraps.append(k)
            pos = start
    return blocks, crossings, wraps


def bass_blocks(count: int) -> list[bytes]:
    payload = open(os.path.join(HERE, "include", "bass.bin"), "rb").read()[DIR_PAYLOAD:]
    return [payload[(i * 16) % len(payload):(i * 16) % len(payload) + 16] for i in range(count)]


def buzz(path: str, start: float, frame: float = 256.0) -> tuple[float, float, float]:
    hp = path.replace(".wav", "-hp.wav")
    wav_highpass.main([path, hp])
    samples, rate = wav_probe.read_wav(hp)
    window = wav_probe.select(samples, rate, start, 1.0)
    return (wav_probe.buzz_db(window, rate, frame),
            wav_probe.raw_share_db(window, rate, frame),
            wav_probe.peak_frequency(window, rate, 100, 1200, 1.0))


def checksum(data: bytes) -> int:
    return (sum(data) & 0xFFFF) or 1


def main() -> int:
    os.makedirs(OUT, exist_ok=True)
    os.makedirs(FM, exist_ok=True)
    sh([GB, "build", HERE])
    emit(f"S20 report — gbcli {GB}")
    emit("")

    # -- the bake and its directory -----------------------------------------
    bake = f"{TAG}-bake"
    run(bake, {"RunMode": "$01", "RunSong": "$00"}, 40)
    st = status(bake)
    entry0 = view(bake, "sram:0x7e10", 8)
    entry1 = view(bake, "sram:0x7e18", 8)
    bass = open(os.path.join(HERE, "include", "bass.bin"), "rb").read()
    chord = open(os.path.join(HERE, "include", "chord.bin"), "rb").read()

    def entry(data: bytes) -> dict:
        return {"off": int.from_bytes(data[0:2], "little"),
                "len": int.from_bytes(data[2:4], "little"),
                "hash": int.from_bytes(data[4:6], "little"),
                "sum": int.from_bytes(data[6:8], "little")}

    e0, e1 = entry(entry0), entry(entry1)
    emit("== the arena")
    emit(f"capacity {ARENA_CAPACITY} B = $2000-$7DFF (bank 0 is the save slot area); "
         f"header at $7E00, 16 B + 8 B a slot, 62 slots")
    emit(f"a whole bass slot is {len(bass)} B, a whole chord slot {len(chord)} B")
    emit(f"header after the bake: magic S20A, count {st['[wBCount]']}, "
         f"next ${st['u16[wNext]']:04X}, free {st['u16[wFree]']} B")
    emit(f"slot 0: offset ${e0['off']:04X}, {e0['len']} B, hash ${e0['hash']:04X}, "
         f"checksum ${e0['sum']:04X} (bass ${checksum(bass):04X})")
    emit(f"slot 1: offset ${e1['off']:04X}, {e1['len']} B, hash ${e1['hash']:04X}, "
         f"checksum ${e1['sum']:04X} (chord ${checksum(chord):04X})")
    emit(f"checksums match: {e0['sum'] == checksum(bass) and e1['sum'] == checksum(chord)}")
    pads = len(chord)
    shorts = sum(SHORTS.values())
    free2 = ARENA_CAPACITY - 2 * pads
    emit(f"capacity, two {pads}-B pads: free {free2} B; this spike's four shorts "
         f"({shorts} B) fit: {shorts <= free2}, {free2 - shorts} B left")
    emit(f"the plan's rounded shorts (~{PLAN_SHORTS} B) with two pads: "
         f"{'fit' if PLAN_SHORTS <= free2 else 'over by ' + str(PLAN_SHORTS - free2) + ' B'}")
    emit(f"capacity, three pads ({3 * pads} B): over by {3 * pads - ARENA_CAPACITY} B "
         f"with a save bank; the no-save arena (32,256 B) has {32256 - 3 * pads} B left")
    emit("")

    # -- the four reload costs ----------------------------------------------
    emit("== the reload, four ways: gbcli measure '$0050..MainLoop' --iterations 32")
    names = ["(a) ROM copy", "(b) SRAM, RAM on once",
             "(c) SRAM, enable/disable per reload", "(d) SRAM, bank write per reload"]
    costs = []
    for method in (0, 1, 2, 3):
        session = f"{TAG}-m{method}"
        run(session, {"RunMode": "$07", "RunMethod": f"${method:02X}",
                      "RunSample": "$00", "RunSong": "$00"}, 20)
        out = sh([GB, "measure", "$0050..MainLoop", "--session", session,
                  "--iterations", "32"]).stdout
        row = [ln for ln in out.splitlines() if ln.startswith("t ")][0]
        mean = float(row.split("mean=")[1].split()[0])
        costs.append(mean)
        emit(f"{names[method]:<34} {row.strip()}  {100 * mean / BLOCK_T:5.2f}% of a block")
    emit(f"  SRAM minus ROM:                  {costs[1] - costs[0]:+7.1f} T "
         f"({100 * (costs[1] - costs[0]) / costs[0]:+.0f}%)")
    emit(f"  enable+disable per reload:       {costs[2] - costs[1]:+7.1f} T "
         f"({100 * (costs[2] - costs[1]) / costs[1]:.1f}% of the reload)")
    emit(f"  bank write per reload:           {costs[3] - costs[1]:+7.1f} T")
    emit(f"  bass pass: 128 blocks, {128 * costs[1]:,} T at 8,192 Hz "
         f"({100 * costs[1] / BLOCK_T:.2f}% CPU)")
    emit(f"  chord first pass: 406 blocks (150 prefix + 256 slice), "
         f"{406 * costs[1]:,} T; a loop pass 256 blocks, {256 * costs[1]:,} T")
    emit("")

    # -- a bake survives a power-cycle --------------------------------------
    good = os.path.join(OUT, "good.sav")
    sh([GB, "sav", good, "--session", bake])
    pc = f"{TAG}-pc"
    gb("power-cycle", "--session", pc, "--rom", ROM, "--sav", good)
    run(pc, {}, 600, to="Start", extra=["--checkpoint", "entry"])
    sram_result = run(pc, {"RunMode": "$02", "RunMethod": "$01", "RunSample": "$01",
                           "RunSong": "$01"}, 120,
                      extra=["--at", "entry", "--wav", os.path.join(OUT, "pc-sram.wav"),
                             "--channels", "each", "--audio-log"])
    sram_st = status(pc)
    rom_session = f"{TAG}-rom"
    rom_result = run(rom_session, {"RunMode": "$03", "RunSample": "$01", "RunSong": "$00"},
                     120, extra=["--audio-log"])
    sram_blocks = wave_blocks(sram_result)
    rom_blocks = wave_blocks(rom_result)
    n = min(len(sram_blocks), len(rom_blocks))
    same = sram_blocks[:n] == rom_blocks[:n]
    emit("== power-cycle, then SRAM against the ROM copy")
    emit(f"gbcli sav + gbcli power-cycle --sav, then boot: dir_ok={sram_st['[wDirOk]']} "
         f"fresh={sram_st['[wFresh]']} count={sram_st['[wBCount]']} "
         f"valid={sram_st['[wBValid]']} dropped={sram_st['[wBDropped]']} "
         f"free={sram_st['u16[wFree]']} played={sram_st['[wPlayed]']}")
    emit(f"wave-RAM writes: SRAM {len(sram_blocks)} blocks, ROM {len(rom_blocks)} blocks; "
         f"the first {n} byte-identical: {same}")
    if not same:
        for k in range(n):
            if sram_blocks[k] != rom_blocks[k]:
                emit(f"  first difference at block {k}")
                break
    emit("")

    # -- the bank boundary ---------------------------------------------------
    emit("== a sample across the bank boundary")
    cross = run(pc, {"RunMode": "$02", "RunMethod": "$01", "RunSample": "$01",
                     "RunSong": "$01"}, 360,
                extra=["--at", "entry", "--wav", os.path.join(OUT, "bank-cross.wav"),
                       "--channels", "each", "--audio-log"])
    blocks = wave_blocks(cross)
    expected, crossings, wraps = chord_blocks(len(blocks))
    mismatches = sum(1 for a, b in zip(blocks, expected) if a != b)
    gaps = dac_gaps(cross)
    log = cross["result"]["audio"]["log"]
    while_playing = sum(1 for r in log if r.get("effect") == "wave_ram_while_playing")
    emit(f"{len(blocks)} reloads ({len(blocks) * 16} wave-RAM writes), "
         f"mismatches against the packed chord: {mismatches}")
    emit(f"the $4000 boundary is crossed at reloads {crossings[:3]} (every loop pass); "
         f"the slice wraps at {wraps[:3]}")
    emit(f"DAC-off window: {sum(gaps) / len(gaps):.0f} T on average, "
         f"{gaps[crossings[0]]:.0f} T at a crossing, {max(gaps):.0f} T at a wrap "
         f"(a block is {BLOCK_T} T)")
    emit(f"wave-RAM writes logged while playing: {while_playing}")
    first_elapsed = wave_rows(cross)[0]["elapsed"]
    sram_buzz = buzz(os.path.join(OUT, "bank-cross-wave.wav"),
                     first_elapsed / 2**23 + 0.5)
    rom360 = f"{TAG}-rom360"
    rom360_result = run(rom360, {"RunMode": "$03", "RunSample": "$01", "RunSong": "$00"},
                        360, extra=["--wav", os.path.join(OUT, "rom-360.wav"),
                                    "--channels", "each", "--audio-log"])
    rom_elapsed = wave_rows(rom360_result)[0]["elapsed"]
    rom_buzz = buzz(os.path.join(OUT, "rom-360-wave.wav"), rom_elapsed / 2**23 + 0.5)
    emit(f"SRAM post-power-cycle: buzz {sram_buzz[0]:+.1f} dB, raw {sram_buzz[1]:+.1f} dB, "
         f"peak {sram_buzz[2]:.1f} Hz")
    emit(f"ROM copy:              buzz {rom_buzz[0]:+.1f} dB, raw {rom_buzz[1]:+.1f} dB, "
         f"peak {rom_buzz[2]:.1f} Hz")
    emit("")

    # -- an interrupted write ------------------------------------------------
    emit("== an interrupted bake and a flipped payload byte")
    torn_run = f"{TAG}-torn-run"
    run(torn_run, {"RunMode": "$04", "RunSong": "$00"}, 120, to="TornStop")
    torn_sav = os.path.join(OUT, "torn.sav")
    sh([GB, "sav", torn_sav, "--session", torn_run])
    hdr = view(torn_run, "sram:0x7e00", 40)
    count_at_stop = hdr[5]
    sum1_at_stop = int.from_bytes(hdr[0x1E:0x20], "little")
    torn = f"{TAG}-torn"
    gb("power-cycle", "--session", torn, "--rom", ROM, "--sav", torn_sav)
    run(torn, {"RunMode": "$00", "RunSong": "$00"}, 600, to="MainLoop")
    st = status(torn)
    emit(f"stopped at TornStop: header count {count_at_stop}, slot 1 checksum ${sum1_at_stop:04X}")
    emit(f"after power-cycle and boot: count={st['[wBCount]']} valid={st['[wBValid]']} "
         f"dropped={st['[wBDropped]']} free={st['u16[wFree]']} next=${st['u16[wNext]']:04X} "
         f"(the count is back to the one slot that was there before the bake)")
    whole_run = f"{TAG}-whole-run"
    run(whole_run, {"RunMode": "$04", "RunSong": "$00"}, 40)
    whole_sav = os.path.join(OUT, "whole.sav")
    sh([GB, "sav", whole_sav, "--session", whole_run])
    whole = f"{TAG}-whole"
    gb("power-cycle", "--session", whole, "--rom", ROM, "--sav", whole_sav)
    run(whole, {"RunMode": "$00", "RunSong": "$00"}, 600, to="MainLoop")
    st = status(whole)
    emit(f"the control (the same bake run past TornStop): count={st['[wBCount]']} "
         f"valid={st['[wBValid]']} dropped={st['[wBDropped]']} free={st['u16[wFree]']}")
    corrupt = f"{TAG}-corrupt"
    run(corrupt, {"RunMode": "$01", "RunSong": "$00"}, 40)
    gb("poke", "sram:0x2825=$AA", "--session", corrupt)
    gb("power-cycle", "--session", corrupt)
    run(corrupt, {"RunMode": "$00", "RunSong": "$00"}, 600, to="MainLoop")
    st = status(corrupt)
    emit(f"a committed slot with one flipped payload byte: count={st['[wBCount]']} "
         f"valid={st['[wBValid]']} dropped={st['[wBDropped]']} free={st['u16[wFree]']}")
    emit("")

    # -- deletion, compaction, and the fallback ------------------------------
    emit("== deleting a slot: compaction and the pattern's fallback")
    delete = f"{TAG}-delete"
    del_result = run(delete, {"RunMode": "$05", "RunMethod": "$01", "RunSong": "$00"},
                     200, extra=["--audio-log"])
    st = status(delete)
    moved = view(delete, f"sram:0x{e0['off']:04x}", len(chord))
    del_blocks = wave_blocks(del_result)
    del_ok = del_blocks == chord_blocks(len(del_blocks))[0]
    emit(f"before the delete {len(bass) + len(chord)} B used; after it count={st['[wBCount]']} "
         f"valid={st['[wBValid]']} dropped={st['[wBDropped]']} free={st['u16[wFree]']} B")
    emit(f"the pattern named slot 0; the ROM played slot {st['[wPlayed]']}, "
         f"fell back={st['[wFallback]']}")
    emit(f"slot 1 moved to ${st['u16[wEntryOff]']:04X}; its {len(chord)} B are identical: "
         f"{moved == chord}; the fallback's {len(del_blocks)} blocks are its payload: {del_ok}")
    emit("")

    # -- the fit refusal -----------------------------------------------------
    emit("== a bake that does not fit")
    base = f"{TAG}-oversize-base"
    run(base, {"RunMode": "$01", "RunSong": "$00"}, 40)
    base_st = status(base)
    big = f"{TAG}-oversize"
    run(big, {"RunMode": "$06", "RunSong": "$00"}, 40)
    st = status(big)
    emit(f"asked for free+1 B: refused={st['[wRefused]'] == 1}, free still "
         f"{st['u16[wFree]']} B (was {base_st['u16[wFree]']}), count still "
         f"{st['[wBCount]']}, next still ${st['u16[wNext]']:04X}")
    emit("")

    # -- the hard cut and the NR32 drop --------------------------------------
    emit("== the slot cut")
    emit("figures on the wave alone (RunSong 0) after wav_highpass (SameBoy's model); "
         "the clips Ben hears are the same cut with the song, high-passed")
    meta = {}
    for mode, name in ((1, "hard"), (2, "fade")):
        analysis = f"{TAG}-cut-{name}-clean"
        clean = run(analysis, {"RunMode": "$07", "RunMethod": "$01", "RunSample": "$01",
                               "RunSong": "$00", "RunCut": f"${mode:02X}",
                               "RunCutSlot": "$00", "RunCutBlock": f"${CUT_BLOCK:02X}"},
                    200, extra=["--wav", os.path.join(OUT, f"cut-{name}-clean.wav"),
                                "--audio-log"])
        blocks = wave_blocks(clean)
        ok = (blocks[:CUT_BLOCK] == chord_blocks(CUT_BLOCK)[0]
              and blocks[CUT_BLOCK:] == bass_blocks(len(blocks) - CUT_BLOCK))
        gaps = dac_gaps(clean)
        cut_sample = wave_rows(clean)[CUT_BLOCK * 16]["elapsed"] // TICKS_PER_SAMPLE
        raw = os.path.join(OUT, f"cut-{name}-clean.wav")
        hp = raw.replace(".wav", "-hp.wav")
        wav_highpass.main([raw, hp])
        samples, rate = wav_probe.read_wav(hp)
        near = max(abs(samples[i + 1] - samples[i])
                   for i in range(cut_sample - 328, cut_sample + 328))
        far = max(abs(samples[i + 1] - samples[i])
                  for i in range(cut_sample - 32768, cut_sample - 656))

        def rms(a: int, b: int) -> float:
            w = samples[a:b]
            return (sum(v * v for v in w) / len(w)) ** 0.5

        mute = rms(cut_sample - 128, cut_sample + 128)
        quiet = rms(cut_sample - 32768, cut_sample - 32512)
        meta[name] = (ok, near, far, mute, quiet, max(gaps))
        listen = f"{TAG}-cut-{name}"
        mixed = os.path.join(OUT, f"cut-{name}.wav")
        run(listen, {"RunMode": "$07", "RunMethod": "$01", "RunSample": "$01",
                     "RunSong": "$01", "RunCut": f"${mode:02X}",
                     "RunCutSlot": "$00", "RunCutBlock": f"${CUT_BLOCK:02X}"},
            200, extra=["--wav", mixed, "--channels", "each"])
        wav_highpass.main([mixed, os.path.join(FM, f"s20-cut-{name}.wav")])
        emit(f"{name:>4}: the chord's 250 blocks then the bass's: {ok}; DAC-off at the cut "
             f"{max(gaps):.0f} T; largest step within 10 ms {near:.3f} (elsewhere {far:.3f}); "
             f"RMS at the cut {mute:.3f} (a quiet window 1 s earlier {quiet:.3f})")
    emit(f"the drop raises both figures near the cut: step {meta['hard'][1]:.3f} to "
         f"{meta['fade'][1]:.3f}, RMS {meta['hard'][3]:.3f} to {meta['fade'][3]:.3f}")
    emit("")

    # -- the song in WRAM ----------------------------------------------------
    emit("== the song")
    song = f"{TAG}-song"
    out = sh([GB, "run", ROM, "--session", song, "--frames", "120",
              "--patch", "RunMode=$07", "--patch", "RunMethod=$01",
              "--patch", "RunSample=$01", "--patch", "RunSong=$01",
              "--audio-summary"]).stdout
    writers = [ln for ln in out.splitlines() if ln.startswith("audio_writer")]
    vblank = [w for w in writers if "VBlankISR" in w]
    wave_writer = [w for w in writers if "ReloadSram" in w][:1]
    pattern = view(song, "wSongPulse", 16)
    emit(f"the pattern in WRAM at wSongPulse: {pattern.hex()}")
    emit("its pulse and noise writes, by writer PC:")
    for w in vblank:
        emit(f"  {w}")
    for line in out.splitlines():
        if line.startswith("audio_loudness") and "take=square1" in line or "take=noise" in line:
            emit(f"  {line}")
    emit(f"the wave reload's writes come from {wave_writer[0].split('symbol=')[1].split()[0] if wave_writer else '?'}")
    emit("")
    with open(os.path.join(OUT, "report.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print(f"wrote {os.path.join(OUT, 'report.txt')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
