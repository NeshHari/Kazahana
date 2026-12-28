function pacrem --description 'Find installed packages and remove them'
    if not command -q fzf
        echo "pacrem needs fzf, which is not installed." >&2
        return 1
    end
    pacman -Qq | fzf --multi --preview 'pacman -Qi {1}' | xargs -ro sudo pacman -Rns $argv
end
