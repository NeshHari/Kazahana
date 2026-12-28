# A command of your own

Put a program into `~/.config/utakata/commands` and make it executable: `shout.sh` becomes `::shout`. Any language will do.

```sh
#!/bin/sh
[ "$1" = --about ] && { echo "Says it louder"; exit; }
tr a-z A-Z
```

```
chmod +x ~/.config/utakata/commands/shout.sh
echo hello | utakata run shout
```

## What it is given

- On its stdin: what is selected in the note, or the whole note when nothing is.
- As arguments: the words after its name. `::shout twice` gives it `twice`.
- `UTAKATA_NOTE` is the id of the note, for `utakata add ... --to "$UTAKATA_NOTE"` and the like, and `UTAKATA_TITLE` its title.

It starts in your home folder.

## What it gives back

What it prints replaces the text it was given. Two first lines mean something else:

| First line | What happens with the rest |
| --- | --- |
| `::add` | it is written at the caret, and the text stays as it is |
| `::say` | it is shown for a moment at the foot of the window, and the note stays as it is |

If it prints nothing, nothing changes. If that text was changed while the command ran, the note stays as it is, and a message says so. Everything it does to the note is one step for Ctrl+Z.

## When it goes wrong

A command that ends with an error changes nothing, and the last line it wrote to stderr is shown. One that takes longer than ten seconds (`command_seconds` in the settings) is stopped, together with everything it started.

## When it runs

Only when you call it, with one exception: `utakata commands` runs it with `--about`, once for each version of the file, to get a description, which the window then shows too. A command without `--about` is fine, but it should then do no harm when it is started with an empty stdin.

If yours has the same name as a built-in one (`sort`, `today`...), yours is used.

## Texts for `::template`

`::template NAME` writes `~/.config/utakata/templates/NAME.md` into the note and fills in `{date}`, `{time}`, `{weekday}` and `{title}`. `meeting` and `week` are built in; a template of yours with the same name is used instead.

For a start, [`example`](../commands/example) numbers the lines.
