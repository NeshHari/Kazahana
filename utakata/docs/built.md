# How Utakata is built

Five crates. Each can be built, tested and changed by itself.

| Crate | What it is | What it may use |
| --- | --- | --- |
| [`keep`](../crates/keep) | the notes: plain files, order, slots, search, earlier versions, merging what another machine wrote | nothing of ours |
| [`think`](../crates/think) | reads a note: kinds, sums, units, money, dates, lists, timers, code | nothing of ours |
| [`ink`](../crates/ink) | editing: carets, selections, undo, finding | nothing of ours |
| [`face`](../crates/face) | the window: drawing, motion, keys, touch, themes | `keep`, `think`, `ink` |
| [`utakata`](../crates/utakata) | the program: the background process, the command line, everything that needs the desktop | all |

The first three have no window, so they are tested without a desktop. `think` and `ink` use no threads and no clock either: text goes in and facts come out. The top of each `lib.rs` says what the crate promises to the others.

## The process that stays

The first `utakata` starts a background process, `utakata stay`, which holds the window and listens on a socket in `$XDG_RUNTIME_DIR`. Every later `utakata` sends it one line of JSON and ends. That is why the window opens at once, and still knows where you were.

- **One for each login.** A lock file makes sure of that. If you open it on another desktop, it ends on the old one and starts on the new. After a crash the next key press starts it again. A note is saved when you pause for a quarter of a second, and every 0.6 seconds while you type; what came after the last save is in `$XDG_RUNTIME_DIR/utakata-typed`, in memory, and the next start takes it from there. Only of a note over 1 MB can that last part be lost.
- **Commands about notes do not go through it.** `utakata add --to`, `list`, `throw` and so on open the folder themselves, and the window notices the change as it would from any other program. So they work over ssh, and a window that hangs cannot lose what you add.
- **The window does nothing with the desktop itself.** It sends a `Wish` (copy this, run that command, ring at this time) and gets an `Order` back with the result. It never waits: whatever takes time runs in a thread of its own.
- **The window is as high as its note** until you give it a size. That size is kept in `size` in the state folder (`~/.local/state/utakata`); delete the file and the window follows the note again. As a tile it fills its place. Hyprland does not let a floating window choose its height, so there Utakata says the height in its window's tag, and our `hyprland.lua` sets it; with a Hyprland config of your own, copy the lines about Utakata from there.
- **Nothing runs at rest.** One kernel timer serves all clocks. It goes by the time of day, so it is still right after sleep. Folders are watched, not polled.

`crates/utakata/src`: `words.rs` is the command line, `notes.rs` how it finds and prints notes, `line.rs` the socket, `stay.rs` the background process, `commands.rs` the `::commands`, `clocks.rs` and `bell.rs` the timers, `picture.rs` reads the words in a picture, `give.rs` exports pages and text, `settings.rs` has the settings, `toml.rs` writes their file without losing your comments, `region.rs` and `ghostty.rs` read the defaults of the system and the terminal, `finish.rs` makes the shell completions.

## To add something

**A kind of note.** Add it to `Kind` in `crates/think/src/lib.rs`, then to the place there that reads the first line. If users should be able to give it words of their own, name it in `kind()` in `crates/utakata/src/settings.rs`. Add a row to the table in the README.

**A unit.** A line in the table in `crates/think/src/units.rs`: its names, what it measures, how much of the base unit it is. Add an example to `WORDS.md`: a test works out every example there.

**A line that is no plain sum**, like a loan or a shared bill. A form in `crates/think/src/forms.rs`, and its word in `KEYS` there. It answers only if the line can be read in one way; add one that cannot to `nothing_is_guessed` in `tests/life.rs`, and an example to `WORDS.md`.

**A language for code.** A row in `LANGS` in `crates/think/src/code.rs`: its keywords, its strings, its comments.

**A command.** For yourself: [commands.md](commands.md). For everybody: a name and a line of help in `OURS` in `crates/utakata/src/commands.rs`, and what it does in `ours()`. It returns `Instead`, `Add` or `Say`.

**A key in the window.** A row in `ACTIONS` in `crates/face/src/keys.rs`. The list of actions in the window, the hints and `utakata keys` are all made from it, and a test fails if one key means two things.

**A key of the desktop.** `keys/keys.toml`, then `keys/build`.

**A setting.** Only one that people would really choose differently. It needs:

- the field and its default in `Settings`;
- a row in `ROWS` in `crates/utakata/src/settings.rs` with its title, what it takes and what it is about. The page in the window, `utakata settings` and its JSON are all made from this row;
- its value in `get()`, `fit()` and, if there is something to show, `example()`;
- the same words, with the default, in `utakata.toml` beside it. A test fails if the file and the table differ. A sentence with a word in quotes is about the file, and the page leaves it out.

**A command-line word.** A row in `run()` in `words.rs`, a line in `HELP`, a row in `finish.rs`. A test fails if the last two do not agree.

## To test

```
cargo test                      everything but the desktop
cargo clippy --all-targets
tests/check/run w-utakata w-utakata-around w-utakata-settings w-utakata-desk
```

The last line, run from the top of the repository, starts a whole desktop without a screen and does everything by keys: it writes, kills the program while writing, lets another program write in the open note, and waits for a timer that rings while the window is away.
