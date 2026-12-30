# Windows, workspaces and desktops

(M is Super, the Windows key or Cmd; S is Shift, C Ctrl and M1 Alt.)

## Windows and workspaces

**Place a window by keys**, on xmonad: M-C and an arrow puts it on that half of the screen, again on two thirds, again on a third. M-C-m moves and resizes it. M-S-v shows it on every workspace, and M-S-x lists what else you can do with it.

**Go to a window**, on every desktop: **M-;** goes to the window you were in before, on whatever workspace, and again goes back. **M-'** goes to the one that asks for attention. **M-0** goes to the next empty workspace, and **M-S-0** takes the window there.

**Put a window away**, on xmonad: with **M--** it stays open, the others take its room, and M-j skips it. **M-=** brings the last one back; you can also pick it in the island.

**Name a workspace**, on xmonad: press M-C-p and write a name, and you are there. M-C-o gives a workspace a folder and keeps its programs as a project. M-C-s and a letter opens a scratchpad, M-C-g and a letter goes to a program or starts it, and the island shows the letters. Scripts can do the same: [docs/COMMANDS.md](COMMANDS.md).

**Three fingers up or down** on a touchpad go to the next or the previous workspace, and the windows follow your fingers.

**Close the lid of a laptop** while another screen is connected, and its own screen is switched off and leaves its place to that one. Open it, and both are there again. Without another screen the computer goes to sleep.

**With two screens** the island opens on the one in use: where the focus is. A click on a window, on the wallpaper or on the bar of the other screen makes that one the screen in use, and closes what is open on the first. With M-Right and M-Left an open panel comes along. On xmonad a monitor that was switched off comes back to its place, with its workspace, also when it was the left one.

**Hold Super and drag a tile** on xmonad. After six pixels it lifts into a bubble, and an outline marks where it will land. Release to swap the two windows, or press Escape to send it home. The bubble keeps the speed of your hand, slows down, sinks onto its place and spreads out into the window, which you can use at once. Floating windows just move. M-S-j and M-S-k swap from the keyboard, and an arrow shows the direction.

With "Less motion" the bubble does not swing, fall or spread.

The bubble shows a picture of the tile taken with `grim`, which stays in memory only while you drag. The layout does not change until you release.

**The xmonad config is a list of parts**, one small module each. If one fails, you are told once and the others go on. After M-q or a crash all windows, layouts and tabs are where they were. [docs/XMONAD.md](XMONAD.md) says how it is built, how to add to it, and which parts of xmonad-contrib work on Wayland.

## Deep focus

**M-C-f** (on xmonad also M-C and a click on a window) brings one window to the middle at 80% of the screen. The other windows and the bar step aside, and the wallpaper goes soft, a little darker and grainy. M-C-f again puts everything back into the tiles. M-j and M-k bring the next or the previous window forward instead. M-C-= and M-C-- (on xmonad also M-C and the wheel) make it bigger and smaller. [Watari](../watari/src/focus.rs) keeps the settings:

```sh
watari focus size 70     # of the screen, 40 to 100
watari focus blur 40     # of the wallpaper, 0 to 100; at 0 it stays sharp
watari focus grain 0     # none
watari focus reset       # 80, 60, 30
```

| Dark | Light |
| --- | --- |
| ![Deep focus in the dark theme: one window with Neovim in the middle of the screen, the wallpaper behind it soft, dark and grainy, the bar gone](shots/dark-focus.webp) | ![Deep focus in the light theme: one window in the middle of the screen, the wallpaper behind it soft, the bar gone](shots/light-focus.webp) |

On the way in, three sliders for window size, blur and grain rise from the bottom edge for a few seconds, then shrink to a short line. Move the pointer to the bottom edge to bring them back. **M-C-S-f** opens them in the island, for the keyboard: choose with ↑ ↓ and adjust with ← →, or drag or scroll. Hold Shift for 1% steps. Home and End go to the limits. Escape closes the panel and keeps your changes. In the launcher (M-p) it is “Adjust deep focus”.

## Every screen

**Things are about the same size on every screen**, from 1080p to 4K, and on every desktop: Watari sets each screen's scale from its resolution and its physical size, also when you plug one in. To change it, use "Size of everything" in the settings (M-M1-,). A new size is only tried: if you do not press Enter within 12 seconds, the old one is back, so a screen you can no longer read mends itself. In a terminal, `watari screens` shows the scales, `watari screens DP-1 1.25` sets one yourself (or the nearest that gives whole pixels on that screen), and `watari screens DP-1 auto` goes back. On xmonad a screen that you unplug and plug in again shows the workspace it had.

## More than one desktop

[Watari](../watari) starts the desktop, and moves between xmonad, [niri](../niri/.config/niri/config.kdl) and [Hyprland](../hypr/.config/hypr/hyprland.lua) without logging out. Each has the island, the same colours and mostly the same keys.

![niri with the same island: Neovim and btop in two columns](shots/dark-niri.webp)

| Keys            | What happens                                                                                                  |
| --------------- | ------------------------------------------------------------------------------------------------------------- |
| M-d             | the island shows the desktops; Enter moves there                                                             |
| M-C-1, M-C-2, M-C-3 | moves to xmonad, niri or Hyprland                                                                         |
| M-\`            | niri live in a window over this desktop (on niri, xmonad); M-S-Escape puts it away, and everything in it keeps running |

**Moving with M-C-1 to 3 restarts your programs, but what runs in a terminal keeps running.** A program on Wayland belongs to the compositor it started on, so Watari closes every window and opens it again on the other side, in the same folder and on the same workspace. A build, an ssh, an editor with unsaved text: each stays in its terminal, whose new window shows what the old one did ([how](../watari/README.md#terminals-that-keep-running)). If a program wants to ask you about a file first, nothing moves. Files has all its windows in one program, so of several only the first comes back; a browser opens its others itself. `watari doctor` says what is missing on this machine, and `watari timeline` where the time went.

**The live window (M-\`) closes nothing**, and works from each of the three. While it is in front it gets every key except M-S-Escape. Nobody has tried Hyprland live over niri, which needs a graphics card, or xmonad live over Hyprland.

`watari shell nu`, or fish, zsh or bash, sets the shell of new terminals. The login shell of your account stays the same, so a broken shell cannot lock you out. `watari help` has the rest.

**Your own programs at the start** go into `~/.config/watari/parts`, one `name = command` on a line. You may put `NAME=value` in front, and use `~`, `$HOME`, `&&`, `;` and `|`. If the program is not installed, that line is skipped, and `watari doctor` names it. The doctor also finds a disk that is full or read-only, sound that does not work, a Quickshell, niri or Hyprland that is installed but does not start, and an island that hangs. The commands it suggests can be run as they are.

## When something crashes

| What ends                  | What happens                                                                                                  |
| -------------------------- | ------------------------------------------------------------------------------------------------------------- |
| xmonad                     | it is back at once, with every window on its workspace                                                        |
| the island, kanshi, the clipboard | they start again by themselves (`watari parts` and shell.sh see to it)                                 |
| Watari                     | it is back within a second, and takes over the desktop as it is, with its windows. After five crashes in a row the desktop goes on without it: moving to another one then needs a new login |
| the lock                   | the screen stays locked, and the lock starts again (Minato does that; on niri and Hyprland lock.sh)           |
| the desktop itself         | it starts again (a small guard process does that for Minato, Watari for the others), but the open programs are lost. If Minato was locked, it comes back locked. After four crashes in a row that Watari sees, it starts another desktop |
