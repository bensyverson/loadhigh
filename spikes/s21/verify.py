"""S21: does any slice of the halt-paced stream overrun its byte period? (SameBoy)

Run: python3 -B -I spikes/s21/verify.py [FRAMES [PITCH ...]]    # default 600 frames, every pitch

With LATE_CHECK on (include/halt.asm) every slice counts itself late when the timer's
flag is already set at its HALT: the write after it is late. A held note runs FRAMES
frames at each pitch, the VBlank work, the song and the dot all going; prints the late
count, the last late slice, and the frame budget. LATE_CHECK costs 32 T a slice, so a
pass here is a pass without it.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import calibrate as c  # noqa: E402
import make_data  # noqa: E402


def main(argv):
    frames = int(argv[0]) if argv else 600
    only = [int(a) for a in argv[1:]]
    semis, _, ns = make_data.stream_pitches()
    c.bake_image()
    for i in only or range(len(semis)):
        c.sh([c.GB, "run", "--session", c.BAKE, "--at", "baked", "--patch", "RunPat=$00", "--patch", f"RunPitch=${i:02X}",
              "--patch", "RunSlices=$FF", "--frames", str(frames)])
        late, at = c.read(c.BAKE, "[wLate]"), c.read(c.BAKE, "[wLateAt]")
        budget = c.sh([c.GB, "run", "--session", c.BAKE, "--frames", "60", "--frame-budget"])
        row = [l for l in budget.splitlines() if l.startswith("frame_budget")][0].replace("frame_budget ", "")
        print(f"pitch {i} ({semis[i]:+d}, n {ns[i]}, budget {4 * ns[i] - 188} T): late {late} (last slice {at}, mask ${c.read(c.BAKE, 'u16[wLateMask]'):04X}); {row}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
