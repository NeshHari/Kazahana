# Suikin

Suikin (水琴, a jar buried in a garden, in which drops of water ring) is a sound engine, for a desktop and for any program that wants short sounds. It is part of [Kazahana](../README.md), and can be used without it.

Every drop is computed when it is asked for, from a score and a few numbers that say what a drop is made of. There are no recordings and no sound files.

`cargo run` in this folder plays each line it reads, and `cargo run -- dew/press 0.6` plays one. On the desktop the same is `watari sounds`.

| You want | Use |
|---|---|
| a sound in the island | `Sounds.play("press", item)`: [Sounds.qml](../quickshell/.config/quickshell/island/Sounds.qml) says when, and from which side |
| a sound from a script or another program | `watari sounds dew/press 0.6`: a set, a kind, how loud from 0 to 1, and if you like a side from -1 (left) to 1 |
| many sounds, soon after each other | one `watari sounds` that stays, and a line for each. `ready` opens the stream, as a sound may follow |
| the bell of a timer | `watari sounds bell 0.4` once, `watari sounds ring` until you end it, louder each time |
| other notes, for a film or a song | the line `scale D E G A` to `watari sounds` or `cargo run`; on the desktop `"soundsScale": "D E G A"` in `island.json` |
| the same in a Rust program | this library: `once`, `ring`, `serve`. Utakata uses `ring` |
| a file, to listen to or to measure | `cargo run -- write FILE.wav 48000`, with lines such as `0.5 dew/up 0.6` for what comes after half a second |

## How it works

| File | What is in it |
|---|---|
| [voice.rs](src/voice.rs) | what a drop is made of, a set of numbers for each set of sounds, and how much one differs from the next |
| [score.rs](src/score.rs) | which notes a sound has and when, and how loud it is beside a press |
| [turns.rs](src/turns.rs) | the melody of a list, and what is left out or softer when many sounds come at once |
| [mixer.rs](src/mixer.rs) | computes the samples of everything that sounds at the moment |
| [pipewire.rs](src/pipewire.rs) | the stream: PipeWire asks for samples when the speaker needs them |
| [ring.rs](src/ring.rs) | hands the sounds to the thread that plays and back again, so that it never has to wait or to ask for memory |
| [player.rs](src/player.rs) | reads the lines, opens the stream and closes it after six seconds of quiet |

- **A drop** is a sine that is on its note almost at once and dies away, with a touch of noise at the start and an octave that goes before the note does. It hardly slides: a long slide is what makes a drop say "boing". The set `drop` has more of a slide, and a small bubble that rises after it. That is all the water there is.
- **Dew: nothing slides.** In `cream` and `drop` a panel, a workspace and a splash pour from one note to another, up to 712 cents in an eighth of a second. In `dew`, the default, which has cream's drops, two single drops stand for that, the note it comes from and the one it goes to, and a splash is not heard while it falls. A test holds every drop of it within half a semitone of its note after 10 ms.
- **One scale.** Every note is C, D, E, G or A, so whatever follows whatever fits. A line `scale D E G A` gives the sounds other notes from then on, to go with a piece of music: each written note goes to the nearest that is in it, and a list still has eight. Down a list the notes fall, up they rise, always to the neighbour, and at the end of the scale the line turns round. After a pause it starts in the middle again.
- **No two are alike.** Pitch (by at most 6 cents), glide, length, loudness and the moment of the small bubble differ a little each time. The [tests](src/tests.rs) hold this within bounds, so that a press stays a press.
- **It gets tired.** A key that is held gives fewer, softer, darker and drier steps, down to about five a second.
- **A row of splashes becomes ripples.** Splashes less than 1.5 s apart are in a row, and so are bubbles that burst: each is a little softer and darker than the one before, down to 8 dB less at the eighth. After four seconds without one the next is whole again.
- **Drops join.** A new one starts in step with what still sounds. Out of step, the two would cancel each other for a moment, and that is a tick.
- **As loud as it is written.** At its start the engine listens to each sound once through the curve of an ear (A-weighting), and brings it to what the score says. So you can change a sound without setting its level by hand.
- **Soft, or beside music.** Up to 60 % the volume is a plain share, for a quiet room. From there to 100 % it grows by 20 dB more, so that the top is heard next to music. What many loud sounds add up to is bent softly below the limit and never cut off.
- **Any rate.** It computes at the rate of the speaker, 44.1 or 48 kHz or another, so nothing has to be converted.
- **Nothing at rest.** Without a sound for six seconds there is no stream, and the process waits for a line.

It loads `libpipewire` when the first sound comes. No header is needed to build it, and a program that uses it starts without PipeWire too, only silent.

## To add a sound

1. In `score.rs`, a line in `SOUNDS` with its loudness beside a press, in dB.
2. Its notes in `notes`, for instance two drops, the second a beat later and softer:

   ```rust
   "found" => {
       self.beat(0.0, drip(A4, 1.0).long(0.8).dry());
       self.beat(1.0, drip(D5, 0.6).wet(1.5));
   }
   ```

3. For the island: its name in `RANK` in [sounds.mjs](../quickshell/.config/quickshell/island/sounds.mjs). The place in that list says which of two is heard when both happen at once. Then `Sounds.play("found", item)`.
4. `cargo test`. If it is too long, too sharp, not soft enough at its start or not as loud as written, a test says so with the numbers. `tests/check/contracts` compares the lists.

## To change the water

`SETS` in `voice.rs`. `attack` and `soft` make it softer or clearer, `bend` and `glide` more or less of a slide, `touch` a clearer start, `last` longer, `wet` wetter. The first set is the default. A new entry is a new set; its name also goes into `sets` in Sounds.qml, and a line for it into [Picker.qml](../quickshell/.config/quickshell/island/panels/Picker.qml). `flow` is 1 if sounds pour from note to note, and 0 if single drops stand for that. All sets play the same score, but where nothing flows the arms with `if v.flow == 0.0` come first.
