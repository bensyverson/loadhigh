"""S21: plays the 16-step pattern through the halt-paced stream in SameBoy and checks it.

Run: python3 -B -I spikes/s21/pattern.py

From the baked checkpoint (RunMode 7, the defaults: RunPat 1, one loop slice a note):
the late slices over the whole pattern (LATE_CHECK's counter, include/halt.asm), the frame budget (lag frames), and the audio, saved
to local/s21/pattern*.wav for Ben to hear. 17 steps, 132 frames each, so 2,300 frames.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import calibrate as c  # noqa: E402
import make_data  # noqa: E402

FRAMES = 2300


def main(argv):
    semis, _, ns = make_data.stream_pitches()
    c.bake_image()
    wav = os.path.join(c.OUT, "pattern.wav")
    c.sh([c.GB, "run", "--session", c.BAKE, "--at", "baked", "--frames", "1"])
    out = c.sh([c.GB, "run", "--session", c.BAKE, "--frames", str(FRAMES), "--frame-budget", "--wav", wav, "--channels", "each"])
    print([l for l in out.splitlines() if l.startswith("frame_budget") or l.startswith("frame_lag")][:6])
    print("late slices over the pattern:", c.read(c.BAKE, "[wLate]"), "(last slice", c.read(c.BAKE, "[wLateAt]"), ")")
    print("wStep", c.read(c.BAKE, "[wStep]"), "wVB", c.read(c.BAKE, "[wVB]"))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
