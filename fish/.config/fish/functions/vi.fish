function vi --wraps=nvim --description 'Neovim, if it is installed'
    if command -q nvim
        nvim $argv
    else
        command vi $argv
    end
end
