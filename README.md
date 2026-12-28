<p align="center">
  <img src="images/banner.webp" width="900" alt="XMonad Starter Kit">
</p>

<p align="center">
  A finished xmonad desktop for X11, in Catppuccin Mocha. It has topic spaces, eww widgets,
  polybar, tabs inside layouts, and keys for everything. It installs itself on Arch Linux and NixOS.
</p>

<p align="center">
  <b><a href="https://neshhari.github.io/xmonad-docs/">Read the docs, and try the desktop in your browser</a></b>
</p>

<p align="center">
  <a href="https://neshhari.github.io/xmonad-docs/install.html"><img src="images/link-install.webp" height="40" alt="Install"></a>
  <a href="https://neshhari.github.io/xmonad-docs/topics.html"><img src="images/link-topics.webp" height="40" alt="Topic spaces"></a>
  <a href="https://neshhari.github.io/xmonad-docs/layouts.html"><img src="images/link-layouts.webp" height="40" alt="Layouts"></a>
  <a href="https://neshhari.github.io/xmonad-docs/keys.html"><img src="images/link-keys.webp" height="40" alt="Keys"></a>
  <a href="https://neshhari.github.io/xmonad-docs/config.html"><img src="images/link-config.webp" height="40" alt="The xmonad config"></a>
  <a href="https://neshhari.github.io/xmonad-docs/desktop.html"><img src="images/link-desktop.webp" height="40" alt="Bars and widgets"></a>
  <a href="https://neshhari.github.io/xmonad-docs/help.html"><img src="images/link-help.webp" height="40" alt="Haskell and problems"></a>
</p>

<p align="center">
  <a href="https://neshhari.github.io/xmonad-docs/">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="images/desktop-still.webp">
      <img src="images/desktop.webp" width="900" alt="The desktop goes through its topics, changes from Tall to BSP, opens a terminal, and jumps to a window with Easy Motion. Each key is shown as it is pressed.">
    </picture>
  </a>
  <br>
  <sub>The pictures on this page come from the copy of the desktop that runs in your browser.
  <a href="https://neshhari.github.io/xmonad-docs/desktop.html">Here is a screenshot of the kit on X11.</a></sub>
</p>

> [!NOTE]
> I no longer maintain this kit. What I build now, for Wayland, is
> [Kazahana](https://github.com/NeshHari/Kazahana), on the main branch.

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
names it. [More about installing](https://neshhari.github.io/xmonad-docs/install.html)

## Topic spaces

A topic is a workspace that knows what it is for. It has a name, a directory, and an
action that runs when you go there and it is empty.

| Topic | Directory | Starts |
| --- | --- | --- |
| web | `~` | Firefox |
| code | `~/code` | A terminal |
| dots | `~/.config/xmonad` | A terminal |
| music | `~` | Spotify |
| chat | `~` | Discord |

<kbd>M-1</kbd> to <kbd>M-5</kbd> go to them in this order, and <kbd>M-o</kbd> finds one by its
name. <kbd>M</kbd> is the Super key. <kbd>M-Return</kbd> opens a terminal in the directory of the
topic you are on. A new topic is one line in [MyTopics.hs](xmonad/.config/xmonad/lib/Custom/MyTopics.hs).

## Layouts

<p align="center">
  <img src="images/layouts.webp" width="900" alt="Drawings of the six layouts: Tall, BSP, Column, Accordion, Float and Full">
</p>

<kbd>M-Space</kbd> goes to the next layout, <kbd>M-S-Space</kbd> back to the first one. Tall and
BSP are useless on a monitor that stands upright, so you get Column and Accordion there.

Every place in a layout can hold several windows, with tabs on top. <kbd>M-C-l</kbd> pulls the
window on the right into the group of the one you are on.

## Bars and widgets

<p align="center">
  <img src="images/widgets.webp" width="900" alt="The desktop on the forest wallpaper, with the notifications, the song and the calendar open">
</p>

eww draws the bar, the widgets and the notification panel. polybar draws the topics and
the tray. There are two more bars that do not need eww, and you pick one in
[launch.sh](polybar/.config/polybar/launch.sh).

## Wallpapers and colors

<p align="center">
  <a href="wallpapers/wallpapers/dusk.png"><img src="images/dusk.webp" width="32%" alt="dusk: a city in the evening, with a string of lights and a cat"></a>
  <a href="wallpapers/wallpapers/forest.png"><img src="images/forest.webp" width="32%" alt="forest: a lake under a full moon, with fireflies and northern lights"></a>
  <a href="wallpapers/wallpapers/sea.png"><img src="images/sea.webp" width="32%" alt="sea: a red sun and a mountain behind waves"></a>
</p>

These three were drawn for the kit, and they are 30 percent darker while windows are open,
so text on top is easier to read. xmonad, the bars, the terminal, rofi and the widgets all
take their colors from the same palette.

<p align="center">
  <img src="images/colors.webp" width="900" alt="The 14 colors of Catppuccin Mocha">
</p>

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
