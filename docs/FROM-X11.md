# You had the XMonad Starter Kit

Welcome back. Kazahana grew out of that kit, so your fingers know most of it already. What is new is everything around xmonad: it runs on
Wayland, and one shell, the island, does what a dozen programs did before.

**The new kit** is `./setup.sh kit`: Kazahana with xmonad as its only desktop, and a config that is made to be changed. [The config](XMONAD.md)
says where to change what.

Nobody takes your X11 kit away. It stays whole on its branch, `x11`, and its last state has the tag `x11-last`. Nothing here changes a
desktop that you already run.

**Look first, change over later.** This is the first release, so try it in a virtual machine or on a spare computer before you change over.
[WAYLAND-STATUS.md](../WAYLAND-STATUS.md) says what was tried and what was not.

## What is the same

- Nearly every key, and the way keys are written: M is Super, S Shift, C Ctrl, M1 Alt.
- xmonad and xmonad-contrib, with a config in Haskell. M-q builds it and starts it again.
- Super as the main key, five workspaces from `one` to `five`, and focus that does not follow the mouse.
- Tall, the keys for BSP, and windows grouped into tabs inside a layout. M-Space goes from Tall to BSP and Tabs, no longer to Float and Full.
- Window swallowing, the search keys (M-s), going to a window by its letter (M-g) or closing it (M-x), the small terminal (M-t).
- Catppuccin Mocha, as the first of the [themes](LOOKS.md#themes-accents-and-living-wallpapers).

## What has another key

All keys are in [keys/KEYS.md](../keys/KEYS.md), and M-S-/ shows them on the desktop. These are the ones that will surprise you:

| Keys | In the kit | Here |
| --- | --- | --- |
| M-h, M-l | narrower, wider | focus the window on the left, on the right. For the width: M-S-h, M-S-l |
| M-f | the layout Full | maximise this window, and back. M-S-f is fullscreen |
| M-p, M-y, M1-Tab | rofi: programs, copied texts, windows | the same three, in the island |
| M-S-q | a prompt, then out | the island asks, then out |
| M-C-g | glava | go to a program. The music's ring is M-C-r |
| M-S-t | put a floating window back | the same, and float one that is tiled |
| M-S-w | send the window to screen 1 | wallpapers |
| `M-s-m`, `M-s-x` in its config | manual pages, everything xmonad can do | M-M1-m, M-M1-x |
| C-Print | the whole screen, saved | a window or a part, saved at once |
| M-M1-C-arrows, M-M1-j, M-M1-k | more ways to change the splits of BSP | nothing. M-M1-arrows, M-M1-Return and M-M1-r are the same |
| M and the right button | jgmenu | the island's menu |
| M and the left button | float the window and move it | drag the tile to another place |

## What is gone, and what replaces it

| In the kit | Here |
| --- | --- |
| picom | [Minato](../minato/README.md), the compositor of this repo: blur, corners, shadows, fluid motion |
| rofi, greenclip, jgmenu | the island: launcher, clipboard, menu |
| eww, polybar | the island and its bar |
| dunst | the island |
| betterlockscreen | the island's lock |
| feh, feh-blur | the island's wallpapers, still or living |
| flameshot, scrot | the island: Print, S-Print, C-Print |
| polkit-gnome | the island asks for the password |
| autorandr | [kanshi](INSTALL.md#keyboard-graphics-cards-and-screens), and `watari screens` |
| unclutter | Minato hides the pointer while only keys are used |
| xcape, xmodmap | keyd, with `./setup.sh keys` |
| glava | Uneri, M-C-r |
| kitty, alacritty | Ghostty |
| lf | yazi, or the island's files |
| startx and `.xinitrc` | the login screen, or `watari run` from a text console |
| stow by hand | `./setup.sh dotfiles`, which uses stow too |

fish, starship, Neovim with lazy, bat, btop and lazygit are still here, with other settings. The last four come only with
`./setup.sh demo`. Not part of Kazahana: easyeffects, cava, Thunar, lxappearance, nightTab, and the looks for Spotify and Discord. The
programs among them still work; Kazahana just does not set them up. xmonad still starts easyeffects if it is installed.

## Bringing your own xmonad.hs

1. **Your keys** go to [keys/keys.toml](../keys/keys.toml), or for simple ones to `~/.config/keys/own.toml`, which no update touches. Then
   run `python3 keys/build` for the first, `python3 keys/build --own` for the second, and press M-q.
2. **Your own code** becomes a part: one module and two lines in `xmonad.hs`. [docs/XMONAD.md](XMONAD.md#adding-a-thing) shows one.
3. **Your window rules** need another look. A Wayland window has one name, its app id, where X11 had two: `className`, `appName` and
   `resource` all give that one. There is no `xprop`; install `wlrctl`, and `wlrctl toplevel list` shows the names. A window's role
   and type do not exist; `isDialog` still works, for windows that have a parent.
4. **What you started at login** goes to `~/.config/watari/parts`. [docs/ARCHITECTURE.md](ARCHITECTURE.md) says how.
5. **From xmonad-contrib** nearly everything works. [The list](XMONAD.md#xmonad-contrib-on-wayland) says what does not, module by module. Prompts
   work. xmobar, dzen2 and trayer are for X11.

A mistake costs nothing: M-q says which line it is in, and the old config keeps running.

## Keeping both

**On one account they do not fit side by side.** Both want `~/.config/xmonad`, `~/.local/bin/xmonad` and the configs of fish, starship,
Neovim, bat, btop and lazygit. `setup.sh` overwrites none of them: it stops and names what is in the way, or moves it aside if you say so.

So take one of these:

- **A virtual machine** to look first. [Installing it](INSTALL.md) says what it needs; on VMware, take the step `vmware` too.
- **A second account** on the same machine. The kit stays in yours, Kazahana goes into the new one. The packages of both can be installed
  together, except the login screen, which `setup.sh` sets up for all accounts. Nobody has tried this one yet, so have a way back.
- **Change over for good.** The kit linked its settings out of the folder `starter_kit_dots`. In that folder, `stow -D` and the names of
  its folders take the links away again. The folder stays, and `stow` with the same names brings them back.

**To get the kit itself, today or in two years:** `git clone -b x11` and the address of this repo. A clone that you made before the change
still runs. Don't `git pull` on its `main`, because `main` begins anew here: git will refuse, or, if you told it to always rebase, may swap
the kit for Kazahana. To keep it up to date, `git fetch`, then `git switch x11`.

Something missing that you used every day? Open an issue and say what it was for.
