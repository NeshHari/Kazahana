# What works, and what was never tried

The desktop has run on eight real NVIDIA cards, beside Intel and AMD processors, and on two real monitors through a virtual machine on a Mac. The cards were rented,
as virtual machines that had them to themselves. It has not been installed on a PC that is not a virtual machine.

**What works.** xmonad with this repo's settings, xmonad-contrib and the island run on [Minato](minato), our own compositor, from the login
screen to logging out: tiles and floating windows, workspaces, the lock, panels, wallpapers, themes, two screens, and recovery from a crash with every
window in its place. [Watari](watari) moves between xmonad, niri and Hyprland with the same island and the same main keys.

**What was tried where**

| Where | What |
| --- | --- |
| Virtual machines with ARM Linux (VMware on an Apple Mac), one screen and [two real monitors](#two-screens) at 60 Hz | the whole desktop: login, xmonad, niri and Hyprland, two screens, speed, dragging, colours. `setup.sh` was run from beginning to end there before Minato, and `setup.sh kit` with Minato on 27 December ([more](#machines)) |
| Without a screen, drawn by the processor | all the checks: Minato's with this repo's xmonad (`minato/check`), and the island's ([tests](tests/README.md)) |
| A real NVIDIA card, a Tesla T4 in a data centre | the 32 shaders of the wallpapers, bubbles and effects compile, and 31 of them were drawn, each alone. Not those of the lock, the screenshot editor or Minato, not the desktop, and no monitor |
| A real NVIDIA card, a GTX 1660 Super, with an Intel Xeon W-2133, rented as a virtual machine (x86_64, Ubuntu 22.04) | the desktop with xmonad on Minato, on the card's HDMI output at 2560×1440 and 60 Hz. No monitor was plugged in: the card was given the description of one. Not installed with `setup.sh` ([more](#the-desktop-on-a-real-nvidia-card)) |
| Two more, rented in the same way: an RTX 4060 Ti with an AMD Ryzen 9 3900X, and an RTX 5060 Ti with a Ryzen 9 9950X (x86_64, a fresh Arch Linux, driver 620.85.02) | `setup.sh` from beginning to end at the first try, and the desktop at 2560×1440 and 144 Hz on the card's HDMI output, again with a description in place of a monitor. On the first also the login screen, signing out and in, and a second screen at 1080p and 60 Hz |
| An RTX 5060 with an AMD Ryzen 9 3950X (the same system, 27 December) | the same setup, 21 changes of the desktop, theme changes by click, and an hour at rest |
| Another RTX 5060, with an AMD EPYC 7K62 (27 December) | the same setup, and an earlier film: 10 of 18,921 pictures came late |
| A third RTX 5060, with an AMD Ryzen 9 5950X (28 December) | the same setup, and another earlier film: 10 of 18,928 pictures came late. Its Wi-Fi, headset and microphone were simulated. A change of the desktop took 1.60 s to niri, 1.82 s to Hyprland and 1.66 s to xmonad (medians) |
| An RTX 5070, with an AMD Ryzen 9 5900XT (28 December) | `setup.sh` from a clone of the copy prepared for publishing, and 15 changes of the desktop with three terminals open, 20 theme changes by click, and the lock killed twice on each of the three desktops. Then 100 minutes of ordinary use by a script, on xmonad only: 143 rounds of windows, panels, searches, notices, themes, wallpapers, the lock and Utakata. Nothing crashed or was restarted, and 863 of 693,690 frames came late. Memory (Pss) went up in it: the island from 646 to 848 MB, most of that in the first 40 minutes, and Minato steadily from 77 to 148 MB. The cause of the second was ours: Minato waited for the card after every surface it drew, and NVIDIA's driver kept some bytes for each wait. It no longer does. In 28 minutes of the same use with the change, on an RTX 5060, Minato went from 113 to 125 MB in the first rounds and stayed there, and the island from 568 to 768 MB, slower towards the end. At the end `remove` took 5 s, left nothing of ours in the system, and a second installation 31 s |
| The film, on an RTX 5070 with an AMD Ryzen 9 5900XT like the one above (28 December) | the same setup. 8 of 18,928 pictures came late, and the longest wait between two was 23.6 ms, with the card's clock held high. It shows this version: only texts and the film's own scripts were changed after it. The song gets softer or louder only where its volume is turned on the screen, but for the film's start and end. Wi-Fi, headset and microphone were simulated. The editor plugin leap.nvim came from its old home on GitHub, because Codeberg did not answer |
| Another RTX 4060 Ti, with an Intel Core i5-11400 (27 December) | the same setup, taken off again and put on again, a signed update, the lock killed ten times on each desktop ([more](docs/security.md)), and `setup.sh kit`: xmonad alone, built by GHC 9.12.5. With 9.12.4 it was built on x86_64 the same day in a container, and not started |
| An Apple M5 Max | what a frame of the shaders costs |
| x86_64: Arch Linux in a container, without a graphics card, a screen or systemd | every step of `setup.sh`, though not all in one run. The desktop ran there without a screen ([more](#machines)) |

**What was never tried**

- **AMD and Intel graphics,** a real monitor plugged into one of the NVIDIA cards, a real touchpad, touch screen or tablet, a battery, waking from sleep.
- **The lock while a real monitor's cable is pulled**, and after waking from sleep. In the film a play of it is seen, which locks nothing.
- **Starting a PC that is not a virtual machine into this desktop** after `setup.sh`.
- **More than 60 Hz on a real monitor**, two screens of different scale, and niri or Hyprland on two screens.
- **Long use.** This is an early version: months of use on many machines are still to come.
- **Real sound, Wi-Fi, Bluetooth, brightness, Spotify, headsets and calendars:** the checks use stand-ins.

The rest of this page gives the details and the numbers, all from December 2026. The full lists are at the end, under
[Needs real hardware](#needs-real-hardware) and [Not tested](#not-tested).

**Before you read on:** until 24 December 2026 xmonad ran here on another compositor, a fork of River, and the checks ran on River itself.
All of them run on Minato now. Whatever a person saw or measured on a screen below was on the old compositor, unless Minato is named, and has not been
checked again since.

In the keys M is Super, S Shift, C Ctrl and M1 Alt.

## Versions

| What | Version |
| --- | --- |
| xmonad | [xmonad/xmonad](https://github.com/xmonad/xmonad) `4bf95005` and [this patch](patches/xmonad-river.patch) |
| xmonad-contrib | [xmonad/xmonad-contrib](https://github.com/xmonad/xmonad-contrib) `56a97e0d` and [this patch](patches/xmonad-contrib-river.patch) |
| xmonad-extras | [xmonad/xmonad-extras](https://github.com/xmonad/xmonad-extras) `680adc28` and [this patch](patches/xmonad-extras-river.patch) |
| Compiler and libraries | GHC 9.12.4, Stack snapshot lts-25.2 |
| Compositor | [Minato](minato), from this repo. It uses River's published protocol files and one protocol of its own; no source code in it comes from River |
| The other desktops | niri 26.12 and Hyprland 0.57 |

The other programs are whatever versions Arch has on the day.

## Machines

- **ARM:** nearly everything was tested here. Arch Linux ARM was installed with `setup.sh` on 22 December (kernel 7.4) and started in a VMware VM
  with its own graphics: login screen, xmonad, niri and Hyprland, moves between them in 0.6 to 0.7 s with every window, dragging, and the accent in every program. That
  was before Minato. `rex` was not run.
  - **The Starter Kit on 27 December,** with Minato: `setup.sh kit` on an Arch Linux ARM (kernel 7.4, 4 processors, 8 GB) from which the desktop and its
    packages had been removed. It ended without an error after 23 minutes: packages 1, Utakata 4, Watari 5, xmonad 7 (with GHC 9.12.5), Minato 8, Quickshell 10
    for a newer Qt, Ghostty 21, most of them side by side. With GHC 9.12.4 the step `xmonad` alone took 3 minutes. It downloaded 1.4 GB, took 13.1 GB at the most and
    9.5 GB in the end. Before the mending it had said 9.0 GB.
  - *Seen there after a restart:* the login screen with a typed password, three terminals, the list of keys, the panel that calls xmonad the only desktop, the
    lock with a wrong and the right password, the recipe Grid after Super+Q, Rosé Pine, `watari doctor` without a fault. `setup.sh with niri` took 15 seconds;
    a terminal went to niri and back, 1.6 s each way until everything was drawn. `remove` left nothing of ours in `/usr/local`, `/etc` and `/usr/share`.
- **Arch Linux on x86_64, set up with `setup.sh` on 24 December**, in a container of Google Colab with two processors, 12 GB, no graphics
  card and no systemd running. Arch had every package. `minato` (9 minutes, installed with
  pacman), `watari` (11), `utakata` (20), `dotfiles`, `fonts`, `xmonad` (33), `keys`, `login`, `demo` and `remove` finished;
  the long ones ran at the same time, so alone each takes less.
  - *Not finished:* `packages`. Its last part builds Quickshell again when Arch's was made for an older Qt, as it
    was that day. It was stopped by hand after 733 of 1321 files, without an error, for lack of time. Arch's own Quickshell ran the island there.
    On 25 December, on a fresh Arch for x86_64, `packages` finished and Quickshell was built; [the times](docs/INSTALL.md#what-you-need-and-the-first-run).
  - *Works, without a screen and drawn by the processor:* xmonad on Minato with the island, two Ghostty windows and the control centre, checked by eye in
    screenshots. The unit tests of Watari (232) and Minato (45) passed, and the 52 of Utakata's that finished before the machine was stopped. So did
    the parts `keys`, `themes` and `motion` of `tests/check/run`, and `same` and `x11` of `minato/check`. `contracts` failed only on the light wallpapers, which had not been copied there.
  - *Not tried there:* the login screen, the two-in-one keys, sound and everything else that systemd starts; niri and Hyprland, except that they read their
    settings; a graphics card, a screen, a kernel update.
- **Arch Linux ARM lacks a package for Ghostty.** `setup.sh` downloads the Zig that it is built with from its makers and builds
  Ghostty from Arch's recipe. One of Ghostty's files takes 5 GB of memory to compile.
  - **The whole setup on 31 December,** with 0.1.2: plain `setup.sh` on a new Arch Linux ARM (kernel 7.4, 6 processors, 10 GB) in a VMware VM took 13 minutes, without
    an error. After a restart the login screen came up, xmonad started, and logging out and in again worked. niri and Hyprland were installed, but not started. An update from
    0.1.1 took 4 minutes, and `watari update back` brought it back.
- **Kernels:** CachyOS has none for ARM. On x86_64 nothing here needs a certain kernel, but CachyOS was not tried.
- **In a VMware VM** Hyprland and the login screen need `./setup.sh vmware`, a small library that Watari preloads (`vmware/vmware.c`). Without
  it the screen stays black, because VMware's graphics driver cannot draw into RGBA buffers and closes its buffers differently. Minato does not need it.

## The compositor

Minato was tested in two ways: by `minato/check`, with this repo's xmonad and without a screen, and on the screens of VMware virtual
machines, one of them small (one processor, 2 GB of memory). In the small one a whole session was tried, starting at the login screen: a window, the
lock, a crash while locked, another console, logging out and in again. It used as much processor time as the compositor before it, and drew as
evenly. [minato/README.md](minato/README.md) has the figures.

- **Graphics cards:** Intel and AMD cards were only simulated, from recordings. It ran on [eight real NVIDIA cards](#the-desktop-on-a-real-nvidia-card), with the description of a monitor in place of one.
- **Known and open:**
  - With two graphics cards only one is used, so a screen on the other stays dark.
  - No night light with NVIDIA's own driver before 545.
  - Of two 4K screens at 144 Hz the second stays dark on an RX 6400 or 6500 XT.
  - With `nouveau` each move of the pointer redraws the whole frame.
  - No tearing for games and no HDR.
  - Unless `watari run` started it, it does not know which lock program is its own. If the lock dies then, any program may take its place and unlock the screen.
- **In a window** of another desktop (`minato --window`) it has one screen. `watari live xmonad` and the checks use this.

## Moving between desktops

xmonad and niri were tried in windows of a test desktop. A full round was tried in an emulated computer with its own screen: from the login screen
(a wrong password, then the right one) to Hyprland, niri live over it, niri and back.

- **You do not see the windows close.** Before Watari closes them, the island covers every screen with a picture of the desktop. It stays
  until the windows are back on the next desktop, then fades into them.
- **The screen stays on.** Counted in the kernel of the VMware VM on 25 December 2026, in all six directions between xmonad, niri and Hyprland, each many times: the screen never went off and the text
  console never showed. Watari's picture stays on it until the same picture lies over the next desktop, so neither Hyprland's
  black first frame nor the bare one of niri and xmonad is seen. How this works, and what happens if it cannot, is in [watari/README.md](watari/README.md). On a real RTX 5060 [21 moves](#the-desktop-on-a-real-nvidia-card) kept every window, but there it was not counted. Not tried: HDR, a variable refresh rate (VRR), two screens, sleep during a move.
- **Moving starts programs again,** because Wayland cannot hand a window to another compositor. Folders and workspaces come along, and
  [what runs in a terminal keeps running](watari/README.md#terminals-that-keep-running). What another program does not save itself is lost.
- **How long it takes:** 24 moves in a row between xmonad and niri, each with both windows, without a crash. About 0.2 seconds to niri and 0.6 to
  xmonad; half of that is taking the picture of niri.
- **niri refuses to draw without a graphics card.** On the emulated computer's screen it starts but stays dark; the checks there tell it that there is one. In a window it draws.
- **Another desktop live over this one** (`` M-` ``) works from each of them. niri cannot turn its own keys off, so `watari live` gives it settings without them
  while that window has the focus, and the usual ones as soon as another has. `tests/check/w-live-niri` runs xmonad live over niri, without a screen. Never
  tried: Hyprland live over niri, which needs a graphics card, and xmonad live over Hyprland.
- **Hyprland in a window** of River did not start in the VMware VM, because it needs a newer `xdg_wm_base`. In a window of Minato it was not tried.
- **The island and the main keys** are the same on every desktop, and so is deep focus (`tests/check/w-focus` checks it on niri and Hyprland). What needs xmonad-contrib (prompts, EasyMotion, sublayouts, scratchpads with rules) works
  only on xmonad.

## Windows and how they move

Minato draws the effects, and [its README](minato/README.md#what-works) lists what was checked: springs that are reversed halfway,
windows that stop exactly in place, fullscreen, a dragged window that stays under the pointer. The settings are in
[MyEffects.hs](xmonad/.config/xmonad/lib/Custom/MyEffects.hs): round corners, shadows, and windows that grow in, move smoothly to their places and slide up
or down with the workspace. Behind Ghostty the wallpaper is blurred.

Seen before Minato, and not checked again since:

- **The tiles use the motion of Seseragi**, the island's engine: the same spring, solved exactly. The content of a window is not stretched when its
  size changes; the moving edge uncovers the new content, and the old fades into it. Tab bars move with their windows. niri and Hyprland have
  the same spring; Hyprland still stretches the content.
- **Interrupting it:** after hundreds of moves broken off halfway, in all kinds of layouts, the screen was the same, pixel by pixel, as without
  springs. With blur a few pixels were off by one step of 255. It uses no processor time at rest.
- **Closing:** a window shrinks and fades, with its border and shadow, in a fixed 0.3 seconds.
- **Menus and tooltips** inside programs open without an animation.

Also checked:

- **Dragging a tile** uses the pointer operations of River's protocol, which Minato supports. The island draws the drag and the landing, and xmonad
  swaps the two windows on release. `tests/check/landing` follows a landing at a tenth of the speed: the drop keeps its size until it touches,
  then its window is there. If either window moves in the meantime, the swap is cancelled. The arrow also follows swaps reported by the desktop. The delay with a
  real mouse was not measured.
- **Fullscreen:** M-S-f covers the bar as well, M-f does not. A program that opens in fullscreen gets it. So does one that asks for it later, a video in a
  browser for one, and its window then goes back to where it was. `minato/check fullscreen` tests that with a small program of its own, and
  `minato/check browser` with Firefox, which was also tried on two screens of a VMware VM on 31 December 2026. If you start a video in Firefox after F11 on a second screen, Firefox takes the size of the first one for it, without asking the desktop.
- **The previous window, a free workspace, a window put away** (M-;, M-0, M--): `tests/check/away` tests them with the keys on Minato without a screen, and
  with the same commands in niri. M-' (the window that asks for attention) is checked in niri there, and on Minato by `minato/check windows`, with a window that really asks. In the VMware VM
  (22 December) all these keys were pressed on xmonad, before Minato, and on Hyprland. Hyprland's own `last`
  skips a window from an empty workspace, and counts a scratchpad that opens out of sight as asking for attention, so hyprland.lua has its own rules for both.
- **Ghostty loses windows** when several are opened in quick succession, so M-Return goes through [terminal.sh](scripts/scripts/terminal.sh): with it, 40
  of 40 opened.

## The island

**Crashes:** `tests/check/shell` checks that the island and the lock are started again, and that the screen locks when it is idle. `tests/check/fallback` checks
the plain bar that shows when the island cannot start. [What happens then](docs/ISLAND.md#the-lock-and-idle-times).

**Stress, on River:** 120 kills of random parts, four crashes of the compositor, an island that cannot start, and 150 rounds of opening
every panel. A screen was unplugged and plugged in again five times.

### Panels and widgets

Each widget has its check, `tests/check/w-NAME`, on Minato without a screen, drawn by the processor. The check uses the widget with the keys and
compares what it shows with what the system reports. All were looked at in the four themes, and nothing is drawn at rest.

| Check | What it does |
| --- | --- |
| `tests/check/stream` | goes through all the widgets, reverses one halfway and goes on quickly |
| `tests/check/w-panels`, `w-tools` | the same for the keys, the overview, the wallpapers, leaving, the launcher and the finder |
| `tests/check/w-fluid` | panels that change into the next, rows that appear and disappear, a row that grows into the panel it opens |
| `tests/check/flow` | the real island at quarter speed: takes pictures in both themes, reverses the control centre halfway, and checks that it closes and all springs stop |
| `tests/check/w-guests` | the most important of these on niri and Hyprland, by what is on the screen. Hyprland runs in a virtual machine inside a virtual machine there, some twenty times slower, so this shows that it draws the right thing, not that it is smooth |

- **Less motion** is checked with real Quickshell objects in `seseragi/lifetimes.qml`. Single springs and coupled rows both finish when it is switched
  on partway through. The windows follow it too, on xmonad, niri and Hyprland: moving a window, changing workspace, opening and closing
  happen at once, and a three-finger swipe still drags the workspace along. `watari calm` stores the setting in small files that each desktop reads as it
  starts. `tests/check/w-calm` compares pictures of all four on each desktop, switched while it runs and after moving to another desktop,
  and on xmonad after a new login.
- **Deep focus** (M-C-f) is checked with three windows by `tests/check/focus` on xmonad (with the size, blur and grain sliders, Escape and the next layout) and by `tests/check/w-focus` on niri and Hyprland. The
  desktop and the lock share a two-pass wallpaper shader that caches its filtered layers at rest. How smooth that is has not been measured.
- **The bar on the left** (M-S-b): the island remembers its edge. On Minato the island tells xmonad to keep the space free on every screen; niri and
  Hyprland use the exclusive zone of its layer surface. The check `room` moves the bar, goes through the layouts at two screen sizes and moves the bar back to the top.
  The key and the network panel were also tried in niri in a window, at 1920×1080. On Hyprland only the configuration was checked.
- **Weather** is for a place you choose. `tests/check/run weather` works without the network, with a stand-in for `curl`: it searches for Paris,
  takes the one in France, checks that five days load, changes units and cancels a second search. It checks that the forecast arrives, not whether it is right.
- **Network:** the Rust monitor reads the kernel's counters when asked and ends with the panel. Rates use the monotonic clock and start again when a
  counter wraps round. The widget check sends bytes over loopback and checks that the monitor ends.
- **To-dos, stopwatch, timer:** the check looks at the saved list and the stopwatch, and waits for the timer to end after the panel was closed. Tasks and
  times are in the island's own state file.
- **Window switcher:** Watari assigns the letters from the whole list of programs before it filters. The switcher uses the same workspace commands as the
  overview. The check `browse` sends an unfocused window to another workspace, filters, and goes to another workspace from the switcher.

### Clipboard, screenshots and files

- **Clipboard** runs through Watari on every desktop. On Minato without a screen, `tests/check/clipboard` checks that sensitive text and images
  stay out of the history, compares both themes' previews with the source, and restores the original bytes. niri in a window has its own clipboard and
  watchers.
- **What is not kept:** copies from password managers and from programs in `~/.config/watari/never-kept`, judged by the window in front at the time of the copy,
  even if it closes at once. This was tried on xmonad in the VM with windows that only had such names, not with the password managers themselves. Programs that
  copy in the background, browser extensions and commands in a terminal are caught only if they mark the copy. On Hyprland this was not tried.
- **Smaller pictures from the clipboard** are made in a separate Watari process with limited memory. The clipboard test cancels once, checks the original
  bytes, then confirms a smaller WebP with the same width and height.
- **Smaller copies of files** are written in a private folder and linked beside the original only once they are complete. The tests check names that are taken,
  that the source bytes are unchanged, the size of the picture, and the number of frames of a video, in a batch that includes a resized video and a broken file. The
  island runs one job at a time, and the encoder has at most 1.5 GiB of address space.
- **Finding files and windows** runs in a short-lived Rust process. The index reads names and sizes; the content of a file is read only for a
  preview you ask for. The test checks the copied path and which window really gets the focus. The collection test checks two clipboard formats, the size of a JPEG and that
  the original bytes are unchanged.
- **While the finder searches,** the old results stay in place. Opening a file, copying the row or adding it to a selection waits for the
  new ones. The collection test checks that the springs of the list and the preview come to rest after the panel closes.
- **Screenshots** are the island's own (`Shots.qml`, `ShotEditor.qml`). The picture is taken with `grim -o` of the current screen before the editor
  opens, kept in `$XDG_RUNTIME_DIR` in a file only you can read, and deleted when the editor closes. `tests/check/shot` checks on Minato without a
  screen that the copy matches the screen pixel for pixel (also at a scale of 1.5, and for a part whose edges fall between units there), that words under a
  hidden part cannot be read, and every step of Escape. The cover of a hidden part is made only from the colours round it.
- **On a screen** (the VMware VM, 22 December): drawing on a screenshot on xmonad, niri and Hyprland, copying and saving it on niri, the preview's pictures on
  Hyprland, and the pointer in the theme's colours on each of them.
- **Pictures of windows in the overview:** Minato has version 1 of both `ext_image_copy_capture_manager_v1` and
  `ext_foreign_toplevel_image_capture_source_manager_v1`. The overview takes pictures of its windows through them, with `grim -T`: once as it opens and then once a
  second while it is visible (`Glimpse.qml`). xmonad and Watari's bridge pass on the identifier each window has in `ext_foreign_toplevel_list_v1`, as `shot`.
  `tests/check/glimpse` checks it on Minato without a screen, for windows on a hidden workspace.
- **niri supports both protocols since 26.12** (29 December). A window's identifier there is its id in niri's IPC, which Watari passes on as `shot`
  (`niri_shots` in `watari/src/wm/niri.rs`). Older versions support neither, so their overview shows boxes with icons.
- **Other changes in 26.12 that matter here:** the IPC reports the position of every visible tile, so a window coming from another desktop flies to its exact
  place instead of the one Watari estimates (`niri_near`). Hidden windows no longer get a frame callback every second, so `watari theme` requests one after a
  change (`ForceSendFrameCallbacks`). Windows that are hidden for 3 seconds are also set to `suspended`. Programs that honour this, e.g. Ghostty, don't redraw
  until they are visible again, so their preview keeps the old theme until then, and the old colours show for up to 0.08 s on the way there. Our niri config
  needed no changes.
- **Tested on 26.12** in the VMware VM on 30 December: previews in the bar and the overview (hidden workspaces and windows scrolled out of view), a theme
  change, and switching to xmonad and back with five windows. Earlier dates in this file refer to 26.04.

### Bubbles, wallpapers and the splash

Checked on Minato or River without a screen. The bubbles and the splash, also over the open island, were watched in the VMware VM on Minato and looked right.
On niri and Hyprland neither was watched on a screen.

- **The wallpaper chooser** (Shabon, M-S-w): `tests/check/w-shabon` uses it with keys, wheel and pointer and checks the pixels. Its test pictures have one
  colour each, which shows which bubble is where. It tries no picture, one, 300 and a broken one, less motion, the bar on the left and two screens;
  `w-shabon cost` measures it. `w-shabon-burst` checks a bubble that bursts. Not tried: a real touchpad or mouse, a scale of 1.25, an upright screen, two screens of
  different scale.
- **A wallpaper that opens from its bubble** is one movement: it starts exactly as the bubble showed it, and grows from there
  (`tests/check/w-arrive`).
- **The splash of a new accent** (Shibuki, M-C-a): `tests/check/w-accent-splash`, and `w-guests` on niri and Hyprland. 0.98 s from the key to the end. The two
  screens in the check were virtual. Other programs change a moment after the ring has started.
- **The living wallpapers** (`yoake`, `susuki`, `garyu`, `nagisa`, by night and by day) are Qt 6 shaders, driven by `seseragi/LivingScene.qml` on
  the clock all springs share. On battery the fine grain is left out (or with `"livingLight": true` in `island.json`).
  - `tests/check/living`: all four move on events, settle within 6 s, draw 0 frames at rest (`Window.onFrameSwapped`), hold still when locked, covered, in
    deep focus or with less motion, and M-C-S-w is remembered.
  - `tests/check/seams`: the moon does not jump when one wallpaper replaces another, whatever the hour, and the wind of the chosen place
    arrives without the weather panel.
  - `tests/check/stills`: the still pictures match what the shaders draw, and a scene is the same picture on battery.
  - On xmonad, niri and Hyprland in the VMware VM (22 December): 58 to 60 frames a second of the wallpaper's own window in motion, from 1280×800 to
    4096×2160; 0 frames and 0 ticks of the processor at rest; contrast in a terminal over them at least 7:1, and 4.5:1 for secondary text, at rest and in motion.
    `garyu` and `nagisa` were redrawn on the 24th; these figures are for their older versions.

## Speed

### In short

| What | How much | Where it was measured |
| --- | --- | --- |
| Windows that move | 60 frames a second; 5 of 26,795 late in eight minutes without a pause | VMware virtual machine with one processor, 1920×1080 |
| From a key to the first frame, two windows changing places | 20 ms, up to 40 | the same |
| The island in motion | 60 frames a second; 34 to 45 ms from the request to the first | VMware virtual machine with 8 processors, 1280×800 at 60 Hz, before Minato |
| The island at rest, for a minute | 30 to 60 ms of processor time, for the clock | the same |
| The whole desktop at rest | 0.05% of four processors, 775 MB of memory in use on the machine | VMware virtual machine with 4 processors and 8 GB, 1280×800, on Minato, no window open |
| Walking quickly through the wallpapers' bubbles | 4.5% of the four processors | the same |
| One frame of the slowest living wallpaper | 1.11 ms at 1920×1080, 4.29 ms at 3840×2160 | a Tesla T4 in a data centre, the drawing alone, without a screen |
| xmonad back after a crash | about 30 ms, with its workspaces | a virtual machine, before Minato |

The details follow, with what went less well. Minato's own figures are in [its README](minato/README.md#measured).

### The desktop at rest

24 December 2026, VMware VM (ARM, 4 processors, 8 GB, one screen of 1280×800 at 60 Hz), xmonad on Minato, a living wallpaper, no window open.

| | |
| --- | --- |
| All four processors together, at rest | 0.05% busy, and none of the four busiest programs is ours |
| Walking through the wallpapers' bubbles, five keys a second | 4.5%, most of it the island (17% of one processor) |
| Memory in use on the whole machine | 775 MB |
| of that | the island 297 MB, Minato 44, xmonad 24, Utakata 8, Watari 4 |

The island's memory, measured again: 25 December 2026, VMware VM (ARM, 12 processors, 16 GB, VMware's virtual graphics card, one screen of 1280×800 at 60 Hz),
xmonad on Minato, a living wallpaper. Pss includes its share of the memory it shares with other programs; "Its own" is private memory it has written to.

| | Pss | Its own |
| --- | --- | --- |
| At rest, half a minute after its start, nothing opened yet | 345–354 MB | 300–309 MB |
| The same where less than 1.5 GB of memory is free | 268–269 MB | 223–225 MB |

Three starts each, in turns. The difference is what is drawn in advance, so that the first panel and the first bubbles open without a pause. Where little
memory is free this is skipped, and the very first opening of the bubbles pauses for about a third of a second.

With NVIDIA's own driver and room to spare the island takes more: on the RTX 5070 (28 December, 1440p) 646 MB at the beginning of the long run and 848 MB at its end, as Pss.

Not measured: a battery, any real computer. `tests/check/drag` counts the island's moving springs at rest and finds none.

### The island in motion

23 December 2026, VMware VM (Arch Linux ARM, 8 processors, VMware's virtual graphics card, on an Apple Mac), xmonad before Minato, 1280×800 at 60 Hz. "Before" and
"after" are the island before and after its panels were rewritten in December 2026. The same movements in both: launcher, control centre, notices, wallpapers,
overview and clock opened, one into the next, reversed halfway, closed. Three rounds each, in turns; the figures are the lowest and highest round.

| | Before | After |
| --- | --- | --- |
| Frames a second in motion | 60.1–60.8 | 60.4–60.8 |
| Longest wait for a frame in motion | 52–63 ms | 48–52 ms |
| Waits over 25 ms | 159 of 5635 | 103 of 8660 |
| From the request to the first frame, for a panel opened once already | 58–66 ms | 34–45 ms |
| Until the last spring is still, opening | 0.5–0.6 s, launcher 0.9 s | 1.0–1.1 s |
| At rest for a minute: frames of the bar | 1 | 27–28, all as the minute changes |
| At rest for a minute: processor time | 10–30 ms | 30–60 ms |
| Memory (Pss) after use | 177–182 MB | 232–247 MB |

- One round of the new island had a pause of 0.56 s between two movements, as the minute changed. It is not counted as a wait.
- Each of 25 widgets and panels was opened alone, three times: 59 to 62 frames a second, except **Sound**, 54 to 60 with a wait of up to 0.1 s while it
  opened. Starting to read the sound levels blocks drawing, so Sound and Music start it 1.2 s after they open, when the panel has almost settled. The wait
  is as long, but less visible.
- **Open:** when the levels stop being read, drawing is blocked for about 0.1 s too, about 0.3 s into the widget opened after Music. Opening
  everything once takes the memory to about 260 MB, and there it stays.
- Fraunces, then the font of the headings and big figures in dark and light, was not installed there. Inter was used instead, and with
  Fraunces the numbers may differ a little. The current lock is newer than these measurements.
- **Every step in slow motion:** `tests/check/smooth` records where everything is at each step of every movement, also reversed halfway, and fails if
  anything jumps. On the VMware VM the island's movements ran at 60 to 63 frames a second on xmonad, niri and Hyprland; building a large panel took 60 to 70 ms before it began
  to move.
- **Not measured:** a real graphics card or monitor, 120 Hz or more, a scaled screen, a battery.

### The bubbles and the splash

| | |
| --- | --- |
| The splash, on Minato in the VMware VM (4 processors, 1280×800 at 60 Hz) | 58 to 60 frames in its 0.98 s |
| The row of bubbles there, with a key pressed every 0.12 s, and as a bubble burst | 60 frames a second. The longest wait between two was not measured |
| The first frame of the chooser at 1280×800, against the chooser before it | after about 1 s instead of 0.5 the very first time on a machine, 0.1 to 0.2 s later after that |
| Holding a key among 300 pictures | as smooth as the chooser before it, or smoother |
| Memory while it is open | 40 to 80 MB more than the chooser before it, freed when it closes |
| On a Mac's graphics card at 1920×1080 | the row 0.05 to 0.06 ms a frame, a wallpaper's ripple 0.07, the splash 0.01 to 0.05, not counting the living scene in the middle bubble |

### The desktop on a real NVIDIA card

| Card | Processor | System | Screen |
| --- | --- | --- | --- |
| GTX 1660 Super | Intel Xeon W-2133, 5 of its cores | Ubuntu 22.04, driver 580.95.05 | 2560×1440 at 60 Hz |
| RTX 4060 Ti | AMD Ryzen 9 3900X, 11 threads | Arch Linux, kernel 7.3.11, driver 620.85.02 | 2560×1440 at 144 Hz |
| RTX 5060 Ti | AMD Ryzen 9 9950X, 15 threads | the same | the same |
| RTX 5060 | AMD Ryzen 9 3950X, 16 threads | the same | the same |
| RTX 5060, another one | AMD EPYC 7K62 | the same | the same |
| RTX 5060, a third one | AMD Ryzen 9 5950X, 15 threads | the same | the same |
| RTX 5070 | AMD Ryzen 9 5900XT, 15 threads | the same | the same |
| RTX 4060 Ti, another one | Intel Core i5-11400, 11 threads | the same | the same |

All were rented virtual machines with the card handed to them whole, and the "screen" is the card's HDMI output with the description of a monitor in place of one.

26 December 2026, the GTX 1660 Super:
The desktop came as a package built with Nix, not by `setup.sh`.

- Minato used only NVIDIA's own EGL and drove the card's HDMI output at 2560×1440 and 59.95 Hz with explicit sync. No monitor was plugged in: the kernel was
  given a made-up description of one. The island was drawn by the card too, with OpenGL ES 3.2.
- With three windows open and 24 key presses for layouts, workspaces and focus, 9 to 16 of about 780 waits between two frames were longer than one and a half
  frames, the longest 49 to 55 ms. From a key press to its picture it took 40 to 45 ms on average.
- Most of the late frames came from layout changes, when windows get a new size and draw themselves anew. With windows drawn by the processor 8 of them came
  late in 14 changes, with windows drawn by the card 2. One run each.
- NVIDIA's compiler warned about Qt's own vertex shader beside ours. Every shader now brings its own, and `tests/check/w-es` draws everything with OpenGL ES. That was
  not repeated on this card.

The same day, at 2560×1440 and 144 Hz on a fresh Arch installed with `setup.sh`, driver 620.85.02: the RTX 4060 Ti and the RTX 5060 Ti.
`setup.sh` took 7 minutes on the first and 5 on the second.

- On the RTX 4060 Ti some changes of focus were drawn late, because the card had gone to its lowest clock (210 MHz) in between.
- On the RTX 5060 Ti no frame of a living wallpaper took longer than 0.7 ms at 1440p. At 144 Hz there are 6.9 ms.
- There 20 of 23,546 waits between two frames were longer than one and a half frames, the longest 36 ms. That is two runs each of layouts, workspaces, focus and all
  three mixed, with windows drawn by the card and by the processor. The card stayed at full speed by itself.
- Memory there with three Ghosttys open: 699 MB of the card's in all, of that the island 237 and Minato 24.

The day after, on the RTX 5060 with the Ryzen 9 3950X:

- `setup.sh` took 9 minutes. 21 changes of the desktop, round and round, kept every window, every shell with its count, an unsaved Neovim and the login.
- With no window open nothing was drawn in 40 seconds, and the card took 13 W at 180 MHz. With one Ghostty that has the focus 2.7 pictures a second are drawn
  and it takes 15 W: Ghostty draws one every 0.6 s, though nothing blinks.
- 20 changes of the theme by a click in the control centre, at 144 Hz: 2 to 10 frames of each came later than 10 ms, the latest after 15 to 35 ms. The very first
  one after a login stood still for 53 ms. With the control centre closed, by `watari theme`, two or three waits of 13 to 50 ms come right at the beginning.
- `watari update` took 4 minutes beside the running desktop, and the new version was on after the next login.
- Memory after all of that and a while at rest, one Ghostty open: the island 800 MB, Minato 237, xmonad 30. This is resident memory (VmRSS), which counts what programs share
  in full, so it cannot be compared with the Pss figures from the virtual machine above. It was read once, at the end, and Pss was not measured there.

None of this says anything about a monitor plugged in there, sleep, a laptop, or graphics by Intel or AMD.

### The shaders on real graphics cards

- **NVIDIA** (24 December 2026, a Tesla T4 at Google Colab, driver 580.82.07, OpenGL 3.3, `tests/dev/colab`): the 31 shaders
  that `seseragi` had then compile and look right at 1920×1080 and 3840×2160. The slowest is a living wallpaper: 1.05 ms a frame at 1080p, 3.95 ms at 4K (`susuki` and `yoake` by night).
  Wallpaper, blur, island and bubbles one after the other: 0.52 ms and 1.98 ms. The compiler warns that `garyu`, `glass` and one more may read an uninitialised
  value; it does not show. This is the drawing alone, without a screen: not Minato on that card, no monitor, no login, no sleep. A T4 is about as fast as a
  mid-range desktop card.
- **NVIDIA again** (25 December 2026, a Tesla T4 at Kaggle, driver 580.178.04, OpenGL 3.3, the same test): all 32 compile. The new one, `meadow`,
  was not drawn. Four pictures were looked at, and are right. The slowest wallpaper takes 1.11 ms a frame at 1080p (`susuki` by night) and
  4.29 ms at 4K (`yoake` by night); wallpaper, blur, island and bubbles 0.56 ms and 2.27 ms.
- **Apple M5 Max** at 2560×1440, at rest, while the Mac also did other work. `tests/dev/shader-cost/run` reads how long the card is busy with one frame of a scene,
  without a window, so the refresh rate does not limit it:

  | | Now | The version before |
  | --- | --- | --- |
  | `yoake`, night | 0.42 ms | 0.88 ms |
  | `susuki`, night | 0.74 ms | 2.00 ms |
  | `garyu`, night and day | 0.21 and 0.24 ms | 0.27 and 0.36 ms, for the scene it replaced |
  | `nagisa`, night and day | 0.49 and 0.73 ms | 0.44 and 0.50 ms, for the scene it replaced |

  The last two were measured separately, on 24 December 2026.
- **Integrated laptop graphics:** the goal is under 2 ms a frame at 2560×1440, and that is **not proven**. Such a chip has a fraction of the M5 Max's
  power, so `susuki` will probably take longer.
- **The first change of wallpaper** on the VMware VM (1280×800 and 2560×1440, shader caches off): 59–60 frames a second and waits of 19–24 ms at most,
  except for two single waits of about 100 ms in one run, which did not come back in eight more changes. The virtual card has no timer, so its own time is unknown.

What the other effects cost a graphics card is in [seseragi/effects/README.md](seseragi/effects/README.md).

### Drawn by the processor alone

[seseragi/bench.qml](seseragi/bench.qml) on the test desktop (llvmpipe, 12 processors), one frame:

| | 1080p: average, slowest twentieth | 1440p |
| --- | --- | --- |
| nothing moving | 16.0 ms | |
| the wallpaper ripple over the whole screen | 16.2 and 20.1 ms | 16.7 and 21.6 ms |

### Beside the first port, with Waybar and eww

In a virtual machine where the processor draws everything, xmonad on River:

| | First port | Now |
| --- | --- | --- |
| xmonad back after a crash | 529 ms, workspaces lost | about 30 ms, workspaces kept |
| Bar, notices, wallpaper, clipboard or idle lock killed | not restarted | back in 0.2 seconds or less |
| Programs started by an idle desktop in 40 s | 412 | 0 |
| Processes | 54 | 24 |
| Launcher on the screen | 58 to 66 ms | about 35 ms |
| First terminal after login | 170 ms | 525 ms, once, for the blur |
| Every other terminal | 97 to 123 ms | 103 to 146 ms |
| Memory, two terminals open | 889 MB | 944 MB |

An idle desktop drew one frame a minute there, for the clock, which took 0.36 seconds of processor time.

### See it on your own machine

Start the island with `ISLAND_FRAMES=1`. After each motion the bar shows the frames a second, the longest wait between two frames, and how many
waits were longer than one and a half frames. It also times the wallpaper's window, and shows how long the springs' clock stood still. Creating a panel takes
0 to 5 ms, so the first frames after opening one wait for drawing, not for the panel.

## Two screens

24 December 2026, the VMware VM fullscreen on two monitors, one above the other, 2048×1152 points each, 60 Hz, xmonad on Minato.

- Each has its own bar, wallpaper and workspace; focus and windows go between them with the keys. Theme, left bar and panels follow on both.
- The bubbles open on the screen with the focus, at 60 frames a second, and the other screen does not change. The splash of an accent is one ring that runs from one
  screen into the other, 59 frames in 0.98 s.
- One screen unplugged and plugged in again while in use: no window is lost, and the screen comes back with its own workspace. It comes back to the right of the first;
  kanshi can keep another arrangement (`~/.config/kanshi/own`).
- **Fixed since, and not checked again in the VM:** a tile dropped on an empty screen did not move there, and a floating window dropped at an edge of the
  other screen was placed by the size of the first. The check `w-moves screens` covers both, without a screen.
- **Not tried:** a real click there (VMware sends none to a VM in the background), different scales, more than 60 Hz, niri and Hyprland on two screens.

## Colours in other programs

The accent chosen with M-C-a reaches every open program that uses the theme's colours. The island runs `watari theme accent #rrggbb` whenever it
changes; `watari/src/accent.rs` says how each program is told. In Ghostty it is colour 13 (bright magenta), so the prompt, fish, fzf, yazi, atuin,
television, fastfetch and delta follow by themselves. `tests/check/accents` opens each program (all but delta), changes the accent twice and then the theme,
and measures the colours in the same window.

What does not follow at once:

- **lazygit** changes when its window next gets the focus.
- **television** follows the accent at once, but keeps the text colours of the theme it was opened in until you open it again.
- **An open libadwaita (GTK 4) window** is told only which of GNOME's nine accents is nearest, so maroon shows as red, sky as teal and sapphire as blue until
  you open it again. Of the theme it follows only dark or light.
- **xmonad's tab bars, niri's tab indicator and Hyprland's group bar** have the theme's own tab colour, not the accent.
- **Qt 6 programs** take a colour scheme that Watari writes for qt6ct, with the accent in it. An open program with Qt widgets follows about three seconds later,
  one in QML alone when you next open it. Qt 5 programs and KDE's own colour schemes are not covered.

How it gets there:

- **GTK programs** take the theme from `gtk-4.0/gtk.css` (unless you have your own) and from a GTK theme `xw-1` or `xw-2` in
  `~/.local/share/themes`, based on adw-gtk3. Watari writes the two in turn, because a program reads a theme again only when the name is new.
  `tests/check/programs` opens a GTK 4 and a GTK 3 window under each theme and measures them.
- **The pointer** is drawn by Watari for each theme and accent (`watari/src/pointer`), and the desktop, GTK and new programs get its name.
  An open program that loaded its pointer from a file keeps the old one, as X11 programs do. `tests/check/w-pointer` compares the screen with the
  pointer's file pixel for pixel, on xmonad, niri and Hyprland. Not tried: Chromium and Firefox. `tests/check/follow` opens qt6ct, goes through all four themes and measures them and the pointer, on Minato
  without a screen.
- **The desktop portal:** the checks run without one. In a VM with its own graphics (22 December, without Qt programs) an open GTK 4 window followed the accent through it. Only
  GNOME's portal passes the accent on, so the folder `portals` makes it answer for settings on xmonad and Hyprland; niri's own package does the same.

## Differs from X11

- **Names:** a Wayland window has one name (its app id) and a title. appName, className and resource all return the app id. There is no window role, window
  type or other property to match on.
- **Urgency:** a window can ask for attention with the bell or by asking to be activated.
- **After a crash:** xmonad restarts by itself with every window in its place, as after M-q.
- **Menus inside programs:** picom slid them down; here they open without an animation.
- **Right-click menu:** the launcher, without jgmenu's submenus.
- **xmobar, dzen2 and trayer** are X11 programs. The island takes their place.
- **Hiding the pointer (unclutter):** Minato does it by itself while only keys are used.
- **Two keys:** `M-s-m` and `M-s-x` were not valid key names. The man page and xmonad prompts are on `M-M1-m` and `M-M1-x`.

**Missing from the modules.** Every contrib module that upstream builds is here. These functions are missing, as they only make sense on X11:
`Prompt.mkUnmanagedWindow`, `WindowProperties.getProp32(s)`, `WindowState.setWindowProperty`, `XSelection.getSelectionNamed`, the internals of
DebugEvents, and the types of the old X fonts.

## Needs real hardware

None of this has been tried:

- **Graphics:** Intel's and AMD's drivers; plugging in real monitors; how much power it takes on a laptop.
- **Sleep and idle:** waking from suspend (the rented PC went to sleep and did not wake, with this desktop or without it); turning the screens off when idle (wlopm and real outputs); the idle times on battery; logind letting the island block sleep
  while the lock fails (the check uses a stand-in for systemd-inhibit, as the test machine has no seat).
- **Passwords:** the polkit prompt (the test desktop has no login session that polkit knows). The login was tested with the right password, and so was the lock, by hand
  in the VMware VM on 27 December 2026: it refused a wrong one and opened with the right one. So it did on the RTX 4060 Ti beside the Core i5-11400, on all three desktops.
- **Keys:** the repeat rate, and the two-in-one keys.
- **The rest of a laptop:** sound, Wi-Fi, Bluetooth, battery, brightness. And Spotify.

## Not tested

- **Minato in daily use**, and on a PC that is not a virtual machine.
- **keyd running after `setup.sh keys`:** no machine that runs these checks has systemd to start it.
- **The widgets** with a real calendar, player, chat program, headset or network; night light with gammastep itself on a real screen; the widgets on niri and
  Hyprland, except where a check says so; clicks on Today, the notices, the launcher and all of the control centre but its themes, which were tested with keys only.
- **Exchange rates and the clocks of other places:** they need the network.
- **Less motion, by eye**, and a real password question in the panels that flow.
