# Utakata

Utakata (bubbles on water) is a scratchpad for notes and sums, for what you want to write down now and not file away. It is part of [Kazahana](../README.md).

Press **Super+Ctrl+N**. A small sheet comes down from the top of the screen, ready to write on. Press it again, or Escape, and it is gone; your text is there next time. You never have to name a note, save it or choose a folder. The sheet is as high as its note, until you resize it.

## Five minutes with it

**Write anything.** The first line is the title. An empty note shows a line you could write, with its answer: Tab writes it, ↓ shows another. The first time, a short guide is the note behind it (Alt+→).

**Do sums as you write.** End a line with `=` and it is worked out. Start the note with the word `math`, and every line is:

```
math
rent: 900 EUR
power: 65 EUR
total / 3 in USD             344.41 USD
rent * 12                    10 800.00 EUR
10 ft to m + 5 m             8.048 m
80 km / 50 min in km/h       96 km/h
132 EUR between 5 people     26.40 EUR
10k at 5:30/km               55 minutes
loan 200000 EUR at 4% over 30 years   954.83 EUR/month
```

A name keeps its value and its unit. Change the rent, and everything that uses it follows. The answers stand at the right edge and are not part of your text; click one, or press Ctrl+Shift+C on its line, to copy it.

**Try other numbers.** Drag a number sideways, or put the caret on it and press Ctrl+Alt+↑ and ↓ (with Shift ten times as much). All answers that depend on it follow at once: 900 goes by 10, 4.5 by 0.1, a date by days. Let go, and one Ctrl+Z brings the old number back.

**Start from the answer.** Double-click an answer, or press Ctrl+Alt+Enter in its line, and type what it should be. Utakata finds the number that leads there: for `rent * 12`, 15000 makes the rent 1250. If several numbers could change, you choose one. Dragging an answer sideways works too.

**Tick things off.** Start with `list`, or write `- [ ] milk`. Enter adds the next box, Ctrl+Enter ticks one, and the caret is out of the way until you go on. Tab and Shift+Tab move an item in and out, Alt+↑ and Alt+↓ up and down, with all that is nested below it. Or drag it by its box, bullet or number.

**Set a timer.** Write `timer 10 tea` or `timer until 17:30`, and start it with a click or Ctrl+Shift+S. It rings even when Utakata is put away.

**Paste from a web page.** Ctrl+V keeps its headings, lists, links and tables, as Markdown. Ctrl+Shift+V pastes only the words, also those in a copied picture.

**Move between notes.** Ctrl+N is a new note. Swipe with two fingers, or press Ctrl+PgUp and Ctrl+PgDn, to go through them. A note that you leave empty disappears by itself. Ctrl+W throws one away, Ctrl+Shift+T brings it back, into its slot too if that is still free.

**Find a note.** Ctrl+K searches in all notes, Ctrl+O shows them all at once. Words can come in any order and with a slip of the finger, and a day or a kind of note is understood: `ferry last week`, `todo`, `photos since March`, `rent 2025`. In "quotes" the words have to stand as they are. Enter opens the note at the place that was found, and F3 goes to the next one. The launcher (Super+P) searches the same way.

**Link notes.** `[[Boat club]]` is a link to the note with that title. Click it, or press Ctrl+Shift+O on its line; a note that does not exist yet is made. Rest the pointer on it to look at the note without going there. Ctrl+Shift+L lists what this note links to and what links here, and Ctrl+Shift+B goes back to where you came from.

**See earlier versions.** Ctrl+T goes back in time through one note. Ctrl+\ puts two notes side by side.

**Keep nine notes at hand.** Alt+Shift+1 puts a note into the first slot, Alt+1 brings it, and so on up to 9.

While you are new to it, a hint at the foot names the key for what you just wrote. Each comes at most twice, and never again once you used its key.

Ctrl+/ lists everything it can do, and `utakata keys` prints every key. For Vim keys, set `keys = "vim"` in the settings.

## What starts a kind of note

One word on the first line. You can add your own words for these in the settings.

| Word | What the note does |
| --- | --- |
| `list` | every line is a box to tick, and the foot says how many are done |
| `hamon` or `math` | every line is worked out |
| `sum`, `average`, `count` | the foot shows the sum, the average or the count of the whole note |
| `code rust` | code in its colours |
| `timer` | timers and rounds of work and rest |
| `paste` | collects what you copy |

Everything the sums understand, with an example for each line, is in [WORDS.md](crates/think/WORDS.md).

## Getting things in and out

| | |
| --- | --- |
| Super+Ctrl+Shift+N | the selected text on the screen becomes a new note |
| `utakata collect on` | everything you copy goes to the note in front, until you stop it or have copied nothing for ten minutes. A notice stays on the screen meanwhile. What a password manager marks as secret is never taken, nor copies from a program you left out with `watari clipboard never` |
| `utakata words --screen --add` | drag a box round a part of the screen, and the words in it are written into the note |
| `ls \| utakata new` | the output of a command becomes a note |
| `utakata export --all --out all.tar` | everything in one file, the bin and earlier versions too; `utakata import all.tar` brings it back, and also takes folders of text files |
| `utakata export --as html --out ~/plan.html` | a page for any browser to show or print, with the answers in it; `txt` has them too, and `md` is the note as you wrote it |

## From a terminal

The commands about notes and sums need no window, so they work over ssh too. `--json` gives a command's output to a program.

```
utakata add "call the bank" --to today
utakata sum "15% of 240 EUR in USD"
utakata search harbour
utakata search ferry last week
utakata past Plan             its earlier versions
utakata back Plan --past 3    go back to the third
```

`utakata help` lists them all. To complete them in your shell:

```
utakata finish fish > ~/.config/fish/completions/utakata.fish
```

`setup.sh` and the package do that for you.

## Commands in a note

Write `::` and a name on a line of its own: `::today`, `::sort`, `::unique`, `::upper`, `::lower`, `::table`, `::count`, `::template meeting`, `::todo`. `::today` and `::template` write at the caret, the others work on what is selected or on the whole note. Ctrl+Z takes back what they change in the note.

You can add your own: any program in `~/.config/utakata/commands` that takes text in and gives text out. [How to write one](docs/commands.md).

## Your notes are files

They are in `~/.local/share/utakata/notes`, one Markdown file for each, named after its first line. Open them with any editor, put them under git, let Syncthing carry them to another machine: Utakata shows the change while you look at it. When two machines write in the same note, both texts stay. Earlier versions of a note are kept for months, and `utakata past` lists them.

A note that is thrown away stays in the bin for 30 days. Old notes are thrown away by themselves only if you turn that on in the settings, and never one in a slot or a locked one.

## Settings

**Ctrl+comma** opens a page with all of them, and so does `::settings` on a line of its own. Up and Down choose a setting, Left and Right change it, Enter shows all its choices. Type a word to find one. An example beside each shows what it does, and a change applies at once, to every note. Delete resets a setting, Ctrl+Z undoes the last change.

| | What you can choose |
| --- | --- |
| Sums and money | your currency, its sign or its letters, how a long number is written (12 345.67, 12,345.67, 12.345,67 …), how many decimals, metres or feet |
| Days and times | day, month or year first, 24 or 12 hours |
| Notes | what a new one starts with, when old ones are thrown away, how long the bin keeps them, the folder |
| Window | size and font of the text: the desktop's, Ghostty's or your own; the usual keys or Vim's; when it opens with a new note; where ticked lines go |
| Timers and commands | whether a timer rings, when collecting ends, how long a command may take |

**Your currency** is what mixed money adds up in, what `100 USD` alone is converted to, and which dollar a bare `$` is. At first it is the one of your system's region.

The page writes into `~/.config/utakata/utakata.toml`, and so can you: comments in the file explain every setting. Your own comments and the order of the lines stay. If a line is wrong, Utakata names it by its number and uses the rest. In a terminal it is `utakata settings`, `utakata settings set currency GBP` and `utakata settings reset currency`. More in [settings.md](docs/settings.md).

## When something is not right

- **The window does not come.** `utakata show` in a terminal says why, and the log is `~/.local/state/utakata/utakata.log`.
- **It is open on another desktop.** There is one window for each login. Open it where you are and it comes over.
- **The folder with the notes is gone**, because a disk or a cloud drive is away: go on writing, it is saved when the folder is back. If Utakata ends before that, your unsaved text is in `~/.local/state/utakata/unsaved`, as plain Markdown files that only you can read. It goes into the notes at the next start with the folder there.
- **The disk is full.** Utakata says so, and what you write is only in the window until there is room. Make room before you close it.
- **No exchange rates.** They come from the European Central Bank through `watari rates`, once a day at most and only when a note has money in it. Utakata uses the network for nothing else.

## More

- [How it compares with Antinote](docs/compared.md), and what Antinote has that Utakata does not
- [Every setting](docs/settings.md), and how programs read and change them
- [How it is built](docs/built.md), and how to add a kind, a unit, a language, a command or a key

## Licence

Under the [GPL, version 3 or later](../LICENSE).
