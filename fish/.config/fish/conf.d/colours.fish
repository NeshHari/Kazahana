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
        set colours normal=ebe3d2 command=70afe9 param=e4b9ab keyword=c5b8ff quote=97cd8c redirection=ffa2c3 end=eea25e error=f08069 gray=556e80 comment=738b9d operator=ffa2c3 escape=e4b9ab autosuggestion=556e80 cancel=f08069 cwd=ecd386 user=8dd2c0 host=70afe9 option=8dd2c0
        set hover 1b3547; set soft 738b9d; set text ebe3d2
        set fzf "--height 40% --color=bg+:#1b3547,spinner:14,hl:14,fg:#ebe3d2,header:#b9b1a2,info:#738b9d,pointer:13,marker:14,fg+:#ebe3d2,prompt:13,hl+:13,border:#556e80,label:#ebe3d2"
        set bat xw-ukiyo
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #2c2428' --minus-emph-style='syntax #523635' --plus-style='syntax #1b2d2c' --plus-emph-style='syntax #2f473b' --line-numbers-zero-style='#556e80' --line-numbers-minus-style='#f08069' --line-numbers-plus-style='#97cd8c' --file-style='13 bold' --file-decoration-style='#2a475b ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#1b3547 box'"
    case ukiyo-light
        set colours normal=2b2830 command=28418b param=ad6457 keyword=6456b1 quote=2e7343 redirection=95366b end=a54e2f error=b3321f gray=8a848d comment=726c76 operator=95366b escape=ad6457 autosuggestion=8a848d cancel=b3321f cwd=6c5400 user=195b54 host=28418b option=195b54
        set hover ddd5c6; set soft 726c76; set text 2b2830
        set fzf "--height 40% --color=bg+:#ddd5c6,spinner:14,hl:14,fg:#2b2830,header:#423e48,info:#726c76,pointer:13,marker:14,fg+:#2b2830,prompt:13,hl+:13,border:#8a848d,label:#2b2830"
        set bat xw-ukiyo-light
        set pager "delta --line-numbers --navigate --hyperlinks --minus-style='syntax #efd7cd' --minus-emph-style='syntax #e3b7ac' --plus-style='syntax #dde4d6' --plus-emph-style='syntax #c1d1be' --file-style='13 bold' --file-decoration-style='#cdc5b7 ul' --hunk-header-style='file line-number syntax' --hunk-header-decoration-style='#ddd5c6 box'"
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
