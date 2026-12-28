# Every setting

The settings are in `~/.config/utakata/utakata.toml`. Utakata writes that file with all of them when it first starts. Ctrl+comma in the window shows the same ones, each with an example. A setting that is not in the file has the default below.

| Name | Values | Default |
| --- | --- | --- |
| `sums.currency` | three letters, as in `"GBP"`, or `"none"` | `"none"`, but a new file gets the currency of your system's region |
| `sums.currency_sign` | `true` for £12.50, `false` for 12.50 GBP | `false` |
| `sums.numbers` | `"12 345.67"`, `"12,345.67"`, `"12.345,67"`, `"12 345,67"`, `"12'345.67"` | `"12 345.67"` |
| `sums.decimals` | 0 to 8, or `"auto"` | `"auto"` |
| `sums.units` | `"metric"`, `"imperial"` | `"metric"` |
| `dates.order` | `"day"`, `"month"`, `"year"` | `"day"` |
| `dates.clock` | `"24"`, `"12"` | `"24"` |
| `notes.start` | `"empty"`, `"math"`, `"list"`, `"date"` | `"empty"` |
| `notes.goes_days` | days until an untouched note goes into the bin, 0 is never | 0 |
| `notes.bin_days` | days a note stays in the bin | 30 |
| `notes.folder` | a folder | `"~/.local/share/utakata/notes"` |
| `window.fresh_minutes` | minutes away after which it opens with a new note, 0 is never | 0 |
| `window.size` | 9 to 40, or `"ghostty"` | 16 |
| `window.font` | `"desktop"`, `"ghostty"`, or the name of a font | `"desktop"` |
| `window.keys` | `"usual"`, `"vim"` | `"usual"` |
| `window.ticked_to_end` | `true`, `false` | `false` |
| `around.bell` | `true`, `false` | `true` |
| `around.collect_minutes` | minutes without a copy after which collecting ends | 10 |
| `around.command_seconds` | seconds after which a `::command` is stopped | 10 |

Under `[kinds]` you can add words of your own that start a kind of note, as in `shopping = "list"`.

## What the currency does

With `currency = "GBP"`:

- `10 EUR + 5 USD =` comes out in pounds, whichever stands first, unless you end it with `in EUR` or the like.
- `100 USD =` is converted to pounds, and so is `100 USD` in a `math` note or after `utakata sum`.
- `$` is a US dollar. With `"CAD"`, `"AUD"` or another currency that is called a dollar, it is that one.

The rates are those of the European Central Bank. If it has none for a currency, the answer says so.

With `"none"` a sum comes out in the currency that stands first.

## In a terminal, and for programs

```
utakata settings                    all of them, with their values and choices
utakata settings get currency
utakata settings set currency GBP
utakata settings reset currency     back to the default
utakata settings open               the page in the window
```

`--json` gives the same as data. Each setting has `name`, `part`, `title`, `about`, `kind` (`choice`, `number`, `yes` or `text`), `value`, `default`, `set` (whether it is in the file), `example`, and `choices`, each with `value`, `shows` and `example`; a number also has `least`, `most` and `unit`. Beside them are `file`, `parts` with the headings, and `wrong` with the lines that are not valid. If you set a name or value that is not allowed, one line says why, and the file stays as it was.

The short name (`currency`) works as well as the full one (`sums.currency`). While Utakata runs, it applies every change at once, also one made in an editor.
