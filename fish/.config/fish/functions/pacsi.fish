function pacsi --description 'Find packages and install them'
    if not command -q fzf
        echo "pacsi needs fzf, which is not installed." >&2
        return 1
    end
    pacman -Slq | fzf --multi --preview 'pacman -Si {1}' | xargs -ro sudo pacman -S $argv
end
