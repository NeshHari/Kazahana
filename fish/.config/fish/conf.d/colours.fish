# Written by themes/build from themes/*.toml. Change that, not this.
# An open fish changes with the rest when watari theme sets xw_theme.
status is-interactive; or exit

function xw_colours --on-variable xw_theme --description 'The colours of the theme in xw_theme'
    switch "$xw_theme"
    case light
        set colours normal=4c4f69 command=1e66f5 param=dd7878 keyword=8839ef quote=40a02b redirection=ea76cb end=fe640b error=d20f39 gray=8c8fa1 comment=6c6f85 operator=ea76cb escape=dd7878 autosuggestion=8c8fa1 cancel=d20f39 cwd=9e5f09 user=179299 host=1e66f5 option=179299
        set hover ccd0da; set soft 6c6f85; set text 4c4f69
        set fzf "--height 40% --color=bg+:#ccd0da,spinner:14,hl:14,fg:#4c4f69,header:#5c5f77,info:#6c6f85,pointer:13,marker:14,fg+:#4c4f69,prompt:13,hl+:13,border:#8c8fa1,label:#4c4f69"
        set bat xw-light
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #f1d3db' --minus-emph-style='syntax #ebadbc' --plus-style='syntax #dce7db' --plus-emph-style='syntax #c0d6bd' --file-style='13 bold' --file-decoration-style='#bcc0cc ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#ccd0da box'"
    case ukiyo
        set colours normal=efe5d2 command=69a6ff param=f0b3a4 keyword=ceb5ff quote=95d873 redirection=ff9abd end=ff9e4d error=ff795b gray=4b6a97 comment=6e89b1 operator=ff9abd escape=f0b3a4 autosuggestion=4b6a97 cancel=ff795b cwd=fecb45 user=6ae2c0 host=69a6ff option=6ae2c0
        set hover 1e3b67; set soft 6e89b1; set text efe5d2
        set fzf "--height 40% --color=bg+:#1e3b67,spinner:14,hl:14,fg:#efe5d2,header:#bfb59f,info:#6e89b1,pointer:13,marker:14,fg+:#efe5d2,prompt:13,hl+:13,border:#4b6a97,label:#efe5d2"
        set bat xw-ukiyo
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #2c2230' --minus-emph-style='syntax #543338' --plus-style='syntax #182e32' --plus-emph-style='syntax #2d493d' --line-numbers-zero-style='#4b6a97' --line-numbers-minus-style='#ff795b' --line-numbers-plus-style='#95d873' --file-style='13 bold' --file-decoration-style='#2f5183 ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#1e3b67 box'"
    case ukiyo-light
        set colours normal=1c1c2c command=133daa param=b05649 keyword=7741bc quote=136b2d redirection=a7135d end=983803 error=c52904 gray=7e7d8b comment=656473 operator=a7135d escape=b05649 autosuggestion=7e7d8b cancel=c52904 cwd=886600 user=096558 host=133daa option=096558
        set hover e2d4bc; set soft 656473; set text 1c1c2c
        set fzf "--height 40% --color=bg+:#e2d4bc,spinner:14,hl:14,fg:#1c1c2c,header:#393748,info:#656473,pointer:13,marker:14,fg+:#1c1c2c,prompt:13,hl+:13,border:#7e7d8b,label:#1c1c2c"
        set bat xw-ukiyo-light
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #f4d8ca' --minus-emph-style='syntax #ebb6a4' --plus-style='syntax #dce5d5' --plus-emph-style='syntax #bbd1b9' --file-style='13 bold' --file-decoration-style='#d0bea1 ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#e2d4bc box'"
    case rose-pine
        set colours normal=e0def4 command=3e8fb0 param=ebbcba keyword=c4a7e7 quote=95b1ac redirection=ebbcba end=ee9f82 error=eb6f92 gray=6e6a86 comment=908caa operator=ebbcba escape=ebbcba autosuggestion=6e6a86 cancel=eb6f92 cwd=f6c177 user=9ccfd8 host=3e8fb0 option=9ccfd8
        set hover 33304a; set soft 908caa; set text e0def4
        set fzf "--height 40% --color=bg+:#33304a,spinner:14,hl:14,fg:#e0def4,header:#a5a1bf,info:#908caa,pointer:13,marker:14,fg+:#e0def4,prompt:13,hl+:13,border:#6e6a86,label:#e0def4"
        set bat xw-rose-pine
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #3b2536' --minus-emph-style='syntax #5c3347' --plus-style='syntax #2b313d' --plus-emph-style='syntax #3e4b56' --line-numbers-zero-style='#6e6a86' --line-numbers-minus-style='#eb6f92' --line-numbers-plus-style='#9ccfd8' --file-style='13 bold' --file-decoration-style='#403d52 ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#33304a box'"
    case rose-pine-light
        set colours normal=464261 command=286983 param=a85855 keyword=8261a4 quote=55795b redirection=a85855 end=aa5b27 error=ad546d gray=8f8b9c comment=716d8c operator=a85855 escape=a85855 autosuggestion=8f8b9c cancel=ad546d cwd=9f6310 user=3a7883 host=286983 option=3a7883
        set hover dfdad9; set soft 716d8c; set text 464261
        set fzf "--height 40% --color=bg+:#dfdad9,spinner:14,hl:14,fg:#464261,header:#67637f,info:#716d8c,pointer:13,marker:14,fg+:#464261,prompt:13,hl+:13,border:#9893a5,label:#464261"
        set bat xw-rose-pine-light
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #eedad9' --minus-emph-style='syntax #e1c1c4' --plus-style='syntax #e1e3de' --plus-emph-style='syntax #c8d1cf' --line-numbers-zero-style='#8f8b9c' --line-numbers-minus-style='#ad546d' --line-numbers-plus-style='#467881' --file-style='13 bold' --file-decoration-style='#cecacd ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#dfdad9 box'"
    case gruvbox
        set colours normal=ddc7a1 command=7daea3 param=e78a4e keyword=d3869b quote=a9b665 redirection=e3a5b0 end=e78a4e error=ea6962 gray=7c6f64 comment=a89984 operator=e3a5b0 escape=e78a4e autosuggestion=7c6f64 cancel=ea6962 cwd=d8a657 user=89b482 host=7daea3 option=89b482
        set hover 32302f; set soft a89984; set text ddc7a1
        set fzf "--height 40% --color=bg+:#32302f,spinner:14,hl:14,fg:#ddc7a1,header:#bdab8c,info:#a89984,pointer:13,marker:14,fg+:#ddc7a1,prompt:13,hl+:13,border:#7c6f64,label:#ddc7a1"
        set bat xw-gruvbox
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #3e2c2b' --minus-emph-style='syntax #5f3736' --plus-style='syntax #31352b' --plus-emph-style='syntax #444a34' --line-numbers-zero-style='#7c6f64' --line-numbers-minus-style='#ea6962' --line-numbers-plus-style='#a9b665' --file-style='13 bold' --file-decoration-style='#3c3836 ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#32302f box'"
    case gruvbox-light
        set colours normal=4f3829 command=45707a param=b94c08 keyword=935d7f quote=62751f redirection=a7556f end=b94c08 error=bf4343 gray=928374 comment=6f5a48 operator=a7556f escape=b94c08 autosuggestion=928374 cancel=bf4343 cwd=9e5f04 user=437958 host=45707a option=437958
        set hover e5d5ad; set soft 6f5a48; set text 4f3829
        set fzf "--height 40% --color=bg+:#e5d5ad,spinner:14,hl:14,fg:#4f3829,header:#654735,info:#6f5a48,pointer:13,marker:14,fg+:#4f3829,prompt:13,hl+:13,border:#928374,label:#4f3829"
        set bat xw-gruvbox-light
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #f0d9bf' --minus-emph-style='syntax #e6bca8' --plus-style='syntax #e4e3bd' --plus-emph-style='syntax #cfd1a3' --line-numbers-zero-style='#928374' --line-numbers-minus-style='#bf4343' --line-numbers-plus-style='#62751f' --file-style='13 bold' --file-decoration-style='#ddccab ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#e5d5ad box'"
    case '*'
        set colours normal=cdd6f4 command=89b4fa param=f2cdcd keyword=cba6f7 quote=a6e3a1 redirection=f5c2e7 end=fab387 error=f38ba8 gray=6c7086 comment=7f849c operator=f5c2e7 escape=f2cdcd autosuggestion=6c7086 cancel=f38ba8 cwd=f9e2af user=94e2d5 host=89b4fa option=94e2d5
        set hover 313244; set soft 7f849c; set text cdd6f4
        set fzf "--height 40% --color=bg+:#313244,spinner:14,hl:14,fg:#cdd6f4,header:#a6adc8,info:#7f849c,pointer:13,marker:14,fg+:#cdd6f4,prompt:13,hl+:13,border:#6c7086,label:#cdd6f4"
        set bat xw-dark
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #352532' --minus-emph-style='syntax #593848' --plus-style='syntax #262e2e' --plus-emph-style='syntax #3b4c41' --line-numbers-zero-style='#6c7086' --line-numbers-minus-style='#f38ba8' --line-numbers-plus-style='#a6e3a1' --file-style='13 bold' --file-decoration-style='#45475a ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#313244 box'"
    end
    for pair in $colours
        set -l p (string split = $pair)
        set -g fish_color_$p[1] $p[2]
    end
    set -g fish_color_valid_path --underline
    set -g fish_color_selection --background=$hover
    set -g fish_color_search_match --background=$hover
    set -g fish_pager_color_progress $soft
    set -g fish_pager_color_prefix brmagenta
    set -g fish_pager_color_completion $text
    set -g fish_pager_color_description $soft
    set -g fish_pager_color_selected_background --background=$hover
    set -gx FZF_DEFAULT_OPTS $fzf
    # Folders in ls, eza and fd are in the accent's companion, as in yazi, unless you have set LS_COLORS yourself.
    set -q LS_COLORS; or set -gx LS_COLORS 'di=1;96'
    # These are linked by "./setup.sh demo". Without them bat and delta would warn about a theme they do not know.
    if test -e ~/.config/bat/themes/$bat.tmTheme
        set -gx BAT_THEME $bat
        set pager "$pager --syntax-theme=$bat"
    end
    # Without delta, git shows its diffs itself.
    command -q delta; and set -gx GIT_PAGER $pager
    # starship reads this before every prompt.
    set -l prompt ~/.config/starship/$xw_theme.toml
    if test -f $prompt
        set -gx STARSHIP_CONFIG $prompt
    else
        set -e STARSHIP_CONFIG
    end
    # The prompt you are at was written in the last theme's colours: again, or it cannot be read by day.
    test "$argv[1]" = VARIABLE; and commandline -f repaint
end

# lazygit's settings and the colours from Watari. It reads both again when its window gets the focus.
set -l lazygit ~/.config/lazygit/config.yml ~/.config/lazygit/xw.yml
if test -f $lazygit[1]; and test -f $lazygit[2]
    set -gx LG_CONFIG_FILE (string join , $lazygit)
end

# The theme that watari theme wrote last, in case it changed while no fish was running.
set -l state $HOME/.local/state
set -q XDG_STATE_HOME; and set state $XDG_STATE_HOME
if test -r $state/xw/theme
    read -l chosen < $state/xw/theme
    if test -n "$chosen"; and test "$chosen" != "$xw_theme"
        set -U xw_theme $chosen
    end
end
xw_colours
