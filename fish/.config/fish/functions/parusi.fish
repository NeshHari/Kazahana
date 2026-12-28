function parusi --description 'Find packages, also from the AUR, and install them'
    for program in paru fzf
        command -q $program; and continue
        echo "parusi needs $program, which is not installed." >&2
        return 1
    end
    paru -Slq | fzf --multi --preview 'paru -Si {1}' | xargs -ro paru -S $argv
end
