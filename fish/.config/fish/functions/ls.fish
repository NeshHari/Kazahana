function ls --wraps=eza --description 'List files'
    if command -q eza
        eza --icons=auto --group-directories-first $argv
    else
        command ls --color=auto $argv
    end
end
