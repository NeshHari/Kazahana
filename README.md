# XMonad Starter Kit

A finished xmonad desktop for X11, in Catppuccin Mocha. It has topic spaces, eww
widgets, polybar, tabs inside layouts, and keys for everything. It installs itself
on Arch Linux and NixOS.

**[Read the docs, and try the desktop in your browser](https://neshhari.github.io/xmonad-docs/)**

![The desktop with notifications, launcher and calendar open](images/widgets.jpg)

## Install

On Arch Linux, with `paru` or `yay`:

```sh
git clone -b x11 https://github.com/NeshHari/Kazahana.git ~/xmonad-kit
~/xmonad-kit/setup.sh
startx
```

On NixOS, add the flake input `github:NeshHari/Kazahana/x11` and its module
`nixosModules.default` to your system, rebuild, and run the same `setup.sh`. There
it only makes the links.

The script never overwrites a file of yours. If one is in the way, it stops and
names it. [More about installing](https://neshhari.github.io/xmonad-docs/)

## What is in it

| | |
| --- | --- |
| Window manager | [xmonad](https://xmonad.org) 0.18.1 with xmonad-contrib 0.18.2 |
| Bars and widgets | [eww](https://github.com/elkowar/eww), [polybar](https://github.com/polybar/polybar) |
| Launcher and menu | [rofi](https://github.com/davatorium/rofi), [jgmenu](https://github.com/jgmenu/jgmenu) |
| Compositor | [picom](https://github.com/yshui/picom) 12 or later |
| Notifications | [dunst](https://dunst-project.org) |
| Terminal and shell | [kitty](https://sw.kovidgoyal.net/kitty/), [fish](https://fishshell.com), [starship](https://starship.rs) |
| Music | [cava](https://github.com/karlstav/cava), [GLava](https://github.com/jarcode-foss/glava) |

The configs for Neovim, lf, spicetify and BetterDiscord are from 2023 and not tested
with current versions. The script leaves them out unless you name them.

## License

[MIT](LICENSE). Some files come from other projects and keep their own license, see
[THIRD-PARTY.md](THIRD-PARTY.md).

I no longer maintain this kit. What I build now, for Wayland, is
[Kazahana](https://github.com/NeshHari/Kazahana), on the main branch.
