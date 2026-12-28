# The first hour

You have just logged in, and there are no icons on the desktop and no menu in a corner. Nothing is missing. This page is
enough for today.

**Super** is the Windows key, or Cmd on a Mac's keyboard. "Super+P" means: hold Super, tap P.

## What you see

A wallpaper that may move a little, and a bar at the top with the time in it: the island. It is the clock, the search, the
notices from your programs and the control centre in one, and it grows when you open something in it.

The very first time, a card says which two keys to begin with. It goes with Escape, when you open a window or by itself, and does not come back.

There are no windows yet. When you open some, they arrange themselves side by side and fill the screen. When it gets
crowded, go to another **workspace**, an empty screen for more windows. There are always five.

## Eight keys for today

| Keys | What happens |
| --- | --- |
| Super+P | open anything: type a few letters of a program, a file or a window, then Enter |
| Super+Return | a terminal |
| Super+C | close the window you are in |
| Super+Tab | go to the next window |
| Super+F | make this window large, and again to go back |
| Super+1 to Super+5 | go to that workspace |
| Super+Shift+1 to Super+Shift+5 | send this window there; you stay where you are |
| Super+Shift+/ | all the keys; type a word to find one |

Try it: press Super+Return twice. Two terminals share the screen. Super+Tab goes from one to the other,
Super+C closes one, and the other fills the screen again.

**To find things,** Super+P is the one to remember. It also does sums (`12*7`, `5 km in miles`), and typing "wallpaper" or
"theme" there finds those too; a `>` first shows commands only. Super+O shows all workspaces at once, with their windows.

## Escape

**Escape closes whatever the island has opened,** and changes nothing. In a list where you were searching, the first
Escape may only clear what you typed; press it again. When the island asks for a password, Escape cancels.

Escape does not close programs. If one window fills the whole screen, Super+F or Super+Shift+F makes it small again. If the bar
is gone, Super+Ctrl+Space brings it back.

## Make it yours

- **Wallpaper:** Super+Shift+W. The pictures hang in soap bubbles. Left and right go through them, up and down change the theme,
  Space tries one on, Enter keeps it, Escape leaves everything as it was. Super+Ctrl+W goes straight to the next one. If the
  moving ones are too much, Super+Ctrl+Shift+W stops them.
- **Dark or light:** Super+Ctrl+T.
- **The accent,** the colour of what is chosen or in use: Super+Ctrl+A changes to the next.
- **The mouse pointer:** Super+Ctrl+Shift+P goes from the round arrow to the drop, the feather and the glass.
- All of these, with sound, brightness, Wi-Fi and Bluetooth, are in the control centre as well: **Super+I**.

## Everything is too small, or too large

Press Super+P, type "size" and press Enter. That is the line "Size of everything" in the settings, for the screen you are on. Left and
right go through the sizes it has room for, and the star is at the one we recommend; R goes back to that. The new size is there at once,
and the island asks whether to keep it. Enter keeps it. Escape goes back, and so does waiting: after 12 seconds everything is as it was,
so nothing can go wrong. With several screens, go to the other one and do the same there.

In a browser and in the terminal, Ctrl and + makes only that window's text larger. In a terminal, `watari screens` lists the screens,
`watari screens DP-1 1.25` sets a size and `watari screens DP-1 auto` goes back. A size that would not give whole pixels is replaced by the
nearest one that does, and the command says so.

## When something looks stuck

Try these in this order, and stop as soon as it helps.

1. **Escape,** twice.
2. **A program does not answer:** Super+Tab to it, then Super+C, which asks it to close. If it stays, open a terminal and type `pkill`
   and its name, as in `pkill firefox`. The others stay open.
3. **The bar does not answer, or is gone:** wait a few seconds, as it restarts by itself after a crash. If it is
   there but does nothing, open a terminal with Super+Return and type this. It restarts the island; your windows stay.

   ```sh
   pkill -f 'qs -c island'
   ```
4. **The keys do nothing at all:** Ctrl+Alt+F3 opens a text console, a plain screen without windows. Log in there and run
   `watari doctor`. It says what is wrong and how to fix it. Ctrl+Alt+F1 goes back, or Ctrl+Alt+F2 if you
   started the desktop from a console.
5. **Nothing helps:** on that console, `systemctl reboot` restarts the computer. Unsaved work is lost.

If the login screen does not let you in, open the same console and run `sudo systemctl disable greetd`. After a restart you log in on
the text console, and `watari run` starts the desktop.

## One key for the programs

Hold **Caps Lock** and tap B: that is the browser, wherever its window is. T is the terminal, E the editor, F your files, N your notes.
A, D and M open the calendar, the to-dos and the music. Hold it alone for a moment and the letters show. A tap is still Caps Lock; on niri
and Hyprland, Shift and Caps Lock turn it on. In the settings (Super+Alt+comma) a tap can be Escape instead, or the key as it always was.
On niri the letters do not show, and a tap cannot be Escape.

## The keyboard feels wrong

If you chose "Two-in-one keys" in the setup, some keys do two things. Caps Lock and the left Ctrl are Escape when tapped and Ctrl when held.
Tab and backslash are themselves when tapped and Super when held. With them, holding Caps Lock no longer finds your programs.
Your hands move less, but not everybody likes it.

To get the old keyboard back at once:

```sh
sudo systemctl disable --now keyd
```

`sudo systemctl enable --now keyd` turns ours on again. All the other keys on this page work either way.

If the letters are in the wrong places, it is the layout: `sudo localectl set-x11-keymap de` sets a German one, for example. Log
out and in again after it.

## The password

The lock and the login ask for the password of your Linux account, the one `sudo` asks for. Kazahana has no
password of its own, and stores none. `passwd` in a terminal changes it everywhere. After too many wrong ones Linux makes you wait, and the lock says how
long. If your account has no password, set one first, or you may not be able to unlock the screen.

## How to leave

**Super+Escape** shows five ways: lock, sleep, log out, restart, shut down. The arrows and Enter choose. Those that close your programs ask for a
second Enter, so save first. **Super+Shift+Q** goes straight to logging out, and asks too.

To uninstall it: log out, log in on a text console, go into the folder you cloned and run `./setup.sh remove`. It says
what it will do and asks once.

Is only one part too much? Press **Super+P** and type "settings": the page "What is here" takes away widgets, programs and whole
desktops, and brings them back. Nothing of yours is deleted with them.

## Tomorrow

Super+Space changes the layout of the windows, Super+/ shows your day, Super+Y what you copied. The [README](../README.md) has
links to the rest. This page is written for xmonad, which starts unless you choose another desktop. On niri and Hyprland these keys do
the same or nearly the same, and Super+Shift+/ says where one differs.
