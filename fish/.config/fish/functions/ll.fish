function ll --wraps=eza --description 'List files with details'
    if command -q eza
        eza --long --header --git --time-style=relative --icons=auto --group-directories-first $argv
    else
        command ls -l --human-readable --color=auto $argv
    end
end
