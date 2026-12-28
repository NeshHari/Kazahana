# Runs fish's colours file for each theme: every colour it sets must be one fish
# knows. And it names bat's and delta's theme only where that is there: only the step "demo"
# links them. Run by tests/check/run.
set repo $argv[1]
set home (mktemp -d); or exit 1
set -gx HOME $home
printf '#!/bin/sh\n' >$home/delta; chmod +x $home/delta; set -gx PATH $home $PATH
set -e BAT_THEME; set -e GIT_PAGER
function broken; echo $argv; rm -r $home; exit 1; end
for t in (path basename -E $repo/themes/*.toml)
    set -g xw_theme $t
    # Without the line that limits it to interactive shells.
    string match -v -r "^status is-interactive" <$repo/fish/.config/fish/conf.d/colours.fish | source
    for v in fish_color_command fish_color_error fish_color_autosuggestion fish_pager_color_selected_background
        if not set -q $v; or not set_color $$v >/dev/null 2>&1
            broken "$t: $v is not a colour: $$v"
        end
    end
    set -q BAT_THEME; or string match -q "*syntax-theme*" $GIT_PAGER; and broken "$t: bat or delta is given a theme that is not there"
end
mkdir -p $home/.config/bat/themes; touch $home/.config/bat/themes/xw-$t.tmTheme; xw_colours
test "$BAT_THEME" = xw-$t; and string match -q "*--syntax-theme=xw-$t*" $GIT_PAGER; or broken "$t: bat or delta does not get its theme"
rm -r $home
