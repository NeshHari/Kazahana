# The terminal and the scratchpad

(M is Super, the Windows key or Cmd; S is Shift, C Ctrl and M1 Alt.)

## The terminal

M-Return opens [Ghostty](https://ghostty.org) with fish and [starship](https://starship.rs).

`./setup.sh demo` adds the programs seen in the pictures and films, in the colours of the themes. The desktop needs none of them, so they are only installed when you ask for that step: [Neovim](https://github.com/neovim/neovim/) with [lazy](https://github.com/folke/lazy.nvim), [btop](https://github.com/aristocratos/btop), [lazygit](https://github.com/jesseduffield/lazygit), [atuin](https://atuin.sh) (Ctrl+R), [fastfetch](https://github.com/fastfetch-cli/fastfetch) in the first terminal, `ls` by [eza](https://github.com/eza-community/eza), `z` with [zoxide](https://github.com/ajeetdsouza/zoxide) to jump to a folder by a part of its name, diffs by [delta](https://github.com/dandavison/delta), [television](https://github.com/alexpasmantier/television) (`tv`) and `y` for the file manager [yazi](https://yazi-rs.github.io). Atuin keeps your history on this machine and sends it nowhere; `atuin import auto` brings in the history you already have. Without yazi, btop and Nushell, M-C-s then f, m or c opens the island's own files, system and sums instead.

All terminals are one Ghostty process, which makes a new one open faster. If it crashes, they all close. Your own settings go in `~/.config/ghostty/own`.

**M-C-S-t** makes [a fluid](../ghostty/.config/ghostty/shaders/fluid.glsl) follow the cursor while you type; `watari typing strength quiet|clear|strong` sets how much. With it on, the terminal you are in redraws all the time, so it is off until you turn it on, and it pauses on battery.

[Rex](https://superlogical.com/rex) has a server for Linux but no window of its own there yet, so it is not the terminal here. `./setup.sh rex` installs the server, so that you can reach this machine's terminals from a Mac.

## The scratchpad

M-C-n opens **[Utakata](../utakata/README.md)**: a sheet comes down from the top and you write on it. It works out sums, units, money, dates and times as you type, and a value can have a name to use again below. M-C-n or Escape puts it away, and what you wrote is already saved. The sheet is as high as its note and grows and shrinks with it, on every desktop, until you give it a size yourself; that size is then kept.

M-C-S-n makes a note of the selected text. The launcher (M-p) finds a note by any word in it, and so does `utakata search` in a terminal. Ctrl+comma opens the settings. The idea comes from [Antinote](https://antinote.io) for the Mac; none of its code or artwork is in here.
