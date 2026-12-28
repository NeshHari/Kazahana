# fastfetch, but only in the first terminal after logging in.
function fish_greeting
    set -q XDG_RUNTIME_DIR; and command -q fastfetch; and test -e ~/.config/fastfetch/config.jsonc; or return
    test -n "$GHOSTTY_RESOURCES_DIR" -a $COLUMNS -ge 80 -a ! -e $XDG_RUNTIME_DIR/greeted; or return
    touch $XDG_RUNTIME_DIR/greeted
    fastfetch --config ~/.config/fastfetch/config.jsonc
end
