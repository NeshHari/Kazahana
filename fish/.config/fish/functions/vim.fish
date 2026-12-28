function vim --wraps=nvim --description 'Neovim, if it is installed'
    if command -q nvim
        nvim $argv
    else
        command vim $argv
    end
end
