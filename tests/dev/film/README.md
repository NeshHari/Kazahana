# The film

There are two ways. **Live** (`live/`) is the one the films are made with: the desktop as it runs, in real time, played by a script through a real keyboard and pointer, and recorded from outside. **Picture by picture**, with a clock that goes slower, needs no graphics card and no screen; it is for looking at a play while it is written.

## Live

In the machine that is filmed, from a checkout of this repository:

```sh
L=tests/dev/film/live
$L/stage on 2560x1440 1.6667     # keeps what is in this home, puts made-up things there, and starts the machine again; "again" before the next take
$L/stage ready                   # after it: the player waits at its second
$L/play.py tests/dev/film/plays/tour.play
$L/late.py tour.minato           # how many pictures came late, by Minato's own count
$L/stage off                     # everything as it was
```

xmonad, niri and Hyprland all begin with the size and the scale that `stage` was told, so the film can go from one to the next without a jump. What the desktop's own keys open in a window of its own (Super+Ctrl+G and a letter), and every program with windows, comes along whole; a bare shell comes back empty.

`stage on` lets orders into Minato (`MINATO_ORDERS=1` in `/etc/environment`, for the counting) and sets a time zone in which it is the middle of the day, since the dinner of the made-up calendar has to be still to come (the weather is that of a place in the same zone); `stage off` takes both back. It wants `sudo` without a password: only for a machine made for this.

| File | What it does |
| --- | --- |
| `plays/epic.play` | the grand tour, 5:38, to a longer Slow Honey made of the same bars: `~/film/song-long.wav`, `stage ready 15 long` |
| `plays/tour.play`, `plays/short.play` | the whole tour, and the short film, at scale 2 (1.5 at 1920x1080) so that a phone can show it. Where the windows stand differs from one time to the next: `move @desk.folders` and `seek desk.folders` ask Hyprland and niri for the one that is meant; `reach desk.editor caps+e` presses the key only if that window has not the keyboard yet |
| `live/play.py` | the hand: every key has its moment by one clock that starts with the song |
| `live/devices.py` | the keyboard and the pointer, made in the kernel (uinput): the desktop gets what real ones give |
| `live/song.py` | the music player, on the bus like any other, and it sounds. Wound to another place it stays in time with the bar |
| `live/keys.py`, `live/seekey.ini` | the keycaster: [Seekey](https://github.com/Nakanomk/Seekey) 0.3.3 (MIT), built from its source by `stage keycaster FILE` with the three patches beside it, in the accent that is on and the font of the theme. It shows what does something, shortcuts and keys such as Tab, Enter and Print, and no line that is typed. Two capsules at most, Super first in every chord; the row glides when the oldest one goes, and stands higher while the dock of deep focus is below it. After a change in a patch or in `seekey.ini` it has to be built again. The colours are those watari writes down for the accent, so a new theme needs nothing here |
| `live/label.qml` | "Live demo", in red with a dot that pulses: a window of the desktop that is filmed. It stands on the title nearly twice as large, in the place the title picture keeps free, so that a small preview can be read; the hand takes it with the pointer and carries it to the lower right, it grows small on the way, and there it stays on all three desktops. `live/test_label` tests it, with the tools of `tests/check`. In the grand tour it is carried round the title and not through it, and is back on it in the last picture |
| `live/point` | what the film has to say next: a new note in the scratchpad's second slot, with its name on the first line, put there while the pad is out of sight. So it opens clean, and the note before it is gone |
| `live/walls.py` | how long each wallpaper is seen, by night and by day, out of a play's lines `wall`; `play.py` says the same out of what really was on the wall |
| `live/screen.py` | asks VMware's graphics driver for a size that its screen does not offer, such as 2560x1440; `stage` does that before anybody logs in |
| `live/piece.py` | cuts a scene out of a play, to look at it alone |
| `live/stage` | the made-up home, and the way back |
| `made-up.sh`, `state.py` | what is in that home: a folder, a note, dates, to-dos |
| `live/reach.swift` | on the Mac: how many new pictures of the machine arrive there. **This is the count that says how a take will look**: `late.py` said 0 late while only half of them came through, because the Mac was busy with other work. Nothing else runs during a take |
| `live/even.py` | on the Mac: works out from the recorded pictures themselves where the film stood still in the middle of a movement. Minato's own count and the number of pictures that arrive both missed that |
| `live/loud.py` | lays the sound that was heard over the song and says, beat by beat, what the hand did to its loudness |
| `live/master.py` | on the Mac: the film's sound, made and measured. `make` cuts it out of the recording with one gain for all of it, and lets its end ring out, `check` says how loud each scene of the finished file is, `stands` takes the song out of the recording and says how far each sound of the desktop stands above it, `try` shows what another `plays/epic.mix` would have done to the same recording. The grand tour's mix is one number for all of the song: what is heard to change in it, a hand changes on the screen. The targets stand at its top, each with its reason; one missed ends it with FAILED. `live/test_master.py` tests it |
| `live/obs.py` | on the Mac: tells OBS to start, to stop or to hand out one picture, over its own remote control |
| `live/obs-setup.py` | on the Mac: a profile and a scene for OBS that take only VMware Fusion, in full screen on a screen of 2560x1440, and its sound: one dot of the machine is one dot of the film. Why full screen and not a window is said in it. It writes into OBS's own settings, so whoever owns the Mac is asked first |

Recording costs the machine nothing if it is done from outside it, by the computer the virtual machine runs on. At 1920x1080 in the VMware machine no picture came late: 0 of 6703 and 0 of 7538 with 4 processors and 8 GB on 24 December 2026, 0 of 7204 for the tour and 0 of 3351 for the short film with 8 and 16 GB the night after.

**The keycaster reads every key.** Its source was read before it was used: nothing goes out over a network, no key is written down (unless it is started with `--debug-input`). It stops when the session is locked, which this desktop's lock tells the system since 25 December 2026. All the same it runs only while `play.py` does and never beside the real lock, nobody types a password meanwhile, and the lock in the film is a play that needs no key.

**What must be said with such a film:** a script presses the keys, and it ran in a virtual machine. Nothing is drawn over it afterwards and nothing is cut out; the song gets softer or louder only where a hand turns it on the screen, but for the film's first 0.3 seconds and its last two; the keys in the corner are shown by the keycaster, as they come.

## Picture by picture

Films the real desktop, one picture at a time, and makes the file for the post out of it. The plan (what is shown and why, titles, texts) is not in the repository but in the notes of whoever is making it.

```sh
SCRIPT=1 ENV="THEME=ukiyo SCALE=1.25" tools/check.sh demo-film "../dev/film/film full"   # the take, 1920x1080
SCRIPT=1 tools/check.sh demo-film "../dev/film/cut full"                                 # what is written into it, the MP4s, a sheet
```

It is one take of the whole screen, from beginning to end: no cut, no camera that goes near.

Both want what `tests/check` wants (`tests/check/.tools`). The first take builds Minato once more, from the same source: some of what it is made of asks the kernel for the time directly, and `--cfg rustix_use_libc` makes it ask where `slow.c` can answer. Everything lands in `$CHECK_OUT/film`, and nothing of it belongs in the repository. It was tried in the VMware machine as well, and that doesn't work: recorded as it runs, one picture in eleven came late at the very best, and on a desktop without a screen the island dies there, because the graphics card won't share pictures with it ("importing the supplied dmabufs failed").

| File | What it does |
| --- | --- |
| `film` | starts the desktop without a screen, plays a play, keeps every picture: `PLAY.mkv` (lossless), `.log`, `.marks`. `STILL=1`: only a picture at each mark, in four minutes. `SIZE=960x540 SCALE=0.625 POINTER=17 SLOW=6`: the same picture in half the size, to judge the pace |
| `cut` | writes the notes and at the end the name into the take, lays the song under it, and makes `PLAY.mp4`, one without sound, a small one, a poster and a sheet with a picture of every second. `WAY=` is the last line of the card, `LOUD=` another sound, `NOTES=0` leaves the notes out |
| `plays/full.play` | what the hand does, to the hundredth of a second: everything on the desktop once, in an earlier order. `try.play` is a short one, to see that it all works |
| `plays.py` | how a play is read; the lines are explained there |
| `notes.py` | what is written into the picture: the keys on caps that go down and up with the finger, what they do, a ring at each press of the pointer, the take's own time |
| `ear` | gives Uneri (`watari hear`) the song's own samples at the film's pace, in the place of `pw-record` |
| `hand.py` | makes real key and pointer events of a play, for `tests/dev/nix/vinput`. `hand.py check plays/epic.play` says what a hand cannot do as it is written there; `test_hand.py` tests that check |
| `slow.c` | the clock |
| `clock` | sets it: the pace, and the time of day in the film |
| `reel.c` | the recorder |
| `song.rs` | "Slow Honey", the film's sound: sums, nothing of anybody else's. The plays are set to its bars |
| `late.py` | counts the pictures that came late |
| `leaps.py` | finds where the picture leaps instead of moving |
| `home.sh`, `state.py` | the home of somebody who doesn't exist: notes, dates, to-dos. Their networks, headphones and loudspeaker are the stand-ins of `tests/check` |

### Why it is honest

No graphics card is needed, and hardly a picture comes late (6 of 1354 in the third draft, 32 times slower), because the clock is slow: `slow.c` stands between the desktop and the system's clock, and Minato, xmonad, the island, the programs and the hand all read one clock that runs 24 times slower (`SLOW=`). So the processor has 400 ms for what a graphics card draws in 16. `reel.c` keeps each picture that the compositor draws, and they are played at 60 a second. Nothing is drawn between two pictures, nothing is faster than anything else. It is one take. The key caps are drawn afterwards, but only for keys that were really pressed, at the moment they were. Where the player is wound to another place of the song, the film's sound goes there with it.

What such a film can't show is how long *work* takes: a program that needs half a second of processor seems to start at once. The film opens a few, so whoever posts it says how it was made, and that this is no measure of speed.

The weather and the rates of exchange are the real ones, from the internet, and so are the day and the hour. Made up are the notes, dates, to-dos and the message, the networks, the headphones, the battery and the loudspeaker.

Files are dated by the film's clock, too (`rename` in `slow.c`): watari asks which is newer, the wallpaper or the wish for another theme.

### Making it again

1. `STILL=1`, and look at the pictures.
2. The take, on a quiet machine. `film` says how many pictures came late; more than a few: a larger `SLOW`.
3. `cut`, and look at the sheet as a stranger would, then at the film itself, once at full size and once as small as a phone.
4. If `film` says that the island ended with 137, the machine had no memory left (`grep oom_kill /proc/vmstat`): wait until there are 3 GB.
5. Look for names: no name of the machine, of a person, of a real network. What is made up is in `home.sh`, `state.py` and `film`.
