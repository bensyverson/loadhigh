"""Applies the Game Boy's output high-pass filter to a WAV that gbcli rendered.

Run: python3 -B -I scripts/wav_highpass.py IN.wav OUT.wav [--cgb]

gbcli renders through SameBoy with its high-pass filter off (gbcli's shim
never sets GB_set_highpass_filter_mode, so it stays GB_HIGHPASS_OFF), so the
DC offset each DAC and volume change makes reaches the WAV as a raw step.
Real hardware passes the output through a capacitor. This applies SameBoy's
GB_HIGHPASS_ACCURATE model to the samples after the fact: a one-pole filter
whose capacitor keeps pow(0.999958, clock / rate) of its charge each sample
on a DMG (0.998943 on a CGB), as SameBoy/Core/apu.c does. Run on 16-bit
PCM; any channel count.
"""

import array
import sys
import wave

CLOCK = 4_194_304


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print(__doc__)
        return 2
    src, dst = argv[0], argv[1]
    base = 0.998943 if "--cgb" in argv[2:] else 0.999958
    with wave.open(src, "rb") as w:
        params = w.getparams()
        if params.sampwidth != 2:
            print("wav_highpass: only 16-bit PCM", file=sys.stderr)
            return 1
        samples = array.array("h", w.readframes(params.nframes))
    if sys.byteorder == "big":
        samples.byteswap()
    keep = base ** (CLOCK / params.framerate)
    channels = params.nchannels
    caps = [0.0] * channels
    out = array.array("h", bytes(len(samples) * 2))
    for i, s in enumerate(samples):
        c = i % channels
        y = s - caps[c]
        caps[c] = s - y * keep
        out[i] = max(-32768, min(32767, round(y)))
    if sys.byteorder == "big":
        out.byteswap()
    with wave.open(dst, "wb") as w:
        w.setparams(params)
        w.writeframes(out.tobytes())
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
