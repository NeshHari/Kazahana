# The window's title: what runs, and where. Fish's own cuts the command off after 20 letters.
function fish_title
    set -l command $argv[1]
    set -q argv[1]; or set command (status current-command)
    test "$command" = fish; and set command
    set -l host
    set -q SSH_TTY; and set host "["(prompt_hostname | string sub -l 10 | string collect)"]"
    echo -- $host (string shorten -m 60 -- $command) (prompt_pwd -d 1 -D 1)
end
