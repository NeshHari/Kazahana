# How it works

What runs, which process talks to which, where state is kept, and how to add something. How a widget
should look is in [WIDGETS.md](WIDGETS.md), how things move in [seseragi/MOTION.md](../seseragi/MOTION.md).

(M is Super, the Windows key or Cmd; S is Shift, C Ctrl and M1 Alt.)

```
                 keys                      windows                    wallpaper, bar, panels
                  │                           ▲                                  ▲
   ┌──────────────▼───────────────────────────┴───────┐   _DESK (JSON)   ┌───────┴────────────┐
   │ xmonad on Minato                                 ├─────────────────►│ the island         │
   │                                                  ├─ _ISLAND (words)►│ Quickshell, QML    │
   │                                                  │◄── a socket ─────┤ moved by Seseragi  │
   └──────────────────────────────────────────────────┘                  │                    │
   ┌────────────────────────┐   its own    ┌──────────┐   desk-, ui-     │                    │
   │ niri, or Hyprland      ├─────────────►│ watari   ├─────────────────►│                    │
   │ keys: "watari ui WORD" │◄─────────────┤ bridge   │◄── a socket ─────┤                    │
   └───────────▲────────────┘   socket     └──────────┘                  └──┬──────────▲──────┘
               │ starts, ends, moves the windows                 runs       │          │ qs ipc
          ┌────┴─────────────────────────────────────┐      watari weather, │          │
          │ watari run (the session): watari parts   │      watari monitor… ▼          │
          │ keeps each desktop's programs running    │         JSON, a line        scripts, tests
          └──────────────────────────────────────────┘
```

- **Minato** (`minato/`) is the compositor under xmonad. xmonad decides where the windows go and says so over River's
  protocols; Minato draws them and moves them with Seseragi's numbers. That is why River's names remain: the session's settings are
  `~/.config/river/init`, and `XDG_CURRENT_DESKTOP` is `river`. niri and Hyprland are compositors themselves.
- **The desktop** writes its screens, workspaces and windows for the island as one line of JSON, only when
  something changed: `publishDesk` in `MyIsland.hs` for xmonad, `watari/src/bridge.rs` for niri and Hyprland. The island
  (`Desk.qml`) does not know which of them it is talking to.
- **A key** writes a command into a file the island watches: `today`, `volume +1`. `Desk.key` reads it.
  The first word is a widget (`Stream.qml`), a panel (`Panels.qml`) or a `case` in `Desk.key`.
  Under xmonad, Minato holds back what is typed next until the island has the keyboard (`minato/src/holding.rs`). niri and
  Hyprland cannot do that: until then the first letters go to the window below.
- **The island** sends its requests over the desktop's socket, in xmonad's words (`_NET_ACTIVE_WINDOW 12 2`).
- **Suikin** (`suikin/`) computes every sound, for buttons as for alarms. The island writes a line for each to `watari sounds`, and
  Utakata has the same library built in for its timers. It talks to PipeWire itself, and only while something is heard.
- **Watari** switches desktops, changes the theme everywhere, and gives the island what QML cannot get itself, as
  JSON on standard output.
- **xmonad** can also ask the island something, through more files of the same kind. What scripts may ask of
  xmonad is in [COMMANDS.md](COMMANDS.md).
- **Scripts and checks** reach the island by `qs ipc -c island call island open weather` (`shell.qml`).

## Where things are

| What | Where | Kept |
| --- | --- | --- |
| `_DESK`, `_ISLAND` (the last eight words), `_CARRY` of xmonad | `$XDG_RUNTIME_DIR/xmonad/` | for the session |
| xmonad's socket | `$XDG_RUNTIME_DIR/xmonad-river-DISPLAY.sock` | for the session |
| the same for niri and Hyprland: `desk-`, `ui-`, `bridge-DISPLAY`; `watari.sock` | `$XDG_RUNTIME_DIR/watari/` | for the session |
| what the island remembers: to-dos, timers, accent, what is used and opened often, and as `beside` which side of the clock each drop has, read on arriving from another desktop | `~/.local/state/island.json`, only through `Memory.qml` | for good |
| how much memory and processor time is free, for everything that prepares something in advance | `$XDG_RUNTIME_DIR/watari/yutori`, written by Watari, read by `Yutori.qml` | for the session |
| your currency, shared by Utakata and the island; the island writes it only through `utakata settings` (`Money.qml`) | `~/.config/utakata/utakata.toml` | for good |
| theme, fonts, pointer, deep focus and less motion, shared by all three desktops | `~/.local/state/xw/` | for good |
| whether the screen is locked, and what the lock and the island tell each other | `$XDG_RUNTIME_DIR/island/` | for the session |
| the island's log, and the one before | `~/.local/state/island.log`, `.1` | until the next start, or until it has 4 MB: then it goes on empty and `.1` has its last part |
| each screen's last known scale, for the next desktop's first frame | `~/.local/state/watari/scales`, `~/.config/niri/screens.kdl`, written by Watari | until the next change |
| which programs start with each desktop | `~/.config/watari/parts` | yours |
| widgets and panels of your own, the order of the stream | `~/.config/island/own/` | yours |

## Your own, apart from the repo

Each of these is optional and read after ours. Updates never touch them. Where stow linked a whole
folder into your home, your file lies in the repo's folder; git ignores it.

| What | Where | How it takes effect |
| --- | --- | --- |
| keys, the same on every desktop | `~/.config/keys/own.toml`, with the fields of `keys/keys.toml` | `python3 keys/build --own` reports mistakes and which keys it replaced. niri has them at once, xmonad and Hyprland after M-q |
| what Caps Lock does: Hyper with Caps Lock or Escape on a tap, or as it always was | M-M1-, under "Hyper key", or `~/.config/keys/hyper` with the lines `hyper off` and `tap escape` | at once from the settings; `watari hyper now` after a change by hand |
| the keyboard's layout, for the login and every desktop | `sudo localectl set-x11-keymap de`; for one desktop alone: `keyboard layout de` in `~/.config/minato/input`, or that desktop's own file below | `localectl` at the next login, the other two at once. [How our keys behave on other layouts](#the-keyboards-layout) |
| the shell: abbreviations, functions | `~/.config/fish/own.fish` | the next terminal |
| which screen goes where | `~/.config/kanshi/own`, with kanshi's profiles; read instead of ours, which has none | the next start of a desktop |
| the terminal | `~/.config/ghostty/own` | Ctrl+Shift+, |
| niri | `~/.config/niri/own.kdl` | at once. If it has a mistake, a running niri keeps its old settings, and Watari starts niri without this file |
| Hyprland, in Lua | `~/.config/hypr/own.lua` | M-q |
| programs that start with every desktop | `~/.config/watari/parts`: `name = command`; an empty command removes one of ours ([more](WINDOWS.md#more-than-one-desktop)) | the next start of a desktop |
| what you do without: a desktop, a widget or a program | M-M1-, under "What is here", `watari without NAME`, or `~/.config/watari/without`, one name on each line ([more](ISLAND.md#what-is-here)) | at once |
| programs whose copies the clipboard never keeps | `~/.config/watari/never-kept`, one on each line, or `watari clipboard never APP` | the next copy |
| the scale of a screen | M-M1-, under "Size of everything", or `~/.config/watari/screens` | at once from the settings; `watari screens fit` after a change by hand |

```toml
[[key]]
keys = "M-M1-n"
does = "Notes"
run = "ghostty -e nvim ~/notes.md"
```

A mistake in any of them is reported, and the desktop goes on. xmonad's rules and layouts have no such file: they are Haskell and are
compiled with the config, so you add [a module and two lines](#add-something-to-xmonad) there.

## The keyboard's layout

`watari keyboard` shows the layout and where it was found. `watari/src/keyboard.rs` reads what `localectl` reads: `XKBLAYOUT`
in `/etc/vconsole.conf`, then `/etc/X11/xorg.conf.d/00-keyboard.conf`, then the console's `KEYMAP`, which is all that archinstall
writes. Watari passes it to the login screen and the desktops as `XKB_DEFAULT_LAYOUT` and the variables that go with it. If those are
already set, for example in `/etc/environment`, they stay as they are.

**Our keys follow what is printed on a key; only digits follow its position.** 1 to 9 and 0 are always the row above the
letters, also on French, Belgian and Czech keyboards, where that row gives digits only with Shift. Where a key of that row also
carries a sign we bind, the digit wins: on a French keyboard M-4 is the key with `'`, so M-' does not exist there. M-C-- does,
on the key 6, because nothing is bound to M-C-6.

| Key | With Super |
| --- | --- |
| letters, arrows, Return, Tab, Space, media keys | as printed, on every layout with Latin letters: on a German keyboard M-z is where Z is |
| the keys 1 to 9 and 0 | the same position on every layout |
| `/` `;` `'` `=` `` ` `` and other signs, where they need no Shift | as printed, also `'` and `` ` `` where they are dead keys (`us` with the variant `intl`) |
| the same signs, where they need Shift (on a German keyboard `/` is Shift+7) | does not work on niri and Hyprland, where M-S-7 sends the window to workspace 7. Choose another key in `~/.config/keys/own.toml` |
| a layout without Latin letters | put a Latin one first, `us,ru`. niri and Hyprland use the first for keys. On xmonad, keys with letters do nothing while the second is active |

How each desktop does it:

- **Hyprland** binds key codes: `keys/build` writes `code:10` to `code:19` for the digits.
- **niri** knows a key only by its keysym, so Watari writes `~/.config/niri/digits.kdl` before niri starts: the same bindings with the
  signs the first layout has on that row. niri therefore follows a new layout only after it is started again. A layout set only in a
  desktop's own file is not seen here; use `localectl`.
- **Minato** picks the binding that fits a key best (`fits` in `minato/src/river/bindings.rs`). It also accepts a sign typed with
  Shift, if nothing is bound to that key with Shift.

The keypad's digits are other keys. `minato/check layouts` presses the digits on American, German, French, Belgian and Czech keyboards,
`tests/check/w-hypr` and `tests/check/away niri` some of the French ones on Hyprland and niri.

## Hyper

Caps Lock held is Ctrl, Super, Alt and Shift together, on every desktop. Its few keys go to what the desktop has already, with the
letters they have elsewhere: `H-` in [keys/keys.toml](../keys/keys.toml), and in your own `own.toml` too. A keyboard that sends those
four by itself, by QMK or Karabiner, works as well. Held alone for half a second, the island shows the letters.

The keymap does the holding, so nothing of ours reads the keyboard for it: `watari/src/hyper.rs` writes an XKB option of our own,
`kazahana:hyper`, into `~/.config/xkb`, with rules that include the system's or yours and leave every other option as it is.

| Caps Lock | xmonad | niri | Hyprland |
| --- | --- | --- | --- |
| held, with a letter | yes | yes | yes |
| held alone: the letters | yes | no, it can bind no key that is only held; M-S-/ lists them | yes |
| tapped: caps lock on | yes | no, Shift and Caps Lock turn it on | no, Shift and Caps Lock turn it on |
| tapped: caps lock off again | yes | yes | yes |
| tapped: Escape, if you choose that | yes | no | yes |

A keymap cannot tell a tap from a hold before the key comes up. Minato does the tap itself (`minato/src/hyper.rs`), and Hyprland tells
its config of every key (`hypr/.config/hypr/hyper.lua`).

**What you have set stays.** With `caps:escape`, `ctrl:nocaps` or keyd on that key there is no Hyper, and `watari hyper`, the settings
and `watari doctor` say why. The setup's step `keys` is such a case: it makes Caps Lock Ctrl. An `xkb` section in niri's `own.kdl`
replaces ours; to have both, add `rules "kazahana"` and the option `kazahana:hyper` to it.

`minato/check hyper` and `tests/check/w-hyper` press the key.

## By hand, and generated

Change the left, run the middle. `tests/check/run contracts` notices if you forgot one of the first four. It does not check the
other shaders or the pictures.

| By hand | Run | It writes |
| --- | --- | --- |
| `keys/keys.toml` | `python3 keys/build` | the keys of xmonad, niri and Hyprland, the island's list, `keys/KEYS.md` |
| `themes/*.toml` | `python3 themes/build` | every program's colours, `themes/THEMES.md` |
| `seseragi/` | `node seseragi/build` | the island's copy `island/seseragi/`, the motion of the windows on every desktop |
| `seseragi/shaders/*.frag` | `seseragi/shaders/build.sh` | the `.qsb` beside each |
| the living wallpapers' shaders | `wallpapers/draw` | the still pictures |

## Where the code is

Every Rust file says in its first line what it holds. This lists them:

    git ls-files watari/src | xargs grep -m1 '^//!'

| Folder | What it is | Begin with |
| --- | --- | --- |
| `minato/src/` | the compositor. `river/` is what xmonad may ask of it, `scene/` puts a frame together, `drm/` shows it on a graphics card, `input/` is for the checks | `main.rs`, then `river.rs` |
| `minato/hardware/` | a graphics card made of software, for the checks | `src/lib.rs` |
| `watari/src/` | one file, or a folder of the same name with its parts, for each `watari` command. `session/` is the crossing from desktop to desktop, `wm/` what each desktop is asked, `put/` how windows are put back, `keep/` the terminals that go on, `update/` new versions, which `watari/release` signs | `main.rs`, with the table of all commands, then `session.rs` |
| `suikin/src/` | the sounds: `score.rs` has the notes, `voice.rs` the drop, `mixer.rs` makes sound of both | `lib.rs` |
| `utakata/` | the scratchpad and what it can work out | [its README](../utakata/README.md) |
| `rokoku/src/` | the clock: `run.rs` counts, `face.rs` moves and paints the figures, `window.rs` shows them, `stay.rs` outlives a change of desktop | `lib.rs` |
| `xmonad/.config/xmonad/` | xmonad's config, in Haskell: `xmonad.hs`, and a module for each thing in `lib/Custom/` | `xmonad.hs` |
| `quickshell/.config/quickshell/island/` | the island, in QML and JavaScript | [the next section](#the-islands-files) |
| `seseragi/` | how everything moves: the numbers, the springs and the shaders | [MOTION.md](../seseragi/MOTION.md) |
| `keys/`, `themes/` | the keys and the colours of everything, each written once | `keys.toml`, `themes/*.toml` |
| `setup.sh`, `setup/` | the installer: most steps are in the files of their names or in `programs.sh`, `quickshell` in `packages.sh`, `dotfiles`, `demo` and `rex` in `home.sh`, `vmware` in `login.sh`; `work.sh` runs them, `parts.toml` says what one can do without | the head of `setup.sh` |
| `tests/check/`, `minato/checks/`, `tests/dev/` | the checks, Minato's own, and tools for whoever works on this | `tests/check/run` |

Most of the other folders are the settings of the program they are named after; `stow-packages` lists those that are linked into your home.
Rust is laid out as `rustfmt.toml` says, and each `Cargo.toml` names the findings of clippy that do not count. `tests/check/style` looks at
both, and `tests/check/style mend` lays the files out. `tests/check/run contracts` finds a line of QML or JavaScript that is longer than 200
columns, and a shell script inside them that no shell can read.

## The island's files

`shell.qml` starts it. `Bar.qml` is the bar and the island's shape, `StreamView.qml` the widgets in it,
`Theme.qml` every colour and size (`Look.qml` works them out from a theme's file), `Desk.qml` the desktop, `Memory.qml` what is remembered. Files with
`pragma Singleton` hold data and are used by name from anywhere (`Music.title`); they draw nothing.

While Watari runs there is a `qmldir` in every folder of them, which git ignores: it lets Qt keep the files compiled, and names them all
(`watari/src/compiled.rs`). A new file is added by itself. If you copy the island to try something, delete them in the copy, or it loads your own files.

| Folder | What is in it |
| --- | --- |
| `stream/` | the widgets; their larger pieces are in `today/`, `control/`, `notices/` and `shelf/` |
| `panels/` | the panels |
| `picker/` | the lists of the launcher, the clipboard and the emoji |
| `parts/` | what widgets and panels are made of |
| `bar/` | what stands in the bar |
| `door/` | the scene of the lock and the login. `lock.qml` and `greeter.qml` ask for the password, `parts/Door.qml` draws it, `Opening.qml` is the island's side of unlocking, `Greeting.qml` saves what the login screen shows |
| `shabon/` | the wallpaper chooser |
| `shot/` | the screenshot editor |
| `themes/` | the colours, written by `themes/build` |
| `seseragi/` | the copy of the repo's `seseragi/`: motion and effects |

# How do I …

After any of these run `tests/check/run contracts`; it takes a few seconds.

## add a widget

    tests/dev/new widget tides --title Tides --symbol waves --about "High and low water"
    tests/check/run w-tides stream

The new widget is in the stream, the launcher and the key list, and has a key and a check that passes. Now write
`stream/Tides.qml` and test it in `tests/check/w-tides`; the check reads the widget's state from `says: ({ … })`.
`tests/check/snap "dark light" tides` takes pictures while you work, `tests/dev/new remove widget tides` removes it.

With `--own` it is made for you alone, [outside the repo](WIDGETS.md#one-of-your-own-outside-the-repo).

## add a panel

    tests/dev/new panel radio --title Radio --symbol radio --about "Stations near you"
    tests/check/run w-radio

A panel opens alone, a widget is one page of the stream; when in doubt, make a widget. The panel's line in
`Panels.qml` is all the island needs; the top of that file explains the fields.

## add a key

    tests/dev/new key M-M1-y tasks                               opens something in the island
    tests/dev/new key M-M1-y --run "watari theme toggle" --about "Dark or light"      runs a command
    tests/check/run contracts keys

Or by hand in `keys/keys.toml`: `island = "…"` or `run = "…"` for every desktop, or one line per desktop
where they differ. The top of the file explains the fields. Then run `python3 keys/build`; xmonad needs M-q.

## add a theme

1. A theme is a pair: `themes/NAME.toml` for the night and `themes/NAME-light.toml` for the day. Start from copies of
   `dark.toml` and `light.toml`. Each names the other in `pair`.
   `accents`, under `[roles]`, are those of the twelve in `ACCENTS` (`themes/build`) that the palette has, in that order and the same in both files; they can be fewer. `[companions]` needs
   one for each. `[names]` says what the palette calls them, as in `pink = "Rose"`; without it an accent has our name. For an accent the theme lacks, `themes/build` picks the nearest in hue.
2. Add both names to `ORDER` in `themes/build` and to `ALL` in `watari/src/theme.rs`, the dark one first.
3. Make `wallpapers/wallpapers/NAME/` and `NAME-light/`, each with at least `nagisa.png`, or the picture that `wallpaper` names. `wallpapers/draw` has the list of what it draws, and
   `FOLDERS` in the island's `door/place.mjs` says which scene and colours a folder has. Without pictures of your own, share another theme's:
   `walls = "dark"` and, in the light file, `walls = "light"`.
4. Run `python3 themes/build`. It stops at a colour with too little contrast and says where.
5. `tests/check/run contracts themes wallpapers watari`, and look: `tests/check/snap "NAME NAME-light" today bar`.

## add an accent

1. Add its name at the end of `ACCENTS` in `themes/build` and of `NAMES` in `watari/src/accent.rs`, and raise that array's length.
2. In each pair of themes that has such a colour add it at the end of two lists: `accents`, where it must be one of the theme's `colours`, and
   `companions`, the accent it is paired with.
3. Run `python3 themes/build`, which says if a list is too short, then `tests/check/run contracts themes watari`. Themes without it wear their nearest.

To change an accent, change only its colour in the themes.

## add a command to Watari

    tests/dev/new command tides --about "When the water is high"
    tests/check/run watari

This makes `watari/src/tides.rs` with a test, and its line in the table in `main.rs`. A command for the island prints JSON; a `Process` in a
singleton runs it and keeps the last answer. A new crate needs its reason written beside it in `Cargo.toml`.

## add an effect

1. Write `seseragi/effects/Halo.qml`. A `Spring` moves it, it is hidden once it is over (`visible: level.value > 0`), and it does nothing
   when `Water.reduced`. The other rules are at the end of `seseragi/effects/README.md`. A new kind of motion goes in `seseragi/` instead.
2. If it needs a shader: `seseragi/effects/shaders/halo.frag`, then `seseragi/shaders/build.sh`. Beside `fragmentShader:` the file names a
   `vertexShader:` too, `../shaders/plain.vert.qsb` if it has nothing to do. Qt's own is of another version of GLSL, and OpenGL ES does not
   have to join the two: the effect is then missing without a word.
3. Add a line to the `qmldir` beside it, then run `node seseragi/build`.
4. Use it after `import qs.seseragi.effects`. Then `tests/check/run contracts motion w-effects w-es`; the last one draws
   everything with OpenGL ES.

## change the fluid on the terminal's cursor

It is `ghostty/.config/ghostty/shaders/fluid.glsl`, with its settings as `#define`s at the top. After a change run `watari typing on`,
and every open terminal has it. Ghostty reloads a shader only when its path changes, so Watari writes a copy to
`~/.local/state/xw/typing`, named after its content. In that copy it sets `#define STRENGTH` (`watari/src/typing.rs` has the values for
quiet, clear and strong). Shader errors appear only in Ghostty's log: run `ghostty --gtk-single-instance=false` from a terminal.
Then `tests/check/run w-typing`, and `tests/check/w-typing quiet` and `strong`.

The island remembers the choice (`Typing.qml`; `water` and `fluid` in `island.json`) and turns the effect off on battery and with less motion.

## change the little sounds, or make one be heard

`Sounds.play("press", item)` works from anywhere; with an item it comes a little from the side where that is. The kinds are in `sounds.mjs`,
which also lets things that happen at once make only one sound. `Press`, `Switch`, panels, notices and the `Honey` highlight already
make their own, so a widget rarely has to. The sounds themselves are computed as they are heard by Suikin, in `suikin/`, which also
chooses the note of each step through a list and leaves some out when many come. [Its README](../suikin/README.md) says how to change them, add one or
write them into a file to listen to. Then `cargo test` there, and `tests/check/run contracts w-sounds`.

## add a layout to xmonad

1. Add it to `choice` in `MyLayouts.hs`: `||| renamed [Replace "Dishes"] (Dishes 1 (1 / 6))`, and its import.
   Gaps, tabs in a tile, mouse resizing and the room for the bar are already applied to every layout there.
2. If it should be resizable and turn on a tall screen as the others do, write it as a `Kind` in `MyTiles.hs` with its `plan`.
3. Add `case "Dishes":` to `parts/Shape.qml`, the small drawing of it in the bar: tiles as `[x, y, width, height]`. Without that the bar draws the windows side by side.
4. Run `tests/check/run contracts room w-layouts`. M-Space goes round the first three in `choice`. The picker (M-M1-Space) shows it after ours by itself,
   drawn from the tiles xmonad sends.

## add something to xmonad

Write one module with one `Part`, import it in `xmonad.hs` and add it to the list `parts` there. [XMONAD.md](XMONAD.md) has an example
and says what a part can do.

## add a check

    tests/dev/new check tides
    tests/check/run w-tides

`tests/check/run` finds every `tests/check/w-*` itself; the second line of each says what it checks. The helper functions are
explained in `common.sh`. Press the real keys and check the result, not only that something opened.
A rule for all files belongs in `tests/check/contracts`: a function, and its name in `RULES`.

## run the checks

`tests/check/run contracts keys palette` runs those three, without names it runs all, and `JOBS=2` runs two at a time. At the
end it lists the slowest. `tests/check/desk` starts a desktop to try things on (its first lines say how).
All of these run on Minato without a screen, built from this repo (`tests/check/build-minato`). `minato/check` tests Minato
itself, and `minato/try` starts xmonad on it with nothing else.
