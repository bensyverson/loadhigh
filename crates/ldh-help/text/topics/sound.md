# Sound effects, music and the four voices

  sfx blip: tone E6 to A6 for 4   an effect: a pulse2 note sliding between
                           two notes over 4 ticks; a bare name (sfx blip
                           coin) declares silent effects, play does nothing
  song theme               declare a song (hUGETracker music): its file is
                           assets/song/theme.uge or .song, not assets/music
  play blip                start an effect; heard with the next frame
  music theme              start a song;  music stop,  music pause

The DMG has four voices: pulse1 (with a pitch sweep), pulse2, wave and
noise. An effect takes the voices it uses from the music for as long as it
lasts; the music keeps its time and comes back on them. A program with no
song carries no music driver.

An sfx with a tone is the one effect a program gets with no use line; a bare
sfx name makes no sound at all. For any other sound, or to call sound.* yourself
(a noise, a sweep, a voice stopped), write use std.sound.

To play voices yourself, use std.sound. It strikes a note, moves a
sounding note's pitch or the wave's volume without restarting it, and stops:
  sound.pulse(.one, tone, p)   strike pulse1 (.two for pulse2)
  sound.wave(.full, p)         strike the wave voice;  sound.volume(.half)
  sound.noise(.long, env, 40)  strike the noise voice
  sound.tune(.pulse1, p)       move the pitch;  sound.stop(.pulse1)
  sound.pitch(36)              a pitch: 36 semitones above C1, middle C
A stopped note stays stopped: a tune or sound.volume after sound.stop does
not bring it back; strike it again.
A pitch is a u16 in 256ths of a semitone. Tone holds the duty, the volume
envelope (Env: level 0 to 15, way, pace) and a length; a pulse or noise
note changes volume by its envelope. Values are clamped, so none stops a game.

A scene that plays voices itself owns them, and says so as a setting:
  voices pulse1, wave      or  voices all
There the music leaves those voices alone, and an effect that strikes one
is dropped. A std.sound call on a voice the scene does not own stops ldh
run, naming the voice and the scene. At a scene's start every voice it
owns is stopped. Calls are heard with the frame the tick publishes.

Traps: a program that calls std.sound but declares voices in no scene is
refused, since every call would stop. While a cut has the screen off no
frame is published, so your own notes do not change; the music keeps time.
For music made as the game runs, std.sequencer plays bars of notes in a scale.

```ldh
game Sound { target: dmg, edition: 1 }

use std.sound

sfx blip: tone E6 to A6 for 4
song theme

scene Title {
  music theme
  center("PRESS A", 8)
  wait press a
  play blip
  wait press start
  goto Bell
}

scene Bell {
  voices pulse1
  let tone = sound.Tone(duty: .quarter, env: sound.Env(level: 12, pace: 3))
  sound.pulse(.one, tone, sound.pitch(48))
  wait 30
  sound.tune(.pulse1, sound.pitch(55))
  wait 30
  sound.stop(.pulse1)
  wait press start
  goto Title
}

start Title
```

Codes: D-VOICE-UNKNOWN, D-VOICES-UNDECLARED, D-VOICE-NOT-OWNED, L-SFX-VOICE-OWNED, W-SONG-SETS-MIX
See also: scenes, saving
