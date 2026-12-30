# The island

(M is Super, the Windows key or Cmd; S is Shift, C Ctrl and M1 Alt.)

The bar, launcher, notices (what other desktops call notifications), wallpaper, menus, lock, idle timers and password prompts are one program, the island. Its name is Onogoro, and it is written for [Quickshell](https://quickshell.org) in [~/.config/quickshell/island](../quickshell/.config/quickshell/island). The pill at the top of the screen grows into the panel you open. Its colours come from the theme. The accent is the theme's own (mauve in Catppuccin; gold by night and vermilion by day in Ukiyo) unless you choose another: M-C-a goes to the next of the theme's accents (twelve in Catppuccin and Ukiyo, seven in Gruvbox, six in Rosé Pine), and the control centre has them all as swatches, with one more that picks the accent nearest to the wallpaper. Window borders follow on every desktop.

| Launcher (M-p), Dark | Control centre (M-i), Ukiyo |
| --- | --- |
| ![The launcher: six programs, recent windows, the last copies and the widgets](shots/dark-launcher.webp) | ![The control centre in Ukiyo by night: switches, volume, themes, accents, wallpaper and power](shots/ukiyo-control.webp) |

| Today | Calendar | To-dos | Focus |
| --- | --- | --- | --- |
| ![Today: a drawn sky, the next event, to-dos, weather, a timer, the song and notices](shots/dark-today.webp) | ![A month and one day of it](shots/dark-calendar.webp) | ![To-dos and quick notes](shots/light-tasks.webp) | ![A focus session and habits](shots/dark-session.webp) |
| **Weather** | **Music** | **System** | **Notices** |
| ![Weather by the hour and the day](shots/light-weather.webp) | ![The song that plays](shots/light-music.webp) | ![Processor, network, memory and programs](shots/light-system.webp) | ![Notices by program, and those already dealt with](shots/dark-notices.webp) |
| **Workspaces** | **The bar on the left** | **The lock** | **The lock, Ukiyo by day** |
| ![Five workspaces with live pictures of their windows, one of them empty](shots/dark-overview.webp) | ![The bar on the left edge of the screen](shots/dark-rail.webp) | ![The lock while a password is typed: a small white bird on a stone in raked sand](shots/dark-lock.webp) | ![The lock checking a password: the bird on a branch in blossom, under a red sun](shots/ukiyo-light-lock.webp) |
| **Timers and alarms** | **The layouts** | **The Hyper key, held** | **The lock, Ukiyo by night** |
| ![A clock face with three timers running, and the lengths to start another](shots/light-clock.webp) | ![The seven layouts and Maximised as small drawings, over the windows they arrange](shots/light-layouts.webp) | ![A card with eight letters: browser, editor, files, terminal, notes, calendar, to-dos, music](shots/dark-hyper.webp) | ![The lock by night: the bird on a branch in front of a full moon, fireflies in the grass](shots/ukiyo-lock.webp) |

| Keys                     | What happens                                                                            |
| ------------------------ | --------------------------------------------------------------------------------------- |
| M-p                      | open anything: programs, windows, files, sums, emoji, every command and panel           |
| M-S-p                    | emoji, to copy one by name                                                              |
| M-y                      | what you copied                                                                         |
| M1-Tab                   | the windows, to switch to one                                                           |
| M-o                      | all workspaces; a window can be dragged to another one                                  |
| M-i                      | the control centre: switches, light and sound, themes, wallpaper, ways to leave         |
| M-S-w                    | the wallpapers, each in a soap bubble; Space tries one on, Escape goes back             |
| M-C-w                    | the next wallpaper                                                                      |
| M-C-S-w                  | living wallpapers on or off, also after a restart                                       |
| M-C-a                    | the next accent: a drop of it bursts over the screen                                    |
| M-M1-,                   | the settings: size, theme, fonts, sounds, currency and more                             |
| M-d                      | the desktops: xmonad, niri and Hyprland                                                 |
| M-Escape                 | lock, sleep, log out, restart, shut down                                                |
| M-n                      | puts the notice away                                                                    |
| M-S-n                    | every notice, by program: → opens a stack, Enter opens a notice, Space shows it in full, R replies, Delete puts it away and U brings it back |
| M-C-Space                | hides the bar, or brings it back                                                        |
| M-S-b                    | moves the bar to the left edge, or back to the top                                      |
| M-M1-b                   | brings out what is tucked away in the bar, and puts it back                             |

## Open anything, go anywhere

**M-p** opens the launcher with the six programs you use most, your recent windows, your last copies and every widget. Arrows move among them, Page Down lists all programs. As you type, the best match is shown large, and a sum or `5 km in miles` is worked out.

`>` shows only commands, `=` only a sum and `:` only emoji. A theme or an accent is a command too: `>gruvbox` or `>teal`, then Enter. Initials work too: "dnd" finds Do not disturb. So do the words other desktops use, such as "wifi", "zoom", "shortcuts" or "turn off". What you choose often comes first. Shutting down, restarting, logging out and closing every window on a workspace ask for a second Enter. Scripts can use it like dmenu: `printf '%s\n' one two | ~/scripts/menu.sh "Pick one"` prints the chosen line, or exits 1 if you chose nothing.

Whatever you copy here, an emoji or a sum, is confirmed with “Copied” below the island for a moment. That is not kept among the notices, and does not come while do not disturb is on. If the copy failed, it says why instead. If a file, a page or a program does not open, a notice says why.

**M-o** shows every workspace with its windows as they look: arrows or a number go there, and a window can be dragged from one to another. **M-S-/** shows the keys, one group at a time; type what you want to do, or the keys themselves ("super shift w"). **M-Escape** has the ways to leave: those that close your programs say so and ask for a second Enter.

**M1-Tab** starts at the last window you used. Tab goes to the next, Enter switches to it, Escape changes nothing. Type a title, `:app` or `@workspace` to filter, or press Ctrl 1–9 for one workspace, Ctrl 0 for all, or ← → to go through them. Ctrl W closes the selected window.

Each workspace has a card with its programs, and an eye if it is on a screen now. Before you type, a number goes straight to that workspace, also an empty one. Alt and a number sends the selected window there. Alt and the letter beside a program goes through its windows on all workspaces.

## The day, the machine and the music

**M-/** is Today: a sky with the sun or the moon where it stands now, the current event and the next, and below it cards for whatever else there is today. Arrows choose; Space ticks a to-do, pauses a timer, plays the song or puts a notice away; Enter opens the widget; A writes a to-do and F begins a focus session.

**M-S-a** is the calendar. Arrows choose a day, Shift and an arrow a month, T is today. N writes an event: `Dinner with Ana tomorrow 19:30 for 2h at Luigi's`. Calendars that vdirsyncer, khal or Evolution keep on this machine are read; your own events go to `~/.local/share/xw/agenda.ics`. U brings back what you deleted, a whole series too.

**M-S-d** has the to-dos and quick notes. Write a to-do the way you would say it ("Pay the rent by Friday !") and it reminds you when it is due. **Focus** runs a session with breaks, quiet while it lasts, and keeps up to six habits.

**M-S-u** is the clock: 1 timers, 2 alarms, 3 stopwatch, 4 the time in other places. N adds one in plain words: `12m tea`, `7:30 weekdays gym`, or a city. Timers and alarms keep running while it is closed; an alarm does not wake a sleeping computer.

**M-u** opens the weather. The first time, write the name of a town, press Enter and choose. ← → go through the hours, ↑ ↓ through the days, Home is now. A shows your places, P goes to the next one, U switches between °C and °F, and with °F the wind is in mph and rain in inches, R refreshes.

**M-C-v** works out sums, percentages, units, currencies and the time in other places: `80 + 15%`, `5 km in miles`, `30 usd in eur`, `15:00 in tokyo`. Enter copies the answer and keeps it.

**M-i** is the control centre: Wi-Fi and Bluetooth, do not disturb, microphone, light and sound, the themes as pictures (a column for each pair, the dark one above, T changes to the other half), accents, wallpaper, and the ways to leave. Each switch says its state in words, and its letter is listed at the bottom. **Keep awake** (M-C-z) keeps the screen on and unlocked until you turn it off or log out. **Do not disturb** lasts until you turn it off, for an hour, or until seven the next morning: + and − choose, here and among the notices, and it says until when. **Night light** is on, off, or from sunset to sunrise, through [gammastep](https://gitlab.com/chinstrap/gammastep).

**M-C-c** is Connections: Wi-Fi, Bluetooth and VPN. Enter connects or disconnects, Delete twice forgets, O switches off and on, N finds new Bluetooth devices, C copies the address, E opens the rest of the settings.

**M-S-i** is the system: processor, network, memory, battery, disks and the busiest programs. ↑ ↓ choose a program, Enter twice closes it, S sorts by memory. ← → choose a network, Space pauses. The numbers are the kernel's own; no speed test runs.

**M-S-m** is the music: Space plays or pauses, ← → seek, N and P are the next song and the one before. **M-S-s** is the sound: ↑ ↓ choose a speaker, a program or a microphone, ← → its volume, M mutes, and Enter moves a program to another speaker. The volume slider needs PipeWire.

**M-C-r** is Uneri: whatever is playing, from any program, as a ring of something thick like oil. Low notes move the bottom of the ring, high notes the top, and a beat throws off drops that are pulled back in. It is as lively at 5 % of the volume as at 60, as `watari hear` measures against what it heard lately; the desktop's own drops do not move it. It is a window like any other (M-S-f fills the screen), and draws nothing in silence. Space plays or pauses, N and P are the next song and the one before, Q closes it.

**Song, artist and cover** come over MPRIS, in Uneri and in the rest of the island: from Spotify, an Apple Music client such as Cider, mpv, or a page in the browser. A page's title is cleaned up ("The Tests - Slow Honey (Official Video) - YouTube" becomes Slow Honey, by The Tests), and a YouTube video without a cover shows its thumbnail.

**M-M1-,** has the settings in one place: theme, accent, the size of everything, pointer, fonts, less motion, Enaga on the desktop, the fluid while typing, the Hyper key, the sounds and their volume, and your currency. ↑ ↓ choose a line, ← → change it at once, Enter opens a list. The theme has two choices in one line: ← → the pair, T its dark or light half. A new size of everything is only tried: the island asks whether to keep it, and goes back after 12 seconds without an answer. The converter, the launcher and Utakata share the currency; it is stored in `~/.config/utakata/utakata.toml`. Less motion also stops the windows from moving smoothly: on every desktop they jump to their places.

The line "Version" there says which version you have, and has a row for each thing `watari update` does: look for a newer one, update, go back, take only finished versions, look every day. Nobody is asked for a version until you press Look or turn on looking every day. Update and Back go on in a terminal, where sudo asks for your password.

**The song has the colours of its cover:** its place, the play button, the liquid in the bar and Uneri. Hue and strength are the cover's, the brightness is the theme's, so that it can be read in each of them (`hues.mjs`). In Uneri the full colours come up where it is loud, and in the drops. While the next cover is on its way the last song's colours stay, and without a cover, or with a grey one, it is the accent. The control centre stays neutral.

**Play, pause, seek and the next song come softly**, as a wave that is cut off is heard as a click. The song goes quiet, the player is told, and it comes up again (`watari fade`). The player's volume is never written: PipeWire has a second one beside it for each stream that no mixer shows, and only that one moves. Whoever sets the volume or mutes meanwhile is right. Should the island go in between, the song comes back by itself.

**What goes over the network** is in [PRIVACY.md](PRIVACY.md): the weather, exchange rates and music covers. Your location is never looked up.

### What is here

You can do without most of it: a desktop, a widget, the scratchpad, the clipboard history, the living wallpapers. **M-M1-,** has the line "What is here" for that,
with a switch for each. In a terminal:

```sh
watari without                          # what there is, and what is left out
watari without hyprland widget-convert  # leave these out
watari with widget-convert              # and bring one back
```

What is left out goes at once from the island, the launcher, the switcher and the list of keys, and nothing is loaded for it. Its key stays with the desktop, but opens nothing.
Nothing of yours is deleted: to-dos, notes and settings lie where they were, and are there again when you bring the part back. What stays says why. One desktop always stays, and the one
you are on cannot go. The names are in `~/.config/watari/without`, one on each line, with remarks after `#`; no update changes that file.

## The bar at the top

**M-S-b** moves the bar to the left or back to the top. Bar in the control centre (S) does the same, and the choice is the same on every desktop. A click on the clock, or dragging it towards the middle of the screen, opens the widget you saw last. A right-click shows the ways to leave, a middle click the launcher.

**The date** stands whole on a leaf of a calendar, beside the time at the top and under it on the left. The leaf turns at midnight. The left bar has the first letter of the desktop at its top: its name flows out when you change to it or point at it, and a click opens the list of desktops.

**The current layout** is a small drawing at the right of the bar on every screen, with one tile for each window of that workspace. M-Space goes to the next layout: the tiles in the drawing move as the windows do, and the pill briefly shows its name and its place among the three (Tall, BSP, Tabs). On xmonad M-M1-Space shows all seven and Maximised, then those you have added, drawn with your windows, and tries each as you go through them. On a screen that is taller than wide the layouts are turned.

**The signs in the bar are yours to arrange.** Press one and drag it to another place in the row; the others make room. Drag it onto the arrow at the inner end of the row to tuck it away, and out of the opened row to have it back. Escape while dragging puts it back. All of this is also in one list, with everything the bar can show: the launcher finds it as Bar, and in the control centre it is the small sign beside Bar (I). There each item is shown, tucked away or off (← →), Shift ↑ ↓ moves it, and "As at first" (R, twice) undoes every choice. The name of the desktop and the title of the window can be tucked away or off as well, but keep their place; the workspaces and the clock always stay. One choice counts for all screens and both edges.

**What is tucked away waits behind the arrow.** It is there only while something is behind it. A click on it, or M-M1-b, lets the row flow out to its whole length; where there is no room for that, what was tucked away hangs in a second row. The same click or key, Escape, or a moment after the pointer has left closes it. In the opened row ← → choose a sign, Enter uses it, Shift Enter does what a right-click does, Shift ← → moves it and E opens the list. With nothing tucked away M-M1-b opens the list.

Of the programs in the tray three are shown, and the others tuck away by themselves. Where the room is short, the words go first and then the least important icons, behind the arrow as well, so everything can be reached. A low battery, a lost network and a tray program that asks for attention come out by themselves for as long as that lasts; what is off stays off. The choice is under `"signs"` in `~/.local/state/island.json`; a name there that means nothing is ignored.

**Things in progress split off from the clock as a drop:** a song, a timer, a focus session, a recording, the next event, the microphone, a low battery. At most two show, the most important ones, one on each side of the clock. Each keeps its side, also when you change to another desktop. A click opens its widget, but stops a recording. A right-click pauses or resumes a song, a timer or a focus session, and mutes the microphone.

**The song in the bar is a thick liquid.** It lies at the bottom of the song's drop as far as the song has come, and what is heard enters at its front and runs back as low waves, so you see the last seconds of the song. A seek flows to its new place, and the next song runs in from the start. In the left bar it stands in the drop and rises. A song without a length, such as a radio station, has its surface alone. Paused it lies flat and nothing is drawn; with less motion, or on a machine that cannot keep up, it is a plain level that shows the place. Today and the player show the same liquid.

**What fills up is a liquid too, and each behaves by what it is.** Volume is water: it swings a little past its mark and settles. Brightness has no weight and lights up instead. The bar that a volume or brightness key brings out, and the main volume in Sound and the control centre, run from the accent to its companion, a neighbouring colour of the theme. A battery is heavy and takes in a drop with each percent while it charges, a download is pushed on by each piece that arrives, memory creeps, and the processor's cores are as choppy as they are busy. At rest they are plain bars, and on a slow machine, with a low battery or under Less motion they stay plain.

**Time is water in a round glass.** The wet part of the wall is the share, and half is a level line. A timer runs out: it swings a little with the seconds, what you add is poured in, and in its last ten seconds it rocks to and fro until the last drop falls. A focus session is a tide: it comes in slowly until the ring closes, and its break is the ebb. Paused, the water lies flat. In To-dos each one done falls in as a drop and makes the day's pool rise. In the bar the glass is too small for waves, so there it moves only when something happens to it, and in a timer's last seconds.

**Point at a workspace** to see small live pictures of its windows, also on a workspace that is hidden. You can drag a program's icon to another workspace. On niri this needs 26.12 or newer. An older one cannot take a picture of a window without putting it on your clipboard, so there they are boxes with icons.

## How it moves and sounds

Everything on the island moves like a fluid, with [Seseragi](../seseragi), an engine written for this. The bar and its panels run together where they touch, and the neck between them tears when they part. A movement can be reversed halfway without a jolt. When nothing moves, nothing is drawn. A notice leaves the pill as a drop. In the bar a workspace shows the icons of its programs, and an empty one is a dot. The mark on the current one runs to the next like liquid: drawn out, thin in the middle, whole again when it settles. The highlight under buttons, tabs and rows moves like honey: its front arrives first, and the rest follows slowly. With "Less motion", which the launcher and the settings have, everything settles at once.

**Moving through it makes small, soft sounds**, like creamy water: down a list the notes fall a little, up they rise, and a panel, a switch, a workspace, a bubble that bursts and a splash of colour each have their own, all of one scale. A key that is held gets softer and rarer. The last to-do or habit of today that you tick off has a sound of its own. "Drop" is the same in clearer water, for small speakers. In "dew", which is the default, nothing slides from one note to another: all of it is single drops. "Cream" is dew that pours. The volume is in the settings: 60 % is for a quiet room, and at 100 % you hear them next to music. M-C-S-s goes through dew, drop, cream and off. There is no sound while you type or point, on the lock, with do not disturb on, or during a recording that has sound.

## The lock and idle times

The lock shows your wallpaper. The windows leave, and a small snow-fairy bird flies out of the island and falls asleep in the picture: on a branch under the moon, in the tall grass, on the dragon's back or on the stone by the shore. On a picture of your own it sits on a branch. It wakes when you type, and the scene moves with it: buds open, fireflies come, embers glow, rings run through the sand. How much changes with each letter is random, so that nobody can count them. If it snows, rains or is foggy outside, it is so in the picture too. When you unlock, the bird flies home and the windows come back.

Just type; no key is needed first. Enter checks the password, Escape or Ctrl U clears it, holding Tab shows it for five seconds at most, and the media and volume keys work. The lock says in words what is wrong: a wrong password, too many tries and how long to wait, Caps Lock.

At the edge it shows the weather, the time of your next event, a timer, a low battery, the number of notices and the song, but never the title of an event or the text of a notice. `"lockTitle": false` in `~/.local/state/island.json` hides the song's name too. To see the lock without locking: `qs -p ~/.config/quickshell/island/door-demo.qml`.

**When you are away**, the screens turn off after 10 minutes and it locks after 15, or after 3 and 5 on battery. Once locked, the screens turn off after a minute. A video that asks to keep the screen awake is respected. The times are in minutes, under `"idle"` in `~/.local/state/island.json`:

```json
"idle": { "charger": { "dark": 10, "lock": 15 }, "battery": { "dark": 3, "lock": 5 } }
```

**On battery** a notice comes at 10, 5 and 3 %, each once, also while notices are quiet, and goes when you plug in. At about 2 % UPower puts the computer to sleep or switches it off; which one is set in `/etc/UPower/UPower.conf`.

**If the island crashes**, [shell.sh](../scripts/scripts/shell.sh) starts it again, waiting a little longer after each quick crash, and the reason is in `~/.local/state/island.log`. If it keeps crashing as it starts, a [plain bar](../quickshell/.config/quickshell/fallback/shell.qml) says so, with a Try again link, until it stays up. If the lock crashes, the screen stays locked and the lock is started again. The computer goes to sleep only once the screen is locked. If locking fails, the pill says **Can't lock** in red and the computer refuses to sleep until a lock works again, so it never wakes up unlocked.

**When a program needs administrator rights**, the island asks for the password. Escape refuses.

## The login screen

`./setup.sh login` installs it, through greetd. It looks like the lock, with your last wallpaper and theme. It has your user name and the password field, and Tab chooses the desktop to start. Without it, log in on a text console and run `watari run`.
