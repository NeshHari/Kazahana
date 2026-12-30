# The parts, and how they fit together

Each part has a name and a folder, and can be used without the others unless the table says so.

(M is Super, the Windows key or Cmd; S is Shift, C Ctrl and M1 Alt.)

## Take all of it, or only a piece

All of it is [one setup](INSTALL.md#what-you-need-and-the-first-run) that asks everything at the start. These are the pieces:

| The piece | What it is | Where it lives |
| --- | --- | --- |
| **xmonad on Wayland** | xmonad, xmonad-contrib and xmonad-extras themselves, with their layouts and modules, and our patches that carry them to Wayland | [patches](../patches), and the config in [xmonad](../xmonad/.config/xmonad); [how it is built](XMONAD.md) |
| **Minato** | the compositor beneath it, in Rust: it shows the windows, with fluid motion, round corners, shadows and blur | [minato](../minato) |
| **The island** | bar, launcher, notices, control centre, clipboard, screenshots, wallpapers and the lock, on xmonad, niri and Hyprland alike. It needs [Quickshell](https://quickshell.org), and [Watari](../watari), which moves you between them without logging out | [quickshell](../quickshell/.config/quickshell/island); [what it does](ISLAND.md#the-island) |
| **Seseragi** | the fluid motion engine behind everything that moves: shapes that run together and tear, thick liquids, soap bubbles, and movements that can be reversed halfway. For any program in Qt Quick | [seseragi](../seseragi) |
| **Suikin** | the engine behind everything that sounds: it computes each little drop as it is heard, without a single sound file. For any program, through `watari sounds` or as a Rust library | [suikin](../suikin) |
| **The living wallpapers** | four scenes drawn by shaders, each by night and by day. They stir when you do something, then come to rest | [LivingScene.qml](../seseragi/LivingScene.qml) with [its shaders](../seseragi/shaders); the still ones in [wallpapers](../wallpapers) |
| **The keys** | one file for the keys of every desktop. It writes the bindings of xmonad, niri and Hyprland, and the list on the screen | [keys/keys.toml](../keys/keys.toml) and [keys/build](../keys/build) |

This is a complete example with Seseragi. Save it beside the folder `seseragi` and open it with Qt's own `qml`. A tap opens the pill, and a tap halfway reverses it without a jolt.

```qml
import QtQuick
import "seseragi"

Rectangle {
    id: pill
    property bool open: false
    width: wide.value; height: 40; radius: 20; color: "#e8486f"
    Spring { id: wide; to: pill.open ? 600 : 200; feel: Water.drop }
    TapHandler { onTapped: pill.open = !pill.open }
}
```

## The names

| Name | What the word means | What it is here |
| --- | --- | --- |
| **Onogoro** | the first island, in the Japanese story of how the world was made | the island at the top of the screen; mostly just "the island" |
| **[Minato](../minato)** (港) | a harbour | the compositor beneath xmonad: it shows the windows, and moves them |
| **[Watari](../watari)** (渡り) | a crossing | starts the desktops and moves you between them: `watari` |
| **[Seseragi](../seseragi)** | the murmur of a small stream | the fluid motion engine behind everything that moves |
| **[Suikin](../suikin)** (水琴) | a jar buried in a garden, in which drops of water ring | the engine behind everything that sounds: `watari sounds`, M-C-S-s |
| **[Utakata](../utakata)** | bubbles on water, and so what doesn't last | the scratchpad: `utakata`, M-C-n |
| **[Rokoku](../rokoku)** (漏刻) | the water clock by which Japan first told the time | the clock that shows how long something has run: `rokoku` |
| **Shabon** (シャボン) | soap bubbles | the wallpapers to choose from: M-S-w |
| **Shibuki** (飛沫) | the spray of a wave that breaks | the splash of a new accent: M-C-a |
| **Uneri** | a swell, a long wave | the ring that moves with the music: M-C-r |
| **Yutori** (ゆとり) | leeway, room to spare | makes panels ahead while there is memory for it, gives it back when there is not, and lets the desktop go first: `watari yutori` |

The small white bird in the logo and on the lock is Enaga, a long-tailed tit.

## How it fits together

<p align="center">
  <img alt="The desktops (xmonad on Minato, niri, Hyprland), one island (Quickshell), Utakata, and Watari carrying you between them" src="art/architecture.svg">
</p>

xmonad is the window manager of [Minato](../minato). xmonad, xmonad-contrib and xmonad-extras come from [their own repositories](https://github.com/xmonad), and our [patches](../patches) carry them to Wayland. That port [began in the forks](CREDITS.md) of code-affinity and mgsloan. xmonad and Minato talk through the protocols of [River](https://codeberg.org/river/river), so the session's settings are still in `~/.config/river/init`.

**Minato is new.** It has many checks that run without a screen, and it ran on eight real NVIDIA cards. xmonad has no other compositor to fall back to: if Minato cannot start, a message says why, and the login screen still has niri and Hyprland. [Its README](../minato/README.md#what-doesnt) lists what it cannot do yet.

[docs/ARCHITECTURE.md](ARCHITECTURE.md) explains how the parts work together and how to add a widget, a key, a theme or an effect. Your own settings and keys go into [files outside the repo](ARCHITECTURE.md#your-own-apart-from-the-repo).

## What it is made of

- **WM**: [xmonad](https://github.com/xmonad/xmonad)
  - **Extensions**: [xmonad-contrib](https://github.com/xmonad/xmonad-contrib) and [xmonad-extras](https://github.com/xmonad/xmonad-extras)
- **OS**: [Arch Linux](https://archlinux.org/)
- **Compositor**: [Minato](../minato), our own, on [Smithay](https://github.com/Smithay/smithay) and with [River](https://codeberg.org/river/river)'s protocols
- **Shell**: [fish](https://fishshell.com)
- **Prompt**: [starship](https://starship.rs)
- **Other desktops**: [niri](https://github.com/niri-wm/niri), [Hyprland](https://hypr.land), through [Watari](../watari)
- **Terminal**: [Ghostty](https://ghostty.org)
- **Fonts**, all under the SIL Open Font License. `./setup.sh fonts` installs them, and `watari fonts` changes the set while everything runs:
  - **Mochi**, for every theme but Ukiyo: [Bagel Fat One](https://fonts.google.com/specimen/Bagel+Fat+One) for headings and the lock's clock, [Nunito](https://fonts.google.com/specimen/Nunito) for the rest
  - **Ukiyo**: [Mochiy Pop One](https://github.com/fontdasu/Mochiypop) by FONTDASU for headings and the clock, [M PLUS Rounded 1c](https://fonts.google.com/specimen/M+PLUS+Rounded+1c) by Coji Morishita and the M+ Fonts Project for the rest
  - Other sets: Pebble is [Google Sans Flex](https://fonts.google.com/specimen/Google+Sans+Flex), Crayon is [Recursive](https://github.com/arrowtype/recursive), and Fraunces, the first look, is [Fraunces](https://github.com/undercasetype/Fraunces) over [Inter](https://rsms.me/inter/)
  - Japanese: [LINE Seed JP](https://fonts.google.com/specimen/LINE+Seed+JP), where a font has no letters for it
  - Arabic, Hebrew, Hindi, Thai and others: [Noto](https://fonts.google.com/noto), from Arch. Chinese and Korean need a font of yours, such as `noto-fonts-cjk`
  - Code and the terminal: JetBrains Mono. `watari fonts code` offers [Maple Mono](https://github.com/subframe7536/maple-font), Rec Mono Casual (from Recursive) and [Monaspace Radon](https://github.com/githubnext/monaspace)
  - Other programs: Inter and JetBrains Mono, set in [fonts.conf](../fontconfig/.config/fontconfig/fonts.conf)
- **Icons**: Google's [Material Symbols](https://github.com/google/material-design-icons), under the Apache License 2.0
- **GTK programs**: the theme's colours, over libadwaita and [adw-gtk3](https://github.com/lassekongo83/adw-gtk3)
- **Bar, launcher, notices, wallpaper, lock, idle, password prompts**: the island, on [Quickshell](https://quickshell.org)
- **Browser**: yours. M-b opens the one your system uses for links
