status is-interactive; or exit

# Everything from "./setup.sh demo" is optional: what is not installed is skipped.
command -q nvim; and set -gx EDITOR nvim
set -gx ATUIN_CONFIG_DIR ~/.config/atuin
if command -q bat
    set -gx MANPAGER "sh -c 'col -bx | bat --language man --plain'"
    set -gx MANROFFOPT -c
end
# The colours of bat and git are in conf.d/colours.fish.
# In "ll" only the names are coloured, by the same rules as in yazi (yazi/theme.toml): images yellow, sound and
# film pink, archives red, programs green. The rest is plain.
set -q EZA_COLORS; or set -gx EZA_COLORS (string join : ur=0 uw=0 ux=0 ue=0 gr=0 gw=0 gx=0 tr=0 tw=0 tx=0 \
    uu=0 un=0 gu=0 gn=0 da=0 sn=0 sb=0 nb=0 nk=0 nm=0 ng=0 nt=0 \
    im=33 vi=35 mu=35 lo=35 co=31 do=0 bu=0 sc=0 '*.pdf=36')

# Caches what "TOOL init fish" prints until the tool is updated, so that a new
# terminal does not have to start every tool.
function __init --argument-names tool
    set -l program (command -s $tool); or return
    set -l file $__fish_cache_dir/init/$tool-(path mtime -- (path resolve -- $program)).fish
    if not test -s $file
        mkdir -p (path dirname -- $file)
        set -l old $__fish_cache_dir/init/$tool-*.fish
        rm -f $old
        $argv[2..] >$file
    end
    source $file
end

set -q __fish_cache_dir; or set -g __fish_cache_dir (set -q XDG_CACHE_HOME; and echo $XDG_CACHE_HOME; or echo ~/.cache)/fish
__init starship starship init fish --print-full-init
__init zoxide zoxide init fish
# C-t finds files, branches or variables, whatever fits the command line
__init tv tv init fish
# C-r searches the history of every terminal; the arrow keys stay as they are
__init atuin atuin init fish --disable-up-arrow
functions -e __init

# The prompt of a finished command shrinks to an arrow.
function starship_transient_prompt_func
    printf '\e[1;38;5;13m❯\e[0m '
end
functions -q enable_transience; and enable_transience

# An empty line after a command's output, but none above the first prompt.
function __gap --on-event fish_postexec
    string match -qr '^\s*(clear|reset)\b' -- $argv[1]; or echo
end

# Abbreviations, so that the history has the real command. Ctrl+Space instead of Space
# keeps the word: "help" is also fish's own manual.
command -q bat; and abbr -a cat bat
command -q dust; and abbr -a du dust
command -q btop; and abbr -a top btop
command -q tldr; and abbr -a help tldr
abbr -a gs git status --short --branch
abbr -a gd git diff
abbr -a gl "git log --oneline --graph --decorate -20"
abbr -a .. cd ..
abbr -a ... cd ../..

# Your own settings, last. An error there does not stop the shell.
if test -e $__fish_config_dir/own.fish
    source $__fish_config_dir/own.fish
end
