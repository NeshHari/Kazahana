function y --wraps=yazi --description 'Browse files with yazi, and stay in the folder you end in'
    set -l file (mktemp)
    command yazi $argv --cwd-file=$file
    set -l to (command cat -- $file)
    command rm -f -- $file
    test -n "$to" -a "$to" != "$PWD"; and cd -- $to
end
