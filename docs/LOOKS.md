# Looks: themes, accents, wallpapers, pointers

(M is Super, the Windows key or Cmd; S is Shift, C Ctrl and M1 Alt.)

## Pictures

<p align="center">
  <img alt="Recording: three windows go through the layouts in the layout panel, the whole desktop turns from dark to light, and on the next workspace the launcher finds a program" src="art/living-demo.webp" width="840">
</p>

The recording is thirteen seconds of the film, on xmonad, from 26 December 2026.

| | Desktop | Launcher (M-p) | Control centre (M-i) | Keys (M-S-/) |
| --- | --- | --- | --- | --- |
| Dark | ![Neovim, btop and yazi in tiles in the dark theme](shots/dark-desktop.webp) | ![The launcher: six programs, recent windows, the last copies and the widgets](shots/dark-launcher.webp) | ![The control centre: switches, volume, the themes, the accents, wallpaper and power](shots/dark-control.webp) | ![The list of keys, open at those for windows](shots/dark-keys.webp) |
| Light | ![Neovim, a terminal and yazi in tiles in the light theme](shots/light-desktop.webp) | ![The launcher in the light theme](shots/light-launcher.webp) | ![The control centre in the light theme](shots/light-control.webp) | ![The list of keys in the light theme](shots/light-keys.webp) |

| | Ukiyo | Ukiyo, control centre | Ukiyo by day |
| --- | --- | --- | --- |
| | ![Ukiyo by night: Uneri, a blue ring of fluid round a full moon, beside yazi and a terminal](shots/ukiyo-desktop.webp) | ![The control centre in gold, over a wallpaper with a full moon behind silver grass](shots/ukiyo-control.webp) | ![Ukiyo by day: Uneri in amber round a red sun, beside Neovim and yazi](shots/ukiyo-light-desktop.webp) |

| | Desktop | Control centre | The lock |
| --- | --- | --- | --- |
| Rosé Pine | ![Rosé Pine: Neovim, btop and yazi in tiles over the shore](shots/rose-pine-desktop.webp) | ![The control centre in rose, with the six accents of this theme](shots/rose-pine-control.webp) | ![The lock in Rosé Pine: the small white bird on the back of a sleeping dragon](shots/rose-pine-lock.webp) |
| Gruvbox Material | ![Gruvbox Material: Neovim, btop and yazi in tiles over silver grass](shots/gruvbox-desktop.webp) | ![The control centre in orange, with the seven accents of this theme](shots/gruvbox-control.webp) | ![The lock in Gruvbox Material by day: the bird on a branch, under a sun over misty ridges](shots/gruvbox-light-lock.webp) |
| By day | ![Rosé Pine by day: Neovim, a terminal and yazi in tiles](shots/rose-pine-light-desktop.webp) | ![The launcher in Rosé Pine by day](shots/rose-pine-light-launcher.webp) | ![Gruvbox Material by day: Neovim, a terminal and yazi in tiles](shots/gruvbox-light-desktop.webp) |

| The wallpapers, each in a soap bubble (M-S-w) | A new accent bursts over the desktop (M-C-a) |
| --- | --- |
| ![A row of soap bubbles over the dimmed desktop, each with a wallpaper in it, the largest in the middle](shots/dark-bubbles.webp) | ![A glossy pink drop bursting in the middle of the screen](shots/dark-splash.webp) |

| The same bubbles in Ukiyo | The same splash in the light theme |
| --- | --- |
| ![Bubbles with Ukiyo's wallpapers: a full moon behind silver grass in the middle, red suns beside it](shots/ukiyo-bubbles.webp) | ![An orange ring of fluid spreading over the light desktop and the open control centre](shots/light-splash.webp) |

The screenshots are from 26 December 2026, unretouched, taken at 2560×1440 with xmonad on Minato and scaled down. The two of the splash were taken in slow motion. The calendar, notices, to-dos, notes and song in them are made up, the terminal hides the user and host names, and the load on the processor was started for the picture.

## Themes, accents and living wallpapers

- **Themes that change live:** Catppuccin, Ukiyo, Rosé Pine and Gruvbox Material (by night on its hard, darkest ground), each a pair, dark and light. M-C-t switches between the two of a pair, the control centre (M-i) and `watari theme NAME` to any theme. The island, terminals, borders, editor, prompt and GTK programs change at once.
- **Accents (M-C-a):** each theme offers its palette's own colours, under the palette's names: twelve in Catppuccin; twelve in Ukiyo, under Catppuccin's names, so that its old gold is Yellow and its vermilion Red; Rose, Iris, Love, Gold, Foam and Pine in Rosé Pine; Purple, Red, Orange, Yellow, Green, Aqua and Blue in Gruvbox Material. `watari theme accent rose` knows the names too. If a theme lacks the accent you chose, it shows the nearest of its own. Your choice is kept, and is back in the next theme that has it.
- **A new accent** is a splash: a large drop of the new colour falls out of the island and bursts in the middle of the screen, and its ring carries the colour to the corners, in about a second. Clicks and keys go through it. Open programs with these colours follow: the prompt, fzf, yazi, btop, Neovim, GTK windows. With less motion, or over a fullscreen window while the island is closed, there is no drop and only the colour changes.
- **Living wallpapers (M-C-S-w turns them on or off):** four scenes, each by night and by day and in the colours of two themes, drawn by shaders written here. Changing workspace, opening or closing a window, unlocking, the hour and the wind outside move them. Within six seconds they are still, and then no frame is drawn. Text in a terminal over them keeps a contrast of 7:1, and secondary text 4.5:1, also while they move. On battery they are drawn without their fine grain.
  - With Catppuccin and Rosé Pine: `garyu`, a sleeping dragon whose back is the mountain range, embers between its scales, and `nagisa`, a shore from above, with waves running out over raked sand.
  - With Ukiyo and Gruvbox Material: `yoake`, misty ridges over a lake, and `susuki`, silver grass with fireflies by night and petals by day.
- **[Ukiyo](https://github.com/NeshHari/ukiyo)** (浮世, "the floating world") is a theme of our own: sumi ink, with Prussian blue in it by night, washi paper and one accent, old gold by night and vermilion by day. As a palette it has [a website](https://neshhari.github.io/ukiyo/) and [a repository](https://github.com/NeshHari/ukiyo) of its own, with files for many other programs. The other palettes are their authors': see the [credits](CREDITS.md). Where one of their colours could not be read, it is a little deeper or lighter here; the [contrast of each theme](../themes/THEMES.md) is measured when the themes are built.
- **Your own theme:** [how to add one](ARCHITECTURE.md#add-a-theme).

## Choosing a wallpaper

**M-S-w** shows the wallpapers, each in a soap bubble. The large one in the middle is selected, and a living wallpaper moves in it. ← → go to the next, ↑ ↓ change the theme, Home and End go to the ends; or turn the wheel, click one, or drag the row and let it glide. Space tries one on: its bubble bursts and the picture opens over the desktop, and Space again takes it back. Where a window covers the wallpaper, the bubble stays whole and a mark says that this one is on. Enter keeps it, and Escape brings back the wallpaper from before.

Your own pictures are read from `~/wallpapers` and `~/Pictures/Wallpapers`. If a picture has a bubble painted in it, a file beside it named `picture.png.bubble` makes that one its bubble in the row. It holds three numbers, as in `0.5 0.44 0.29`: the middle across and down, and the radius as a share of the height.

## Pointers

There are four mouse pointers: **Round arrow**, **Drop**, **Feather** (one of the small white bird's) and **Glass**. They take the colours of the theme and the accent, and change with them. Each size is drawn separately, so they are sharp on every screen.

**M-C-S-p** changes to the next one. The control centre, the launcher and the settings have them too, and in a terminal it is `watari pointer drop`, or `arrow`, `feather`, `glass`. Your choice is kept on every desktop, on the lock and at the login.

**Your own.** If you had a pointer theme before Kazahana, it is the fifth, **Yours**, and stays on until you choose another. `watari pointer yours` brings it back at any time. Its name is looked up once, in GTK's setting, then `XCURSOR_THEME`, then `~/.icons/default`, and kept in `~/.local/state/xw/pointer-yours`: the name in the first line, the size in the second. To use another theme, write its name there.

**The size** is the same for all of them, on every desktop: `XCURSOR_SIZE` if you set it before the desktop starts, or else the size you had before, or 24. The login screen always has 24.

A new pointer shows at once over the desktop, the island and most open programs. Three kinds of program show it only when you next open them: X11 programs, which keep the shapes they loaded; programs that draw their own pointer, as games do; and programs in a sandbox that may not read `~/.local/share/icons`. How the pointers are drawn is in [pointers](../pointers/README.md).

## Open programs follow

GTK and Qt programs change with the theme while they are open. Qt goes through qt6ct, and your own settings there stay as they are. A program written in QML alone takes a new theme when you next open it.
