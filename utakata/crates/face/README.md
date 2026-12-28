# utakata-face

The window of Utakata: it draws the notes, answers keys, touch and the wheel, and animates all of it.
Its whole state is in `App`, which knows nothing of Wayland: keys go in, a list of things to paint comes out. Only `window.rs` and `window/events.rs` talk to the compositor.
So nearly all of it can be tested and looked at without a desktop.

| File | What |
| --- | --- |
| `app.rs` | the app itself; in `app/` moving between notes, writing, what keys and commands do, orders from outside, and what goes on by itself |
| `keys.rs` | every action with its name and its keys; the list of actions is made from it |
| `modes.rs` | Vim keys, from `utakata-ink` |
| `hand.rs` | pointer, touch, wheel |
| `hold.rs`, `aim.rs` | numbers that are dragged or stepped, and the names in a note; an answer that is set, with `utakata_think::solve` |
| `page.rs` | the layout of one note: only the lines in sight |
| `view.rs`, `grid.rs`, `panel.rs`, `slide.rs`, `clocks.rs`, `pictures.rs` | a note; all notes; palette, search, suggestions; earlier versions; timers; pictures. The strips above and below a note are in `view/strips.rs`, the keys, pointer and drawing of all notes in `grid/` |
| `choose.rs`, `menu.rs` | the page of settings; the right-click menu, the buttons and the scroll bar |
| `seek.rs`, `link.rs` | what a search means, by day and kind too; links between notes, the look at one, the way back |
| `teach.rs`, `lift.rs` | what an empty note shows, and the hints; dragging a list item |
| `roll.rs` | the selection mark and the scrolling that all lists share |
| `digits.rs` | a number that changes: its digits roll, up if it grows and down if it falls |
| `fall.rs` | a note thrown away runs into the message about it, and comes back out of it |
| `room.rs` | the height of the window: that of its note, unless somebody resized it |
| `pour.rs` | the sheet that menus, palette, suggestions and settings open in, growing out of what was pressed |
| `water.rs` | springs and timing, after `seseragi/water.mjs`; a test compares them with `seseragi/tests/motion.json` |
| `paint.rs`, `pen.rs`, `words.rs`, `look.rs` | painting, drawing, text, the desktop's themes |

## As high as its note
The compositor says how large the window may be. It takes that width, and as much of the height as the note needs, 300 at least. Its lower edge moves there on a spring. The text is in its place at once, and the edge is never above the caret while you type.
The buffer is always as high as the window may be, and the compositor is told which part to show. So growing needs no new memory and hardly any painting.
If you resize the window, that size is written to `size` in the state folder and wins from then on. Delete the file and the height follows the note again. Tiled or fullscreen, it fills its place.

## Why it paints without the graphics card
Two versions were measured on the test machine (no graphics card, Mesa's software renderer): shared memory in which only what changed is painted, and OpenGL ES.

| | shared memory, all of Utakata | OpenGL ES, two sheets that slide and nothing else |
| --- | --- | --- |
| First frame | 5 to 14 ms | 46 to 141 ms |
| A frame of a swipe, 1280x800 | 0.2 ms, worst 5.5 | 4.4 to 10 ms, worst 45 |
| A frame of a swipe, 3840x2160 | 0.6 ms, worst 6 | 32 ms, worst 134 |
| Memory, 1280x800 | 46 MB | 104 to 108 MB |

A page is mostly background: from one frame to the next a few letters or a caret change, and copying a sheet that slides is cheap. On a real card OpenGL would be faster than this table says;
that was not measured. Its memory and its slow start would stay, and machines without a card would need a second way of drawing.

## How fast it is
`cargo run --release -p utakata-face --example measure THEME.json [LINES]`. Median and worst in ms of processor time of the window's thread, the lowest worst of four runs with four cores. Large areas are painted by several threads, and what the others do is not in it. Neither is the compositor.

| | 1280x800 | the same, 100 000 lines | 3840x2160 | the same, 100 000 lines |
| --- | --- | --- | --- | --- |
| First frame | 1.9 | 48.7 | 2.2 | 50.8 |
| A key at the end | 0.03 / 0.25 | 0.03 / 0.95 | 0.05 / 1.0 | 0.05 / 2.8 |
| A key at the beginning | 0.03 / 0.05 | 0.47 / 0.54 | 0.05 / 0.08 | 0.53 / 0.72 |
| Scrolling | 0.10 / 0.22 | 0.18 / 0.36 | 0.48 / 0.62 | 0.48 / 1.4 |
| From note to note | 0.11 / 0.25 | 0.12 / 0.40 | 0.46 / 1.3 | 0.46 / 1.2 |
| Throwing a note away, the key | 0.50 / 0.56 | 0.48 / 0.56 | 1.7 / 2.2 | 2.2 / 2.6 |
| Throwing a note away | 0.15 / 0.93 | 0.13 / 0.88 | 0.45 / 4.7 | 0.55 / 4.8 |
| Bringing it back | 0.20 / 0.39 | 0.15 / 0.47 | 0.77 / 2.0 | 0.94 / 2.0 |
| To all notes, the key | 0.4 | 51.0 | 1.9 | 55.3 |
| To all notes | 0.47 / 0.98 | 0.53 / 2.1 | 1.1 / 4.4 | 1.4 / 5.3 |
| Memory (Pss) | 33 MB | 96 MB | 167 MB | 187 MB |

In this run the long note was changed right before the key that opens all notes, so its words are looked up anew then: about 50 ms for 100 000 lines, 3 to 5 for 5000. In the program that is done at the pause after typing.

On the test desktop it takes 0.2 to 17 ms from a key press to the frame handed to the compositor, most of it waiting for the next frame's turn. At rest it draws no frames and does not wake up.

With 5000 notes (`cargo run --release --example many -- tests/themes/dark.json 5000`), in milliseconds: the first search 32, any after it 0.2 to 4.4, a letter typed in all notes 1.9 (worst 6.3), Ctrl+O 4.3, what is linked with a note 2.0.

## Looking at it
`--example picture OUT THEMES 720x560@2 dark light -- plain grid palette` paints scenes from made-up notes; `--example window FOLDER` opens the window alone.
`strip=18,1,0,0,460,420,6` in a scene shows what comes after it moving: 18 frames of 460x420 side by side, six in a row (`plain+strip=18,1,0,0,460,420,6+throw`).
`UTAKATA_TIMES=1` prints how long each frame took. `UTAKATA_SEED` and `UTAKATA_STEPS` make the random key tests run differently and longer.

## Crates
cosmic-text and swash (text in every script, glyphs), smithay-client-toolkit (Wayland), serde_json (themes), png and zune-jpeg (pictures in notes). All of them MIT or Apache.
