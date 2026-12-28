function lt --wraps=eza --description 'List files as a tree'
    if command -q eza
        eza --tree --level=2 --git-ignore --icons=auto --group-directories-first $argv
    else
        command ls --recursive --color=auto $argv
    end
end
