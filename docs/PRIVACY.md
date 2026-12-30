# What leaves this computer, and what stays on it

The desktop has no account and collects no usage data. It does not look for new versions of itself unless you turn that on, and it never asks the network where you are. A few parts do go online: the weather once you have chosen a place, exchange rates once you write a sum with money in it, and the cover of a song. This page lists each of them, and then everything that is kept on this computer.

It was written from the code and covers only the code in this repository. Firefox, or whatever else you run, has its own rules.

`~/.local/state`, `~/.cache`, `~/.config` and `~/.local/share` are the usual places. If you have moved them (`XDG_STATE_HOME` and so on), look there instead.

## What goes out by itself

| What | To whom | What it sends | When | How to switch it off |
| --- | --- | --- | --- | --- |
| **Weather** | Open-Meteo, `api.open-meteo.com` and `air-quality-api.open-meteo.com` | The coordinates of the chosen place, rounded to a hundredth of a degree, about a kilometre. No name, no key | Every half hour at most, while somebody is there, and every quarter of an hour while the weather is open. At the lock once an hour at most | It is off until you choose a place. Remove your places from the weather widget, and nothing is asked any more |
| **A song's cover** | Whichever server the player or the web page names. From Spotify, `i.scdn.co`; for a YouTube video without a picture of its own, `i.ytimg.com` | The address of the picture, which shows which song or video it is | When a song or video begins, whether or not the music widget is open. Not again while the picture is kept | There is no switch for it yet |
| **A new version** | The server that this folder was cloned from (GitHub) | Which version you have, and which git you use. No name, nothing about the computer | When you press Look in the settings; and by itself only if you turned it on, then once a day at most, and not on a low battery. It tells you, and installs nothing | It is off until you run `watari update daily on`. `watari update daily off` ends it |

Each of these servers sees your computer's internet address, as with every page you open.

**About covers:** a web page that plays something can name a picture too, and the desktop then fetches it by itself. That does not go through the browser, so its proxy or a VPN extension does not cover it, and a private window makes no difference. A VPN for the whole computer does cover it.

A page could use this to make your computer contact something in your own network, a router or a printer. So a cover is never fetched from this computer or from the network at home: not from `localhost`, not from a local name (`nas.local`, `router`), and not from a private or link-local address, whatever name leads to it. Redirects are checked in the same way and followed four times at most. Only `http` and `https` are allowed, and it gives up after 15 seconds or 12 MB. It cannot recognise a device at home that has a public address, as with IPv6. `watari/src/cover.rs` does this.

**A picture in a notice** (a notification) is an icon name, a file, or part of the notice itself. If it is an address on the network, it is not fetched, and the notice is shown without it.

## What goes out when you ask

| What | To whom | What it sends | When |
| --- | --- | --- | --- |
| **An update** | The server that this folder was cloned from, and those of [the setup](#while-setupsh-runs) for what has to be built | Which version you have, and which git you use | When you run `watari update` or `watari update look` |
| **Finding a place for the weather** | Open-Meteo, `geocoding-api.open-meteo.com` | The name you typed | When you search for it |
| **Exchange rates** | The European Central Bank, `www.ecb.europa.eu` | A request for the day's rates, without the sum or the currency | When there is money in what you write in the launcher, in the converter or in a note. Once a day at most |
| **Search the web** | DuckDuckGo from the launcher's last line; from Super+S the Arch wiki, Google, Hoogle, IMDb, the AUR, Stack Overflow, Wikipedia or YouTube | What you typed | When you choose it. It opens in your browser |
| **A link**, in what you copied, a note or an event, or Open-Meteo's name in the weather | The site it leads to | What your browser sends | When you open it. No title or preview is fetched before that |

Files are searched on this computer only. Your calendar is read from files that are already here (`~/.calendars`, `~/.local/share/calendars`, and those of khal and Evolution); the program you use for your calendar does the fetching.

### While setup.sh runs

It only uses the network while a step that you started is running. Packages come from Arch's mirrors. If Quickshell or Ghostty has to be built here, its recipe comes from Arch's `gitlab.archlinux.org` and its code from its makers (for Quickshell `git.outfoxxed.me`), with Zig from `ziglang.org`. xmonad, xmonad-contrib and xmonad-extras come from GitHub, and so does Stack where there is none or one older than 3.11.1, the libraries for them and for our own programs from Stackage, Hackage and crates.io, and the fonts from GitHub, each checked against a checksum. Stack fetches the Haskell compiler from `downloads.haskell.org`. Afterwards you get a new version with `watari update`, and nothing looks for one before that.

`./setup.sh rex` asks first. It fetches the installer of [Rex](https://superlogical.com/rex) from its makers (`pkgs.superlogical.com`) and puts a server on this machine, so that a Mac can reach its terminals. It is their program, with its own rules.

### Why an update can be trusted

An update comes only from the address that you cloned this folder from, only over an encrypted connection (https or ssh) or from a folder on your own disk, and only if it continues the history you already have: git checks each file against that history's checksums, and a history that was written anew is refused. Each finished version is signed too. The key that checks it is in the Watari you have installed, so a new version cannot bring its own: whoever takes over the repository could hide a version from you, but not send you a false one. Two things are taken on trust. One is the first clone. The other, only if you turned on `watari update newest`, is each change between two finished versions, as those are not signed.

### The programs of `./setup.sh demo`

The desktop needs none of these. If you do not run that step, none of this happens.

- **Neovim** fetches its plugins at the first start, from GitHub and one from Codeberg, and parsers for some languages. It also fetches any missing language servers (Bash, Haskell, Java, Lua, Markdown and Python), without asking, through [Mason](https://github.com/mason-org/mason.nvim) from GitHub, npm and the servers' own makers. If one cannot be fetched, it tries again at the next start. To stop that, take the names out of `lsp_services` in `nvim/.config/nvim/after/plugin/lsp.lua`.
- **Copilot** in Neovim starts by itself only if you are already signed in to it on this computer (`~/.config/github-copilot`). Then it sends what you write there to GitHub, as it does everywhere.
- **lazygit** fetches from the repository you have open about once a minute, and newer versions check GitHub once a day for a new lazygit. Both are its own defaults. In its settings, `git: {autoFetch: false}` and `update: {days: 0}` switch them off.
- **Atuin** keeps the history of your terminal here. Its sync and its update check are both off.

**NetworkManager** is not ours, but setup.sh installs it. On Arch it asks `ping.archlinux.org` now and then whether the internet is there. `man NetworkManager.conf`, under "connectivity", says how to change that.

## What is kept, and where

"Only you" means that other users of this computer cannot read the file. "As your home folder" means that they can if they can get into your home folder. Arch closes it for new users; `chmod 700 ~` does it by hand. The desktop encrypts nothing, so whoever has the disk can read it all, unless the disk is encrypted.

### What you copied

| Where | Who can read it | How long |
| --- | --- | --- |
| `~/.cache/cliphist/db`: text and pictures | Only you | The last 750, however old they are. A restart does not empty it |
| `~/.local/state/watari/copied-from`: which program each copy came from | Only you | As long as the copy |

**Never kept** is a copy that its program marks as a secret (this needs wl-clipboard 2.3 or newer), and anything copied in a password manager that Watari knows: KeePassXC, Bitwarden, 1Password, Proton Pass, KWalletManager, QtPass, Padloc, Secrets, Passwords and Keys, Authenticator, Ente Auth, Enpass, NordPass and Buttercup. `watari clipboard` lists them, and `watari clipboard never APP` adds one of your own.

**What it cannot recognise:** a password from the browser's own manager or from an extension in it, and one shown in a terminal. These are kept like any other text. Leave out the browser or the terminal if you copy passwords there.

**In Ghostty, selecting is copying.** Text that you only select there with the mouse is kept too. `copy-on-select = false` in `~/.config/ghostty/own` changes that. In our Neovim, everything you yank or delete goes to the clipboard as well.

To delete copies, open the list (Super+Y). Ctrl D twice deletes the selected one. Press Ctrl E first, and Ctrl D twice deletes everything kept from that program, Ctrl Shift D twice everything from all programs. In a terminal:

```sh
watari clipboard forget from APP
watari clipboard forget everything
```

What was copied last can still be pasted until something else is copied or you log out; `wl-copy --clear` ends that. Deleted copies are overwritten with zeros. On an SSD, or with btrfs, the disk may still hold the old blocks for a while, as with any deleted file.

### Notices

They are only in memory: up to 60 that wait, and the last 30 that are gone. They are never written to the disk, and a restart clears them all.

### Pictures and films

- **A screenshot** is in memory until you save it. A saved one is in your Pictures until you delete it; one you copied is in the clipboard history too. A saved one is as private as your home folder.
- **A recording** goes to your Videos and stays there, as private as your home folder. It has sound only if you choose the computer's or the microphone's.
- **The shelf** keeps no list of files you opened. It shows what is in Pictures, Videos and Downloads. Its thumbnails are in `~/.cache/watari/shelf`, readable only by you, and are deleted when their file is gone.
- **Covers** of the last 40 songs and videos are in `~/.cache/xw/covers`, readable only by you. They show what you listened to.
- **Moving to another desktop** (`watari to`) takes one picture of the screen, to show in between. It is in memory, readable only by you, and is gone at the next move or when the session ends.

Any program on this desktop can take a picture of the screen without asking you, as `grim` does. Most small Wayland desktops are like that. While the screen is locked, such a program gets nothing of what is behind the lock.

### Your notes, to-dos and dates

| What | Where | Who can read it | How long |
| --- | --- | --- | --- |
| Notes | `~/.local/share/utakata/notes`, each a plain Markdown file | Only you | Until you throw them away, and 30 days in the bin after that. The earlier versions of a note are kept beside it. "Out of the bin and out of the past" deletes both. If the folder is away and a note cannot be saved, it waits in `~/.local/state/utakata/unsaved` for the next start with that folder. What you typed since the last save, up to 0.6 seconds, is in memory (`$XDG_RUNTIME_DIR/utakata-typed`), in case Utakata is killed |
| To-dos, alarms, timers, habits, your last 20 sums, places, how long you worked in focus sessions, what you pinned to the shelf, and how often you open each program, panel and emoji | `~/.local/state/island.json` | Only you | Until you delete them. "Forget which panels, programs and emoji I use" in the launcher empties those counts |
| In xmonad, the workspaces you gave a folder: their names, the folders and the commands that start their programs | `~/.local/state/xw/projects` | As your home folder | Until you delete them |
| Which hints Utakata has shown you | `~/.local/state/utakata/hints`, only their names | As your home folder | Until you delete the file; then they come again |
| Timers in your notes, with their names | `~/.local/state/utakata/clocks.json` | Only you | Until they have rung or you end them |
| Whether Rokoku runs, and since when | `~/.local/state/rokoku/run.json` | As your home folder | Until you delete the file |
| Events you made here | `~/.local/share/xw/agenda.ics` | Only you | Until you delete them |
| The latest weather, with the coordinates of your places | `~/.local/state/weather.json` | Only you | Until the next answer, or until you remove the place |
| The latest exchange rates | `~/.local/state/watari/rates.json` | Only you | Until the next answer |

### Sound

The waves that move with the music listen to what goes to the speaker, never to the microphone, and only while they are shown. The level meters in the sound widget listen to the speaker and the microphone while you have it open. Both only draw how loud it is, and keep nothing.

### Names and logs

- **The login screen** remembers who logged in last and to which desktop, in `/var/cache/island-greeter`. Your theme, and a copy of your wallpaper if it is a picture of your own, are in `/var/cache/island-login`, readable only by you and the login screen.
- **The lock** never writes down what you type. After a few wrong passwords the system itself (`faillock`) makes you wait, and records when that was. How often the lock had to be started is in memory only.
- **Logs** are `~/.local/state/*.log`, `~/.local/state/watari`, `~/.local/state/utakata/utakata.log` and `~/.local/state/xw/xmonad.log`. They say what the desktop did and what went wrong. Almost all start empty each time; `xw/xmonad.log` grows. If the island crashes, Quickshell leaves a report with the end of its log in `~/.cache/quickshell/crashes`.
- **Your terminal's history** is fish's (`~/.local/share/fish/fish_history`), and with `demo` also Atuin's (`~/.local/share/atuin`). Both keep it until you delete it. A line that begins with a space is not kept.

### To delete all of it

`./setup.sh remove` takes the desktop off. At the end it lists what is still there, starting with what you copied, and gives the command that deletes each.

## What the lock screen shows

To anybody who stands in front of it:

- the time and the date
- while somebody uses the keyboard or the pointer, along the edge: the weather, the time of your next event (not what it is), a timer, a battery that is low or charging, that a recording runs, and how many notices wait. **Never a word of a notice**, nor which program it is from
- there, too, **the song:** its title, its artist and its cover. Its buttons work without the password

A timer or an alarm rings through the lock, without its name.

To keep the song's name and its cover off the lock, set `"lockTitle": false` in `~/.local/state/island.json`, with any editor. It takes effect when you save the file, and the island keeps it when it writes there itself. If there is a mistake in the file, the island says so the next time it has something to write, and leaves the file alone until you have fixed it.

Holding Tab, or holding the eye on the lock with the pointer, shows the password you are typing, for five seconds at most.
