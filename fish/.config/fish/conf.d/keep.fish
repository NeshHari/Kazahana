# After moving to another desktop a kept shell (watari keep) still has the old WAYLAND_DISPLAY and
# the like. Its keeper writes the new values to a file, which is read once before the next command,
# so that windows open on the new desktop.
status is-interactive; and set -q WATARI_KEEP; or exit

function __keep_names --on-event fish_preexec
    set -l file $XDG_RUNTIME_DIR/watari/keep/$WATARI_KEEP.env
    test -e $file; or return
    while read --delimiter = --local name value
        if test -n "$value"
            set -gx $name $value
        else
            set -e $name
        end
    end <$file
    command rm -f $file
end
