# The island's widgets

The widgets lie side by side in the island, as one stream (`Stream.qml` lists them, `StreamView.qml`
moves it). Two spring values move everything: `flow`, the position along the widgets, and `along`, the position
in the row of symbols. Keys, wheel, swipe, drag and click only set their targets, so any movement can be
interrupted or reversed halfway. No widget has its own opening or closing animation.

| To | Do |
| --- | --- |
| Go to the next or previous widget | `Tab`, `Shift Tab`, two fingers sideways, or drag |
| Go to any | its symbol in the row, its own key, the launcher, or `qs ipc -c island call island open NAME` |
| Back out | `Escape`: first leaves a field or a question, then closes the island |

## Making one

    tests/dev/new widget tides --title Tides --symbol waves --about "High and low water"

This makes the file in `stream/`, its line in `Stream.qml`, a free key in `keys/keys.toml`, and a passing check,
`tests/check/w-tides`. A panel opens alone instead of in the stream: `tests/dev/new panel`, one line in
`Panels.qml`. How to add anything else is in [ARCHITECTURE.md](ARCHITECTURE.md).

```qml
Widget {
    insideWidth: 640; insideHeight: 380
    keys: [["Space", "Play"], ["← →", "Seek"]]
    Keys.onSpacePressed: Music.toggle()
    Card { width: 315; title: "Now"; symbol: "music_note"; tone: Theme.accent }
    Card { x: 325; width: 315; wave: 1; title: "Next" }
}
```

- **The parts** are in `parts/`: `Widget`, `Card`, `Title`, `Figure`, `Label`, `Symbol`, `Button`, `Press`, `Honey`, `Inked`, `Lies`, `Danger`,
  `Field`, `Slide`, `Meter`, `Ring`, `Curve`, `Cover`, `Clip`, `Photo`, `Hairline`, `Nothing`, `Notches`, `KeyCap`, `Hints`, `Resting`, and others that are needed less often. The top of each file says what it is for. `Switch` is in `control/`.
- **Time and what is done** are water in a round glass: `Ring { water: "clock" }` for a timer, `"tide"` for a stretch of work, `"pool"` for things done. Other shares, such as humidity, are a plain `Ring`.
- **A bar that changes while you look at it**, such as a volume or a download, is a liquid: `Meter { stuff: "water" }`. `seseragi/effects/Kasa.qml` lists the others. Without `stuff` it is a plain bar. A `Slide` takes `stuff` too,
  and with `hero: true` it runs from the accent to its companion.
- **Sizes** come from `Theme.type` (note 11, small 12, body 13, lead 15, head 16, title 22, figure 30, large 44,
  hero 68; the first four grow with the user's text size), spacing from `Theme.room`, corners from `Theme.round`. No sizes of your own.
- **Three kinds of text**: `Figure` for the one number that matters, `Title` for names, in the theme's display
  face, and `Label` for the rest. A widget has one large thing, so that the eye knows where to start.
- **Sharp on every screen**: put a picture in a `Photo` inside a `Clip`, and draw a one-pixel line with `Hairline`. Both take the
  pixel density from `Dots`. An item that scales its content while at rest declares it: `readonly property real drawnAt`.
- **Slow machines**: give work that can be done early to `Yutori.later(() => …)`, which runs it while nothing moves. Put a
  shader that first appears in a movement into an `Ahead`, which draws it once beforehand if there is memory for it. Decoration
  that needs a full offscreen pass every frame checks `Yutori.level`.
- **Selection** is a soft fill of the accent (`Theme.picked`) without an outline. Only these have an outline instead of the
  fill: a **picture**, which would hide the fill (a theme, a workspace, a file on the shelf); a **whole card with controls
  inside** while it has the keyboard focus, thin and at half strength (Connections, Sound); a **text field** (`Field`, or `Rim`).
  An outline round a day or a time means "now", not "selected". The one main item of a view is filled and shines (`Hero`). What
  cannot be selected has none of these.
- **Colour**: the accent is for the selection and the main action. Use `Theme.hue("sky")` for light and shapes,
  `Theme.write("sky")` for text. Never a literal colour: theme and accent can change while the widget is open.
- **Size**: 560 to 760 wide and 330 to 480 high inside, so that it fits a 1280x800 screen.
- **Complete from the first frame.** Data comes from a singleton that exists before the widget, never from a
  process the widget waits for. While new data is on its way the old stays on the screen, and nothing changes size
  when it arrives.
- **Made early.** Shortly after the start all widgets are created one after another, and they stay, so
  that no swipe has to create one. `Component.onCompleted` may have run hours before the widget is opened: put what must be fresh
  into `onBegins`, or into `onLiveChanged: if (live) …` for every visit. After the island closes, the widgets that were seen are created again.
- **Or made on opening.** With little memory free, on battery or during a film, not every widget is created early (Yutori): what is opened often is, and
  while one is open the ones on either side of it. You
  do not have to handle that, but rely on neither: the widget must be complete from the first frame in both cases, and slow work
  belongs behind `live`, not in `Component.onCompleted`.
- **Slow first-time work of your own** can be done early: `Yutori.later(() => …, "tides")`, with your widget's name.
  It runs while nothing moves and no panel is open, if there is room for it, one piece at a time, so give it several small pieces
  rather than a large one. It may never run, and the widget must work without it. For shaders, which are compiled when they are
  first drawn, use `Ahead { name: "tides"; Glass { … } }` and draw them small. `Yutori.may("tides")` tells whether there is room now.
- **How often a widget is opened** is remembered by name, on this computer only, so that the ones you use most come first.
- **`live`** is true while the widget is visible or about to be. Processes and timers
  run only then. At rest nothing is drawn: no endless animation, and a clock moves once a second at most.
- **`onFreshens`** is called while the widget is still out of sight and somebody may soon get to it. Ask once for the data there
  (`onFreshens: Tides.look()`), so that it is new on arrival. The stream asks the neighbours first and only while nothing moves;
  Yutori decides how far ahead and how often, and with little room to spare it may not happen at all.
- **Motion** is a `Spring` from `seseragi`, never a `NumberAnimation` or a `Behavior`. `Card.wave` lets a card come
  in a little after the one before. While the stream moves, nothing inside a `Widget` moves sideways by itself.
- **Buttons side by side share one highlight**, which flows from one to the next: put a `Honey` before them and
  `honey: thatOne` in each `Press` or `Button`. If one of them is selected, add a second `Honey` and `choice: theOther`;
  it then looks after the plate, the glow and the text colour. In a list use `Honey { under: list.currentItem; colour:
  Theme.picked }`, so that keys move it as the pointer does. If the rows are created again when data arrives, each row
  claims it with `Lies { of: thatOne; on: … }`. Use one `Honey` for each visual group, never one across cards.
  Over a long distance, such as from the last row to the first, it fades out and in again (`leap`). Put your own text on
  an accent plate into `Inked`, or it cannot be read while the plate passes. A `Press` with `full: true` has its own
  colour, as `primary` and `armed` do; it lies above the highlight and does not share it.
- **Sound** comes by itself with `Press`, `Switch`, `Slide` and `Honey`. `Sounds.play("no")` is for what cannot be done. No sound for
  typing, hovering or what happens by itself.
- **Keys**: `Tab`, `Shift Tab` and `Escape` belong to the stream. A `Field` takes `Escape` first and calls
  `leave()`. If one of these keys does something else in your widget, say so in `keys` and the row of hints shows that.
  Everything the mouse can do has a key, shown in that row. Arrows and `h j k l` select, `Enter` acts.
- **What cannot be undone takes a second press.** The first arms the button (`Button.armed`), and its text then says
  what will happen, beginning with "Again to": "Again to delete", never "Delete it?". An armed button is red with stripes and has the
  symbol `warning` (`Danger`). The stripes are there because a red accent paints the main action red too. In a row of your own
  put a `Danger` underneath, set `warns` on a `Press`, and use `Theme.base` for the text. The widget has to disarm it after three
  seconds, with its own `Timer`. A running recording is not dangerous: that is `Button.runs`.
- **Empty states**: `Nothing` with a symbol, what is missing, and which key to press.
- **Missing hardware** is mentioned once, in the words of `names.mjs`: `say.absent` under its name, or `lacks("Wi-Fi")` in
  a `Nothing` that is `absent`, with its symbol crossed out. It gets no chevron, switch, key hint or focus ring, and the
  arrow keys skip it.
- **Plain words**: "Turn on Wi-Fi", not "Enable WLAN interface". Name a program only where that helps.
- **The network** only where the widget cannot work without it, listed in [PRIVACY.md](PRIVACY.md), and nothing personal in what
  is sent.
- **`says`** is the state its check can read: `says: ({ chosen: list.at, rows: list.count })`, in the check
  `says "s['rows'] == 3"`. The other helpers for checks are in `tests/check/common.sh`.

## One of your own, outside the repo

    tests/dev/new widget tides --own --title Tides --symbol waves --about "High and low water"
    qs ipc -c island call island again

It lies in `~/.config/island/own/tides/`, which updates leave alone, and works like the others: it is in the
stream and the launcher, and its name works everywhere (`qs ipc -c island call island open tides`, or a key
with `tides`). `panel` instead of `widget` makes a panel. The second command restarts the island, because it reads
that folder only at its start; "Start the island again" in the launcher does the same. To remove the widget
delete its folder, or run `tests/dev/new remove widget tides --own` if you have not changed it.

**A widget is a program with all your rights.** Read what you take from others before you put it there. The
island downloads no widgets.

- `about.json` has `kind` (`widget` or `panel`), `title`, `symbol` and `about`; for a widget `after`, the name of the
  built-in widget it follows (without it, it comes before the last); for a panel `wide` and `again`, as in `Panels.qml`.
- `Tides.qml`, the folder's name with a capital, is a `Widget { … }`, or for a panel an `Item` with `implicitWidth`,
  `implicitHeight` and `wants`. It can use other QML files in the same folder by their names.
- Names have only small letters. If the island already uses a name, yours is ignored.
- A widget that does not load is left out, and a notice says why. `watari doctor` says so too.

**The stable interface** is this. `qs.parts`: the parts named
above, with the properties described at their top. `qs`: `Theme` (`type`, `room`, `round`, `accent`, `text`, `soft`,
`base`, `mark`, `picked`, `hue()`, `write()`, `alpha()`), `Desk.close()`, `Desk.open(name)`, `Desk.run([…])`, `Memory.data`
and `Memory.put(key, value)` with a key that begins with your widget's name, `Watched`. `qs.seseragi`: `Spring` with `to`, `feel` and
`value`, and `Water.flow`, `calm`, `drop`, `still` and `snap`. Of a `Widget`: `insideWidth`, `insideHeight`, `keys`,
`live`, `drift`, `says`, `wants`. You can use everything else too (`Music`, `WeatherState`), but it may be renamed one day.

`~/.config/island/own/stream.json` sets your own order: `{ "order": ["today", "music"], "hide": ["convert"] }`.
Those in `order` come first, then the rest as they were. A hidden widget is shown nowhere, and its key does nothing.
To do without one of ours altogether, so that nothing is loaded for it either, [leave it out](ISLAND.md#what-is-here).

## A tool for the screenshot editor

A tool is one file in `shot/kit/` and one line in `shot/Kit.qml`. Its button, key, label, undo and saving follow from that line;
the fields are explained above the list.

- **A tool that leaves a mark** is a `Mark { … }` that draws `mark`, an immutable value with `x y w h turn style ink size text`.
  Its colours are `colour` and `written` (text on `colour`), its thickness `thick`. Override only what differs in yours:
  `drawn(from, to, even)` for the first drag, `grips` and `pull(name, to, even)`, `hits(p)`, `moved(by)`, `turns`, `snaps`.
  They return the changed fields of the mark, which are applied as one undo step. `Ruler.qml` is a short example.
- **A tool that takes the pointer itself** (`by: "hand"`) is an `Item` with `draw`, with `hover press move release`, which get a point, and `key(event)`. `Ink.qml` is one.
- A tool that shows the picture again, enlarged or tinted, takes it from `sheet.base` or `sheet.seen`, **never from the photo**: only in those are the
  hidden parts already gone. For the same reason take measurements in the picture from `sheet.lines`.
- Nothing may move by itself: at rest the editor draws no frame. Put calculations into `shot/marks.mjs`, with a test.

`tests/check/w-shot-edit` draws with all tools and reads the saved file; `tests/check/w-shot-edit fifty` measures the cost of a step. After changing a
shader run `shot/shaders/build.sh`.

## Rules and checks

`tests/check/run contracts` finds most breaches of these rules in seconds, without a desktop. The permitted exceptions are listed
at the top of `tests/check/contracts`, each with its reason.

A line has at most 200 columns, unless a text in it is longer. A shell script inside QML is read by a shell as part of the check, because a
line break in the wrong place ends it without a message. A `ShaderEffect` has a `vertexShader:` beside its `fragmentShader:`
([why](../seseragi/README.md#using-and-changing-it)); `tests/check/run w-es` draws every widget, panel and wallpaper and the lock with OpenGL ES.

Read a file that can change with `Watched { path: … }`, never a bare `FileView`, which misses a change that
comes while it is still reading.

QML's own traps: no property called `left`, `top`, `data` or `onSomething`; a singleton and a file in the same
folder must not share a name; an item in a `Repeater` needs `required property`. A widget with its own
folder imports it as `import "../today"`, and that folder needs a `qmldir` listing its files. Qt's JavaScript is older
than Node's, so a test can pass where the island fails: `tests/check/contracts engine` lists what is missing. An `id`
hides a property of the same name beside it, and `contracts twice` finds it.

## Looking at it

`tests/check/snap "dark light" NAME "NAME:-k Down"` takes pictures, a second or two each, and lists every QML
warning. `EMPTY=1` shows the widget without data. `tests/check/stream` goes through all widgets by Tab and by key,
reverses halfway and drags, and fails if anything jumps or the middle is ever empty.

`tests/check/w-door-scene film` takes nine stills each of three movements of the bird on the lock: `waking`, `wrong` and `flying`.
Put `FILM="again still typing checking tiring"` in front of it for the others.
`LOOK="dark light" tests/check/w-bar` takes pictures of every state of the bar, one sheet for each theme and side;
`ISLAND_TRIAL=1` and `qs ipc -c island call activities set JSON` give the bar made-up values.
