# Watari

Watari (渡り, a crossing) starts Wayland desktops and moves you between them without logging out, for people who use more than one: [xmonad](https://xmonad.org) on [Minato](../minato), [niri](https://github.com/niri-wm/niri) and [Hyprland](https://hypr.land).

It is part of [Kazahana](../README.md), and changes the theme on all of them.

```
watari run            start the session, with the desktop used last
watari to niri        move there, with the windows
watari show niri      run niri live over this desktop, or put it away again
watari theme next     another theme, everywhere at once
watari doctor         what is missing or wrong on this machine, and how to put it right
watari timeline       where the time went when you last changed desktop or theme
watari help           everything else; watari help to says more about one of them
```

## Moving: `watari to`

A program on Wayland is connected to one compositor and cannot be handed to another. So Watari asks every window to close, starts the other desktop and opens the same programs again, each in its folder and on its workspace.

- If a program objects, say because of an unsaved file, you stay where you are. Watari opens again what did close, and tells you who objected.
- What runs inside a terminal keeps running ([below](#terminals-that-keep-running)). Any other program starts afresh; it shows its pages and files again only if it remembers them itself. Programs from Flatpak come back too, though without the options they were started with, and an AppImage does if its file is still in its place; terminals installed in one of these ways do not.
- If the new desktop does not start, Watari goes back to the old one with its windows and shows the new one's last error.

`watari to niri now` goes without asking the programs. What they have not saved may be lost.

### Terminals that keep running

A shell with its variables and jobs, Neovim with unsaved text, a build, an ssh: each keeps its process number, and the new window shows what the old one showed, scrollback included. Tabs come back as tabs of their window.

Ghostty starts `~/scripts/keep.sh fish` instead of `fish`. That runs `watari keep fish`: a small process holds the shell in a terminal of its own and passes on what is typed and shown. If Watari is missing, too old or broken, plain fish starts instead, with one line that says it will not survive a move. The shell outlives its window only when you move to another desktop. Close the window, type `exit`, log out or crash the terminal, and the shell ends as usual.

- `watari keep PROGRAM` keeps a program that you start in a terminal yourself: `ghostty -e watari keep htop`. A plain `ghostty -e htop` is not kept and starts afresh.
- `watari keep --list` shows every kept terminal, as JSON.
- Some things are lost. Splits come back as tabs. A picture that a program sent through shared memory or a file it deletes is gone; one sent within the text comes back. Of the scrollback, about the last 4 MB of each terminal are kept.
- If Watari cannot open a window for a kept terminal, the next terminal you open takes it. After two minutes without one, it ends.

### What you see on the way

Watari takes a picture of the screen before anything closes and keeps it up until the island on the new desktop draws it itself. Then each window's part of the picture moves to where that window is now, and the window replaces it. The pointer goes back to where it was. Watari tells the next desktop its scale before it starts, so the first frame already has the right size. (`still.rs`, `seat.rs`, `hold.rs`, `screens.rs`)

The screen does not go dark, and you do not see the text console. For that a small process, `watari seat`, takes the graphics card and the keyboards from the system once for the whole session, and passes them from one desktop to the next:

- Watari tells the old desktop that it is not in front any more, puts the picture on the screen and gives the card to the next one. If the old one does not answer, the card is taken from it all the same. It has no windows left by then, so Watari ends it at once, and the next one does not wait for it.
- Only a desktop that Watari itself started gets the card. It is recognised by its process, not just by its user.
- Sleep, the lock and Ctrl+Alt+F3 still belong to the system.
- Of the next desktop you see nothing until the picture lies over it. Hyprland's first frame is black, so a small library, loaded into Hyprland only, keeps the picture on the card until then ([veil](veil/src/lib.rs)). The first frame of niri and of xmonad is their bare background, so they sleep until then, as they do behind another console (`seat/holder.rs`). Neither waits for more than about a second.
- If the next desktop does not start, the last one comes back with its windows, behind the same picture.
- If `watari seat` crashes, the desktop crashes with it. Both start again within a second, and a desktop that was locked comes back locked. What ran in kept terminals keeps running; other windows are lost.
- If `watari seat` cannot start, every desktop takes the card by itself, and the screen is dark for a moment between two of them. `watari doctor` then says why.
- While the screens are locked, nobody can move to another desktop. If they are locked on the way, Watari stays; if the old desktop was already ending, the next one is locked before its windows open.

Tried on a virtual machine's screen and, 21 moves in a row, on a real RTX 5060. HDR, a screen with a changing rate (VRR) and several screens have not been tried with it.

## A new theme: `watari theme`

Watari first prepares the new colours for everything, then changes them all at once behind a picture of the screen. If an earlier change is still animating, the island freezes first, so that the picture matches what you saw. Once the wallpaper, the programs and the desktop are ready, the picture opens behind the ring of a drop. The drop is in the new accent and wells up at once: at the card you chose in the control centre, or at the island if the change was asked for elsewhere. So something moves while the programs change, and xmonad's restart is not seen.

## Live: `watari show`

The other desktop runs in a window that covers the screen. Put it away and everything on it keeps running. While it is in front it gets every key except Super+Shift+Escape.

That means the desktop around it must ignore its own keys. xmonad and Hyprland have a mode for that. niri has none, so `watari live` gives niri a copy of its settings without the keys while that window is in front.

## The session

`watari run` is what a login screen or a text console starts. It is two processes: the first one only waits, and if the session crashes it starts it again on the same desktop, with every window where it was. It keeps the desktop running, and inside it `watari parts` keeps the island, the clipboard and the idle lock running. Whatever ends early starts again, at once the first time and then after longer and longer waits. After four crashes of a desktop in a row, Watari starts another one that is installed and says so.

xmonad runs on Minato. If the desktop you ask for is not installed, Watari does not pick another: it says which step of `setup.sh` installs it. The old name `xmonad-river` still means xmonad.

Minato has a guard process, which starts it again after a crash, locked if it was locked. Watari asks for the guard with `MINATO_GUARD=1` and gives it `~/scripts/lock.sh` as the lock. If Minato crashes within five seconds of its start and was not locked, the guard gives up; only then, or if the guard itself is killed, does Watari count the crash and start Minato again. niri and Hyprland have no guard. If one of them crashes while locked, Watari locks the next one before anything opens on it; if that fails, the session ends.

Your own parts go in `~/.config/watari/parts`, one `name = command` per line. An empty command takes a part away. The names of ours are `xmonad`, `bridge`, `island`, `in front`, `copied text`, `copied pictures`, `screens`, `scratchpad` and `idle`.

`watari bridge` gives niri and Hyprland the interface that xmonad already has: a file that says what is on the screen, and a socket that takes orders. So the island works the same on all three.

## Room to spare: `watari yutori`

What is kept ready costs memory, and what is done ahead costs time. How much of both there is, `watari run` says in one file, `$XDG_RUNTIME_DIR/watari/yutori`, for the island and the others to go by. It is written anew only when something is different:

```
{"room":"usual","work":"free","power":"mains","full":false,"why":"3.1 of 7.6 GB are free"}
```

| | |
| --- | --- |
| `room` | memory. `ample`: 12 GB or more in all and 5 free. `usual`: more than 15 percent free, or 1.5 GB on a large machine. `tight`: less, or programs wait for memory. `none`: under 7 percent, or 0.6 GB, or all of them wait |
| `work` | the processors, for what is done ahead only. `free`; `little` on battery, or while others are at work; `none` when they are busy (what the desktop itself draws and does never counts), the battery is low or a window has the whole screen |
| `power`, `full`, `why` | `mains`, `battery` or `low`; whether a window has the whole screen; and why it was last written |

**While the desktop starts nothing is taken from it.** At a login all programs start as well, and memory looks short for a moment. So until the island has written `started-<display>` beside that file, for at most 30 seconds, only memory that really runs out counts. The island writes it once what it needs for the first opening is there, and after 20 seconds in any case.

It goes down at once. Up it goes one step after a minute of calm, and later each time where it swings. Without the file everybody does as if there were none of this. `watari yutori` says it in words.

`WATARI_PROC=FOLDER` reads that folder in place of `/proc` and `/sys`, for checks (`tests/check/w-room`).

## Who comes first

The compositor, the island and what belongs to them come first at the processors, before programs. Not by a switch that is thrown when something moves, but by where processes lie (`watari/src/first.rs`):

- The desktop starts in a scope of its own beside `app.slice`, from the systemd of your user. Every program you open, by a key, from the launcher or in a terminal, gets one in `app.slice`, where systemd wants programs. Watari moves it there when its window opens, and otherwise within ten seconds.
- While both sides want the processors, the kernel gives the desktop up to 99 parts of 100. A compile with sixteen processes counts as one program there, not as sixteen.
- While the desktop wants nothing, programs have all of it. There is nothing to take back.

It needs neither root nor settings, only the systemd of your user. Without it everything runs as it did. `watari run` and `watari seat` stay in the scope of your login and end with it. `watari yutori` and `watari doctor` say who comes first. `tests/check/w-first` measures it beside a compile.

The scopes of programs are called `watari-app-…`, not `app-…`. A distribution may let every `app-…` scope end with `graphical-session.target`, which ends and begins at each crossing, and with it would end what runs in your terminals (`tests/check/w-keep-systemd`).

Memory is not protected: the kernel keeps memory for a group only as far as all groups above it allow that, and those belong to root.

## A song that comes and goes softly: `watari fade`

The island runs it while you play, pause, seek or go on to the next song. `down MS BUS<tab>NAME<tab>ENTRY` takes the stream of that player down, `up MS` brings it back, in steps of 5 ms. It uses `softVolumes`, the second volume PipeWire has for a stream, and never writes the volume itself. If it hears nothing more it brings the stream back and ends. `watari fade mend` does that for a stream that was left low because this was killed. `tests/check/w-fade` listens to it.

## Caps Lock as Hyper: `watari hyper`

It writes an XKB option of our own, with which Caps Lock held is Ctrl, Super, Alt and Shift, and the lines each desktop needs to use it. `watari hyper` says whether it is on and, if not, why; `watari hyper now` reads `~/.config/keys/hyper` again. [ARCHITECTURE.md](../docs/ARCHITECTURE.md#hyper) has what each desktop can do of it.

## The clipboard

`watari clipboard` lists the programs whose copies are never kept, and says how many copies there are and where.

| | |
| --- | --- |
| `watari clipboard never APP`, `keep APP` | leaves a program out, or takes it back in. APP is the name of its window or of its .desktop file |
| `watari clipboard forget from APP` | deletes what was kept from it, as far as Watari knows where each copy came from, and says how many copies are left whose program is unknown |
| `watari clipboard forget everything` | deletes all of it |

`watari parts` keeps `watari clipboard follow` running, which records which program is in front. If it is not running, or its record does not reach back as far as the copy, that copy is not kept. The history is cliphist's file. Only you can read it, and deleted copies are overwritten with zeros. Filesystem snapshots and backups may still have them.

## Adding a command

One file in `src` with a function `run(args: &[&str]) -> Result<(), String>`, and one line in the table in `main.rs`:

```rust
mod tides: "tides", "PLACE", "when the water is high" => tides::run;
```

`watari help`, the answer to a mistyped name and the way errors are shown come from that line. An error is one sentence that says what is wrong and what to do. Return `commands::misused()` to show how the command is used.

If it needs a program or a file on the machine, add a line for that to the tables in `doctor.rs`.

## Building

`cargo build --release`. It is Rust for x86_64 and aarch64 Linux, with `libc`, `serde_json` and two small `unicode` crates for the session, [Suikin](../suikin) from this repo for the sounds, and `image`, `libwebp-sys`, `mozjpeg`, `oxipng`, `ravif` and `rgb` for `watari smaller`.

`WATARI_XMONAD`, `WATARI_NIRI` and `WATARI_HYPRLAND` name another program for a desktop, with its options. For xmonad Watari adds `-c` with `~/.config/river/init` unless you give one, and `--window` for `watari live`. So `WATARI_XMONAD="minato --window" watari run xmonad` is a whole session in a window; the checks run it that way.

## Licence

Under the [GPL, version 3 or later](../LICENSE).
