<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/art/banner-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="docs/art/banner-light.png">
    <img alt="Kazahana, xmonad on Wayland: a round white bird on a branch, beside a full moon." src="docs/art/banner-dark.png">
  </picture>
</p>

<div align="center">

# Kazahana: xmonad on Wayland

[![The newest version](https://img.shields.io/github/v/release/NeshHari/Kazahana?style=flat-square&labelColor=2a2438&label=version&color=f5a9c0)](https://github.com/NeshHari/Kazahana/releases) [![For Arch Linux on x86_64 and ARM](https://img.shields.io/badge/Arch_Linux-x86__64_%7C_ARM-89b4fa?style=flat-square&labelColor=2a2438&logo=archlinux&logoColor=89b4fa)](#install) [![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0-a6e3a1?style=flat-square&labelColor=2a2438)](LICENSE)

**A Wayland desktop for Arch Linux: the real xmonad on Minato, a compositor written for it in Rust, with one desktop shell for the bar, launcher, notices and lock.**

**Switch to niri or Hyprland without logging out.**<br>What runs in your terminals keeps running: an editor with unsaved text, a build, an SSH session.<br>Other programs are closed and opened again in their places.<br>On an RTX 5060, with three terminals open, that takes 1.6 to 1.8 seconds. [How it works](docs/WINDOWS.md#more-than-one-desktop)

<a href="https://neshhari.github.io/Kazahana/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/art/button-website-dark.svg"><source media="(prefers-color-scheme: light)" srcset="docs/art/button-website-light.svg"><img alt="Visit the website" src="docs/art/button-website-dark.svg" height="44"></picture></a>&nbsp;&nbsp;<a href="https://neshhari.github.io/Kazahana/#tiling"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/art/button-tiling-dark.svg"><source media="(prefers-color-scheme: light)" srcset="docs/art/button-tiling-light.svg"><img alt="Try the tiling in your browser" src="docs/art/button-tiling-dark.svg" height="44"></picture></a>

[What sets it apart](#what-sets-it-apart) · [Install](#install) · [Ten keys](#ten-keys) · [What is tested](#what-is-tested-and-what-is-not) · [Read on](#where-to-read-on)

</div>

<p align="center">
  <a href="https://youtu.be/0Meyd-hpcOI"><img alt="The film: a round white bird looks over the rim of a soap bubble. This picture leads to YouTube." src="docs/art/film.jpg"></a><br>
  <a href="https://youtu.be/0Meyd-hpcOI"><b>Watch the film on YouTube</b></a>, with sound
</p>

| The wallpapers, each in a soap bubble | A new accent bursts over the desktop |
| --- | --- |
| ![A row of soap bubbles over the dimmed desktop, each with a wallpaper in it, the largest in the middle](docs/shots/dark-bubbles.webp) | ![A glossy pink drop bursting in the middle of the screen](docs/shots/dark-splash.webp) |
| **The theme [Ukiyo](https://github.com/NeshHari/ukiyo), with a ring that moves to the music** | **The lock, with the bird in the wallpaper** |
| ![A blue ring of fluid round a full moon in a window, beside yazi and a terminal](docs/shots/ukiyo-desktop.webp) | ![The lock screen by day: a small white bird on a branch in blossom, under a red sun](docs/shots/ukiyo-light-lock.webp) |

Unretouched screenshots from 26 December 2026. [More themes and panels](docs/LOOKS.md). **Kazahana** (風花) means snowflakes carried down from a clear sky.

**Like what you see?** Give Enaga the bird a star at the top of this page ⭐ It helps other people find Kazahana.

I'm a software and Linux infrastructure engineer, and I use Claude to build Kazahana faster: I design it, Claude writes the code, and I test what comes out and send back what isn't good enough. [How it was made](#how-it-was-made)

**To try it,** clone this repository and run `./setup.sh` on an installed Arch. It asks which desktops and programs you want, then installs packages, builds the desktop and links its dotfiles into your home folder, in about half an hour. `./setup.sh remove` uninstalls it. **You need** Arch Linux on x86_64 or ARM, `sudo`, a 1.4 GB download and 11.0 GB of room. [The steps](#install)

## What sets it apart

- **Three desktops, and you stay logged in.** A Wayland window cannot move to another compositor. So Watari closes the windows, starts the other desktop and opens them again, in the same folder and on the same workspace. A small process holds each shell, so what runs in it carries on. The bar, the themes and the main keys are the same on xmonad, niri and Hyprland. [Umbriel](https://docs.noctalia.dev/umbriel/) is planned next. [Moving between them](docs/WINDOWS.md#more-than-one-desktop)
- **It is xmonad itself,** with xmonad-contrib and a config in Haskell. If it crashes, it starts again, and your windows are still on their workspaces. [How it is built](docs/XMONAD.md)
- **A compositor written for it.** xmonad decides where the windows go. Minato, in Rust, draws and moves them, with round corners, shadows and blur. X11 programs run through `xwayland-satellite`. [Minato](minato/README.md)
- **A fluid motion engine.** Change your mind halfway, and a window or panel goes on from where it is, at the speed it had. The island's panels run together where they touch, and tear when they part. [Seseragi](seseragi/README.md)
- **One dynamic island for the rest,** written for [Quickshell](https://quickshell.org). It is a small pill until you open it, and also holds the calendar, music, clipboard, wallpapers and screenshots you can draw on. [The island](docs/ISLAND.md)
- **Four themes, each dark and light:** Catppuccin, Rosé Pine, Gruvbox Material and Ukiyo. Open programs and the mouse pointers change with them. [Themes, accents and pointers](docs/LOOKS.md)
- **Ukiyo, a palette of my own,** after Japanese woodblock prints. You can use it without this desktop: [its repository](https://github.com/NeshHari/ukiyo) has files for Neovim, Vim, Helix, Ghostty, kitty, tmux and many more programs, and [its website](https://neshhari.github.io/ukiyo/) shows all the colours.
- **Wallpapers that move, then stop.** Four scenes are drawn by shaders, two for each theme. They move when you do something, are still again within six seconds, and then draw no frames. [Wallpapers](docs/LOOKS.md#themes-accents-and-living-wallpapers)
- **No account, no telemetry.** [What leaves your computer, and what stays on it](docs/PRIVACY.md)

The setup script is for Arch Linux. The island, the scratchpad, the engines for motion and sound, and the wallpapers [can also be used alone](docs/PARTS.md), and Minato together with its xmonad.

## What is tested, and what is not

| | |
| --- | --- |
| **Graphics cards and processors** | GTX 1660 Super (Xeon W-2133), RTX 4060 Ti (Core i5-11400), RTX 4060 Ti (Ryzen 9 3900X), RTX 5060 (Ryzen 9 3950X), RTX 5060 (Ryzen 9 5950X), RTX 5060 (EPYC 7K62), RTX 5060 Ti (Ryzen 9 9950X), RTX 5070 (Ryzen 9 5900XT). With NVIDIA's own driver, at 1440p and 144 Hz, the GTX at 60. Each was rented and passed through to a virtual machine, with a virtual monitor on its HDMI output |
| **A long run** | 100 minutes of ordinary use by a script, on xmonad and the RTX 5070: 143 rounds of windows, panels, searches, themes, wallpapers and locking, without a crash or a restart |
| **The lock** | its program killed ten times on each of the three desktops, with the Core i5. No recorded frame shows a window |
| **Installing** | `setup.sh` from beginning to end on a fresh Arch (x86_64), on the seven machines with an RTX card. With the Core i5 it was also removed, installed again and updated |
| **Monitors** | two real ones, one above the other, at 60 Hz, from a virtual machine on a Mac |
| **By hand** | the whole desktop, in virtual machines on ARM |
| **Automatic checks** | xmonad on Minato (`minato/check`) and the island (`tests/check/run`), all without a screen |
| **Not yet** | AMD or Intel graphics, a monitor plugged into a real card, a PC that is not a virtual machine, a laptop, a touchpad, waking from sleep, and long-term use |

The rented machines ran niri 26.04. niri 26.12 was tested on 30 December, in the virtual machine on the Mac.

On the RTX 5060 Ti at 144 Hz, 20 of 23,546 frames took longer than one and a half refreshes. At idle the whole desktop uses 0.05% CPU, in a virtual machine with four cores. [WAYLAND-STATUS.md](WAYLAND-STATUS.md) says what was tried, where and how, with [the numbers](WAYLAND-STATUS.md#in-short).

The lock, the commands it runs, its files, the network and the signed updates had a check of their own before this version. [docs/security.md](docs/security.md) says what was checked, how, with what result, and what was not.

## How it was made

I'm a software and Linux infrastructure engineer, and I use Claude (Anthropic's AI, in Claude Code) to build Kazahana faster. It writes the code, the checks and the docs to my design. I test what comes out and send back what isn't good enough. Other models, mostly GPT-6.3 Astra and Gemini, checked parts of it and wrote small ones.

The xmonad config grew out of the X11 starter kit that I began in 2022 ([where it came from](#where-it-came-from)). The rest, apart from [what others made](THIRD-PARTY.md), was made in December 2026. I decided what it is and how it looks, moves and sounds, tried it on my own monitors in a virtual machine, and rented eight NVIDIA cards to test it on. The first compositor, a fork of River, made way for Minato, and four sets of fonts and three songs were thrown out.

The artwork and the film's song are code too: shaders draw the wallpapers and the bird, and a program computes every sample. No image or music generator was used.

GPT-6.3 Astra also reviewed parts of the source. All 20 findings of its last round have a fix, which it has not checked. No person from outside has reviewed the code or the lock yet, so read [SECURITY.md](.github/SECURITY.md) before you rely on a locked screen. If you know this field, I'd be glad if you had a look.

It was developed in a private repository and published as one commit, because that history has private addresses in it.

## Install

**You need** Arch Linux or Arch Linux ARM, a network connection and `sudo`. It downloads about 1.4 GB, takes about 11.0 GB on the disk and roughly 20 to 30 minutes on an ordinary PC. Try it in a virtual machine or on a spare computer first.

Clone it without `--depth`, into a folder you will keep. First update the system and install `git`, which a fresh Arch lacks:

```sh
sudo pacman -Syu --needed git
```

Then, once pacman is done (it asks questions, and would take the next lines for answers):

```sh
git clone https://github.com/NeshHari/Kazahana.git ~/kazahana
cd ~/kazahana
./setup.sh
```

It asks everything at the start: which desktops and programs you want, and your password. It says what it will install, how much room that takes and about how long. Then it works alone. If something fails or the power goes, run it again and it picks up where it left off. **It never overwrites a settings file in your home folder.** Its last line says how to start the desktop.

NVIDIA, two graphics cards, other keyboard layouts, updates and each step: [docs/INSTALL.md](docs/INSTALL.md).

### Only xmonad: the Starter Kit

```sh
./setup.sh kit
```

The same desktop with xmonad alone, and a config that is made to be changed: a list of where to change what, and small [recipes](docs/XMONAD.md#recipes) that you switch on with two lines. It is built from their own repositories at their newest, with the port to Wayland that mgsloan and code-affinity began: xmonad 0.18.1, xmonad-contrib 0.18.2 and xmonad-extras 0.17.3. If you want another desktop later, `./setup.sh with niri` adds niri 26.12 and `./setup.sh with hyprland` Hyprland 0.57.2.

### How to go back

- **To uninstall:** log out, log in on a text console, go into the folder and run `./setup.sh remove`. It says what it will do, asks once, and names what stays.
- **The login screen does not let you in:** Ctrl+Alt+F2 is a text console. Log in there and run `sudo systemctl disable greetd`.
- **Something else is wrong:** `watari doctor` says what, and how to fix it.

## Ten keys

Super is the Windows key, or Cmd.

| Keys | What happens |
| --- | --- |
| Super+P | open anything: programs, windows, files, sums, emoji, every command |
| Super+Return | a terminal |
| Super+C | close the window |
| Super+Tab | the next window |
| Super+Space | the next layout |
| Super+1 to 5 | go to that workspace; with Shift, send the window there |
| Super+O | all workspaces at once |
| Super+I | the control centre: Wi-Fi, sound, themes, accents, ways to leave |
| Super+Shift+W | choose a wallpaper |
| Super+Shift+/ | all the keys |

Escape closes whatever the island has opened. New to desktops like this? Read [the first hour](docs/FIRST-HOUR.md).

## Where to read on

<p align="center">
  <a href="https://neshhari.github.io/Kazahana/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/art/website-dark.webp"><source media="(prefers-color-scheme: light)" srcset="docs/art/website-light.webp"><img alt="The front page of the website: a small white bird with snow on its head sits on the name Kazahana, over moving waves and a raked garden." src="docs/art/website-dark.webp"></picture></a><br>
  <a href="https://neshhari.github.io/Kazahana/"><b>neshhari.github.io/Kazahana</b></a> has a page for every part, and its windows and wallpapers move under your mouse.
</p>

Or read on here:

| Page | What is in it |
| --- | --- |
| [The first hour](docs/FIRST-HOUR.md) | the keys for the first day, and what to do when something looks stuck |
| [All keys](keys/KEYS.md) | for xmonad, niri and Hyprland, side by side |
| [The island](docs/ISLAND.md) | launcher, calendar, music, weather, the bar, sounds, the lock and the login |
| [Files, clipboard, screenshots](docs/FILES.md) | finding files, making them smaller, drawing on screenshots, recording the screen |
| [Windows and desktops](docs/WINDOWS.md) | workspaces, dragging, deep focus, screens, moving to niri and Hyprland, crashes |
| [Looks](docs/LOOKS.md) | more pictures, themes, accents, wallpapers, pointers |
| [Terminal and scratchpad](docs/TERMINAL.md) | Ghostty, and Utakata, which does sums as you write |
| [The parts and their names](docs/PARTS.md) | what each part is, and how to use one alone |
| [How it works](docs/ARCHITECTURE.md) | your own settings, and how to add a widget, a key or a theme |
| [The xmonad config](docs/XMONAD.md) | how to add to it, and which parts of xmonad-contrib work. [Commands for scripts](docs/COMMANDS.md) |

## Licences

Copyright (C) 2026 NeshHari. Code is [GPL-3.0-or-later](LICENSE); [patches](patches/LICENSE) and [xmonad](xmonad/LICENSE) are BSD-3-Clause; still wallpapers, banners and screenshots are [CC BY-SA 4.0](wallpapers/LICENSE). The name, logo and snow-fairy bird mascot (Enaga) stay reserved, though screenshots, articles and videos, paid ones too, are welcome with credit and a link: [BRANDING.md](BRANDING.md).

What others made keeps its own licence: [THIRD-PARTY.md](THIRD-PARTY.md). The full list, part by part: [docs/LICENSING.md](docs/LICENSING.md).

## Credits

Thank you to those who make [xmonad](https://github.com/xmonad/xmonad) and xmonad-contrib, to code-affinity and mgsloan for their Wayland forks, and to [River](https://codeberg.org/river/river), [Smithay](https://github.com/Smithay/smithay), [Quickshell](https://quickshell.org), [niri](https://github.com/niri-wm/niri), [Hyprland](https://hypr.land), [Catppuccin](https://github.com/catppuccin/catppuccin), [Rosé Pine](https://github.com/rose-pine/palette), [Gruvbox Material](https://github.com/sainnhe/gruvbox-material) and [Ghostty](https://ghostty.org). Weather data by [Open-Meteo](https://open-meteo.com/), under CC BY 4.0. Many ideas came from desktops and programs that others have shown: [all of them, by name](docs/CREDITS.md).

## Where it came from

This repo grew out of the [XMonad Starter Kit](https://github.com/NeshHari/Kazahana/tree/x11) for X11. Its xmonad config is the root of the one here; nothing of its X11 parts is left. If you use that kit, [this page](docs/FROM-X11.md) says what stays the same, which keys changed and how to keep the old one.

Kazahana is free. If you'd like to go further than a star, you can [buy Enaga a coffee](https://ko-fi.com/neshhari) or [sponsor it on GitHub](https://github.com/sponsors/NeshHari).
