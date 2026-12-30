# Rokoku

Rokoku (漏刻, the water clock by which Japan first told the time) is a clock in a window of its own. It shows hours, minutes and seconds since you started it. Every minute the water behind the figures rises to the top and runs out again.

It follows the theme of [Kazahana](../README.md) live: colours, accent, light or dark variant and the clock's font. It keeps counting when you switch desktops.

| Command | What it does |
| --- | --- |
| `rokoku` | opens the clock, and starts it if it has never run |
| `rokoku show` | only opens it |
| `rokoku start` | starts it, or goes on after a stop |
| `rokoku stop` | stops it |
| `rokoku toggle` | stops it, or goes on |
| `rokoku restart` | starts anew, from 00:00:00 |
| `rokoku time` | prints the time |
| `rokoku quit` | ends it. The time is kept, and goes on if it was running |

In the window, Space or a click stops it and goes on, and R starts anew. After 99 hours it begins at 00 again.

The window can have any size: the figures stand in one row, in two or in three, whichever makes them largest. With "less motion" in the settings everything goes to its place at once. While the window cannot be seen, nothing is drawn.

The time is kept in `~/.local/state/rokoku/run.json`. `./setup.sh rokoku` builds and installs the clock, `./setup.sh without rokoku` takes it away.
