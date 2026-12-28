function ka --wraps=killall --description 'Kill every program of that name at once, unsaved work included'
    killall -9 $argv
end
