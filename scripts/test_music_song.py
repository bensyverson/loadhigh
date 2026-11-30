"""music_song.py: the copy of the frozen band app it writes has the composed song, and --no-draw
takes out the Stage's one paint call.

    python3 -B -I -m unittest discover -s scripts -p 'test_music_song.py'
"""

import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def composed(*flags):
    """music.ldh and scenes.ldh of a copy music_song.py writes with `flags`."""
    with tempfile.TemporaryDirectory() as tmp:
        out = os.path.join(tmp, "app")
        subprocess.run([sys.executable, "-I", "-B", os.path.join(HERE, "music_song.py"), out, "2", "2", "2", "2",
                        *flags], check=True, capture_output=True)
        texts = []
        for name in ("music.ldh", "scenes.ldh"):
            with open(os.path.join(out, name)) as f:
                texts.append(f.read())
        return texts


class MusicSong(unittest.TestCase):
    def test_the_copy_has_the_composed_song_and_still_draws(self):
        music, scenes = composed()
        self.assertIn("let SONG_EVERY: u8[4] = [2, 2, 2, 2]", music)
        self.assertIn("{ paint_some() }", scenes)

    def test_no_draw_takes_out_the_stages_paint_call(self):
        _, scenes = composed("--no-draw")
        self.assertNotIn("{ paint_some() }", scenes)


if __name__ == "__main__":
    unittest.main()
