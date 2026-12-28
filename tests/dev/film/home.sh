# The home of whoever lives in the film: home.sh REPO HOME THEME TOOLS, run before the desktop starts.
# Made-up notes and events only, and no name of this machine or of who runs it.
set -eu
repo=$1 h=$2 theme=$3 tools=$4
for p in ghostty fish starship btop bat gtk nvim yazi niri hypr; do cp -rL "$repo/$p/.config/." "$h/.config/" 2>/dev/null || true; done
: >"$h/.config/ghostty/theme"
work=$h/kazahana
mkdir -p "$h/.local/state/xw" "$h/.local/share/xw" "$h/.local/share/utakata/notes" "$work"
echo "$theme" >"$h/.local/state/xw/theme"
# A desktop shown live over this one has its size and its scale.
mkdir -p "$h/.config/watari"; printf 'winit = %s\nWL-1 = %s\nWAYLAND-1 = %s\n' "${SCALE:-1}" "${SCALE:-1}" "${SCALE:-1}" >"$h/.config/watari/screens"
mkdir -p "$h/.config/niri"; printf 'output "winit" { scale %s; }\n' "${SCALE:-1}" >"$h/.config/niri/own.kdl"
# Ghostty's one instance is on the bus, which a desktop inside this one shares: a terminal asked for here would open there.
# So here each has its own.
# The scripts are a link into the repository: copied first, so that nothing is changed there.
[ ! -L "$h/scripts" ] || { cp -rL "$h/scripts" "$h/scripts.own"; rm "$h/scripts"; mv "$h/scripts.own" "$h/scripts"; }
rm -f "$h/scripts/terminal.sh"
printf '#!/bin/sh\nexec ghostty --gtk-single-instance=false "$@"\n' >"$h/scripts/terminal.sh"; chmod +x "$h/scripts/terminal.sh"
# The checks' libraries are for the drawing of the desktop, not for what runs in a terminal, and a
# terminal reached over ssh would say the names of the machine and its user in the prompt.
cat >"$h/.config/ghostty/own" <<OWN
command = env -u LD_LIBRARY_PATH -u SSH_CONNECTION -u SSH_CLIENT -u SSH_TTY fish
working-directory = $work
font-size = 13
OWN
# Neovim's plugins would be fetched at the first start: the two that are seen come from the checks' tools.
cat >"$h/.config/fish/own.fish" <<OWN
set -g fish_greeting
function hello
    clear
    fastfetch -c "$h/.config/fastfetch/film.jsonc"
end
# btop waits past the film's clock (a futex with a moment of its own) and stands still after the first change of its
# size. So it has the real clock, and asks the machine once in a second of the film.
function btop
    env -u LD_PRELOAD btop
end
function nvim
    command nvim --clean --cmd "set rtp^=$(echo "$tools"/share/nvim-check/* | tr ' ' ,)" -c "source $h/.config/nvim/after/plugin/lualine.lua" -c "source $h/.config/nvim/after/plugin/catppuccin.lua" -c "source $h/.config/nvim/after/plugin/resize.lua" -c "set number nowrap cursorline termguicolors noshowmode laststatus=3 shortmess+=I" \$argv
end
OWN
# Only what is asked of the machine, not which programs others run on it.
sed -i "s/^shown_boxes = .*/shown_boxes = \"cpu\"/; s/^theme_background = .*/theme_background = False/; s/^update_ms = .*/update_ms = $((${SLOW:-1} * 1000))/; s/^clock_format = .*/clock_format = \"\"/" "$h/.config/btop/btop.conf"
sh "$(dirname "$0")/made-up.sh" "$repo" "$h"
# What the second terminal says: only what is true of the film, and nothing of the machine it is made on.
mkdir -p "$h/.config/fastfetch"
cat >"$h/.config/fastfetch/film.jsonc" <<FETCH
{ "logo": { "type": "none" },
  "display": { "separator": "  ", "color": { "keys": "38;5;13" } },
  "modules": [ "break",
    { "type": "custom", "format": "{#38;5;13}kazahana{#38;5;8}  snow from a clear sky" },
    { "type": "custom", "format": "{#38;5;8}────────────────────────────────" },
    { "type": "custom", "key": "wm     ", "format": "xmonad, on Wayland" },
    { "type": "custom", "key": "also   ", "format": "niri, Hyprland" },
    { "type": "custom", "key": "island ", "format": "Quickshell" },
    { "type": "custom", "key": "shell  ", "format": "fish, in Ghostty" }, "break",
    { "type": "custom", "format": "{#38;5;13}● {#38;5;5}● {#38;5;1}● {#38;5;3}● {#38;5;2}● {#38;5;6}● {#38;5;4}●" } ] }
FETCH
