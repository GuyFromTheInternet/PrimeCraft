# Your sounds

PrimeCraft ships no sounds. Put your own here and the game plays them; with none, it is silent.

The layout is the Java game's `resources` folder:

```text
assets/sounds/newsound/step/grass1.ogg     effects: grass1 to grass4 are the sound step.grass
assets/sounds/sound/random/click.ogg       effects, in b1.7.3's older folder
assets/sounds/streaming/13.ogg             records: the record "13"
assets/sounds/music/calm1.ogg              music
assets/sounds/newmusic/hal1.ogg            music
```

- **Names.** A file is named by its path below its folder, without the extension and without trailing digits:
  `newsound/step/grass1.ogg` and `newsound/step/grass2.ogg` are two variants of `step.grass`, and each time it plays
  one is picked at random. Records keep their digits.
- **Formats.** Ogg Vorbis (`.ogg`), b1.7.3's scrambled Ogg (`.mus`) and PCM WAVE. Music and records must be Ogg
  Vorbis.
- **Elsewhere.** To use a folder somewhere else, such as an old `.minecraft/resources`, set `PRIMECRAFT_SOUNDS` to it.

Nothing here is committed: `.gitignore` keeps everything in this folder out of git except this README.
