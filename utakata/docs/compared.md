# Utakata and Antinote

[Antinote](https://antinote.io) is a scratchpad for the Mac, and the reason Utakata exists: it showed how good a scratchpad can feel. It does not run on Linux, and its makers say that is not planned. None of its code, text, icons or pictures is in here. What this page says about it comes from its own site, read on 22 December 2026.

## What is better here

| | Antinote | Utakata |
| --- | --- | --- |
| Where notes are | in a database of its own | plain Markdown files in a folder; any editor, git or Syncthing may change them |
| Two machines write the same line | conflict marks in the note | both lines stay, and the note as it was is kept |
| Earlier versions of a note | | kept for months, fewer the older they are; going back can be undone |
| A conversion in the middle of a sum | not possible (`10 ft to m + 5 m`) | anywhere |
| A result with a name | loses its unit | keeps it: `rent: 900 EUR`, `rent * 12` is money |
| Fractions in a sum | do not work | exact: `1/3 + 1/6` is `0.5` |
| Code | without colours | syntax highlighting |
| Long notes | get slow | made for 100,000 lines |
| From a terminal | | notes and sums, over ssh too, with `--json` |
| A command of your own | written for its own interface | any program: text in, text out |
| Where it runs | macOS | Wayland: xmonad on Minato, niri, Hyprland |

## What Antinote has and Utakata does not

- **It is finished and used by many people.** Utakata is new. It has many tests, but not years of use.
- **A sync service.** Antinote syncs through iCloud by itself. Utakata leaves it to what you have: Syncthing, git, any shared folder.
- **PDF.** Utakata writes an HTML page that a browser can print to PDF; it does not write a PDF itself.
- **The Mac**, and with it the system's own services, Shortcuts and dictation.
- **A choice of themes.** Utakata takes the colours of this desktop and has none of its own.
- **Reading the words in a picture in many languages.** Utakata reads English only.

## What both do

A key brings it up from anywhere, over other windows. You move through a row of notes, and empty ones disappear by themselves. A word on the first line makes a list, a sum or a timer. Both have boxes to tick, light Markdown, comments with `//`, nine fixed slots, a bin, search, plain pasting, collecting what you copy, timers with rounds, and `::commands`.
