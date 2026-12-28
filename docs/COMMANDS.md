# What scripts can ask of xmonad

```sh
xmonad --send XMONAD_COMMAND snap left
xmonad --send XMONAD_COMMAND go-to-place mail
```

The first word is the command, the rest is what it takes. An unknown command,
or a word that does not fit, does nothing. The list is defined in
`xmonad/.config/xmonad/lib/Custom/MyCommands.hs`, and xmonad writes it to
`$XDG_RUNTIME_DIR/xmonad/_COMMANDS` when it starts, one command on each line, for
scripts to read. M-M1-x shows those that need nothing after them; for the
others, write the whole command there, as in "snap left". (M-M1-x is Super+Alt+X.)

| Command | What it does |
| --- | --- |
| `focus-next` | Focus the next window |
| `focus-before` | Focus the previous window |
| `focus-last` | Focus the window you used last |
| `focus-urgent` | Focus the window that asks for attention |
| `focus WINDOW` | Focus the window with that number |
| `promote` | Make this the main window, or give the place back |
| `turn` | Move every window but the main one on by one place |
| `float` | Float this window, or put it back in the tiles |
| `snap left / right / up / down` | Put this window on that half of the screen; with a second direction, on a quarter |
| `centre` | Move this window to the middle |
| `everywhere` | Show this window on every workspace, or only here |
| `put-away` | Put this window away |
| `close` | Close this window |
| `go browser / editor / terminal / files` | Go to that program, or start it |
| `pad quick commands / utakata / files / monitor / sums` | Show or hide that scratchpad; `utakata` is the notes |
| `pad-this` | Make this window a scratchpad, or a plain one again |
| `pad-shown` | Show or hide the window you made a scratchpad |
| `go-to-place NAME` | Go to the workspace of that name, or make it |
| `take-to-place NAME` | Take this window to the workspace of that name, or make it |
| `workspace NUMBER` | Go to workspace 1 to 9; the first five are always there, the rest once you have named them |
| `send-to-workspace NUMBER` | Send this window to workspace 1 to 9 |
| `swap-workspace NUMBER` | Swap places with that workspace |
| `free-workspace` | Go to the next empty workspace |
| `next-layout` | Change to the next layout |

## What scripts can ask of Watari

These work on xmonad, niri and Hyprland:

```sh
watari list                      # the desktops, and which one is running
watari status                    # what the session is doing, as JSON
watari go browser                # or editor, terminal, files: go to that program, or start it
watari free                      # go to the next empty workspace; "free take" brings the window along
watari urgent                    # go to the window that asks for attention
watari close workspace           # close every window on this workspace
watari wallpaper next            # or previous, random, or a file
watari screens                   # the scale of each screen; "DP-1 1.5" sets one, "DP-1 auto" goes back
watari calm                      # whether less motion is on; the island's settings change it
watari reload                    # reload the desktop's settings
watari quit                      # log out
watari version                   # the version of the desktop
```

`watari help` lists all its commands, and `watari help NAME` says more about one.
