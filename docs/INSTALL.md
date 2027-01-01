# Installing, updating and uninstalling

The short version is in the [README](../README.md#install).

## What you need, and the first run

You need Arch Linux, or Arch Linux ARM, already installed and online, and an ordinary user who may use `sudo`, not root.

| | |
| --- | --- |
| Download | about 1.4 GB: 800 MB of packages, the rest mostly Haskell's compiler |
| Room | about 11.0 GB: 4.7 GB of packages, 0.8 of it pacman's downloads, 4.2 GB for xmonad and its compiler, the rest for the other builds. On ARM about 4 GB more while Ghostty is built, which are free again afterwards |
| Time | Roughly 20 to 30 minutes on an ordinary PC with 4 processors, which is an estimate. Measured on a fresh x86_64 Arch: 31 minutes with 4 slow processors (a Xeon at 2.2 GHz), and 5 minutes on a fast rented machine (a Ryzen 9 9950X) whose package mirror was already warm. The 31 minutes include building Quickshell, which is only needed when Arch's own was made for an older Qt. On ARM Ghostty is built too: the Starter Kit took 23 minutes in a virtual machine with 4 processors on an Apple M5 Max, the last 12 of them for Ghostty alone |
| Memory | 8 GB is comfortable. With less, fewer programs are built at once |

The setup script targets Arch; the Rust and QML parts can also be built alone on other distributions ([parts](PARTS.md)). All of this is new, so try it first in a virtual machine or on a spare computer.

Clone it without `--depth`, into a folder that can stay where it is: the settings in your home folder will be links into it.

First update the system and install `git`, which a fresh Arch lacks.

```sh
sudo pacman -Syu --needed git
```

Then, once pacman is done (it asks questions, and would take the next lines for answers):

```sh
git clone https://github.com/NeshHari/Kazahana.git ~/kazahana
cd ~/kazahana
./setup.sh
```

**Only xmonad?** `./setup.sh kit` in place of the last line installs the XMonad Starter Kit: all of Kazahana, with xmonad as the only desktop.
It asks no list of parts, says what it will do, and asks once whether to begin. `./setup.sh with niri` or `with hyprland` adds a desktop later. [What is where in the config](XMONAD.md#where-to-change-what), and [recipes](XMONAD.md#recipes) for more.

**Everything it asks comes first**, in this order:

1. **What do you want?** A list with xmonad, niri, Hyprland, Utakata, Rokoku, the clipboard history, the login screen and the two-in-one keys. A number takes one out or puts it back, Enter goes on. All are on but the two-in-one keys, which change the keyboard everywhere. One desktop always stays. The widgets are not in this list: you take those out later, in the island's settings.
2. **Only if it concerns you:** whether it may replace PulseAudio with PipeWire, and what to do with settings of your own that are in the way.
3. **Begin?** Before that it says what it will install, how much it downloads, how much room it takes and how much there is, and about how long it takes. Until you say yes nothing is changed.
4. **Your password,** once, through `sudo` itself. The setup never sees it. sudo forgets it when the setup ends, and programs that are being built or downloaded cannot use it.

Then it works alone, and you can leave. Each step has a line that says what it is doing now. What the compilers say goes into `.setup/log/`, a file for each step.

**What it does when something is in the way:**

- **It never overwrites a settings file in your home folder.** If you have your own for the same place, it names each one before it begins, and you choose: it puts them aside, into `~/.local/state/kazahana-before`, and `./setup.sh remove` puts them back exactly as they were; or they stay where they are, and those programs run with your settings instead of Kazahana's. Your login shell is not changed.
- **If it is interrupted**, by you, by a lost connection or by a power cut, run `./setup.sh` again. It goes on where it stopped, with the same answers. If the machine slept for a while, sudo may ask for the password once more. If there is too little room for what is left, it asks before it goes on.
- **If a step fails**, the others are still done. At the end it says in plain words what was wrong and what to do about it. Then run `./setup.sh` again: it does only what is left.
- **If Quickshell cannot be built** but Arch's own starts, the setup goes on with that one, and its last line says how to build it later.

## The first start

The setup's last line says what to do now: restart, if the kernel was updated or the login screen is new, or else log in on a text console (Ctrl+Alt+F2 opens one) and run `watari run`. If the desktop still needs a step, that line names it. The desktop runs without `utakata`, `rokoku`, `fonts`, `keys` and `login`.

**Never used a desktop like this?** Read [the first hour](FIRST-HOUR.md): eight keys, and how to get out of anything. **Super+Shift+/** shows every key. Some pages and the list of keys write them short, with M for Super, S for Shift, C for Ctrl and M1 for Alt: M-S-/ is that same key.

## What was tried

From 26 to 28 December 2026 the full setup ran on a fresh x86_64 Arch, at the first try each time: on a small machine without a screen, where it was also removed again, and on seven rented virtual machines with real NVIDIA cards (two RTX 4060 Ti, three RTX 5060, an RTX 5060 Ti and an RTX 5070, one beside an Intel processor, the others beside AMD's), where the desktop then ran.

`./setup.sh kit` ran on two of its own:

- **x86_64,** on the machine with the Intel processor, in 5 minutes, with Arch's packages and Rust's libraries already there. An attempt before it had stopped at xmonad, because Arch's Stack was too old for the compiler. The setup now brings a newer one.
- **Arch Linux ARM,** in VMware on 27 December, from which the desktop and its packages had been removed before: 23 minutes, 13 GB at the most and 9.5 GB in the end. After a restart the login screen, the lock, a recipe, a theme, niri added later and `remove` worked. sudo asked for no password there, so that question was not tried.

The whole setup, with all three desktops, was last run on ARM on 31 December 2026, in VMware; only xmonad was started there. It was never tried on AMD or Intel graphics, nor on a PC that is not a virtual machine. If the desktop does not start, `watari doctor` says what is missing.

## The steps

`./setup.sh` does all of them. Each can also be run alone, as in `./setup.sh minato`. Then it begins at once and asks only for your password; `rex` and `remove` ask whether to go on. Run `packages` first, as the others need what it installs:

| Step | What it does |
| --- | --- |
| `packages` | installs what is needed with pacman, niri and Hyprland included, and updates the system. Turns Bluetooth on if the machine has it |
| `minato` | builds the compositor, which draws the windows where xmonad puts them |
| `watari` | builds the program that starts the desktops and moves between them |
| `utakata` | builds the scratchpad |
| `rokoku` | builds the clock that shows how long something has run |
| `dotfiles` | links the settings into your home folder, and sets the fonts of GTK programs. `remove` restores the old ones |
| `fonts` | downloads the fonts of the themes, about 40 MB |
| `xmonad` | fetches, patches and builds xmonad, xmonad-contrib and xmonad-extras. The longest step. It stops if there is an xmonad config in `~/.xmonad`, because xmonad would use that one; `./setup.sh` offers to put it aside |
| `keys` | sets up the two-in-one keys through keyd, on text consoles too: Caps Lock and left Ctrl are Escape when tapped and Ctrl when held, Tab and backslash are Super when held. With them, Caps Lock is not the Hyper key any more. `sudo systemctl disable --now keyd` gives you the old keyboard back. If you already have a keyd config, the step leaves it alone and stops: copy what you want of ours into it, add the line that the step prints to mark it as merged, and run the step again |
| `login` | installs the login screen, through greetd. If another login screen is on, that one stays, and Kazahana is among its desktops; the step says how to change over and does not touch greetd. It waits for Quickshell, and if that does not start, greetd stays as it was. An existing greetd config is kept as `config.toml.before`, your later changes to it as `config.toml.yours-` and the date |
| `vmware` | only done in a VMware virtual machine, where Hyprland and the login screen need it. It can run before or after `login` |
| `quickshell`, `demo`, `rex` | optional, only when named: rebuild Quickshell after a Qt update (`watari doctor` says when, and `packages` does it too), [the demo programs seen in the pictures](TERMINAL.md#the-terminal), or the Rex terminal server via its upstream installer |
| `remove` | only when named: uninstalls everything but the packages and this folder |

Four more words in place of a step:

- `./setup.sh kit` is the [XMonad Starter Kit](#what-you-need-and-the-first-run): everything, with xmonad as the only desktop.
- `./setup.sh again` does everything once more with the answers you gave, and asks only for your password.
- `./setup.sh choose` asks everything anew.
- `./setup.sh help` prints this list in short.

## Taking a part away, and bringing it back

`watari without` lists what you can do without: desktops, widgets and programs. `watari without NAME` hides a part at once, but it stays on the disk. This also takes it off the disk:

```sh
./setup.sh without niri
```

It says which packages go, how much room that gives and what of yours stays, and asks once. Packages that something else needs, or that were there before Kazahana, stay. So do your notes, to-dos and settings. It never takes the last desktop, nor the one you are on. No update brings the part back; this does: `./setup.sh with niri`.

## An update

From any folder:

```sh
watari update
```

It says what is new, builds the new version beside the one you have while you go on working, tries whether it starts, and only then asks for your password. The new version is on when you log out and in again; until then nothing changes. What you do without stays away.

| Command | What it does |
| --- | --- |
| `watari update look` | says whether there is a new version, and installs nothing |
| `watari update back` | goes back to the version before, without building; also from the next login on |
| `watari update daily on` | looks once a day and tells you. This is off until you turn it on |
| `watari update newest` | follows every change instead of the finished versions; `steady` goes back to those |

If the new version needs another package, it names it and stops. If it brings its own version of a file that you changed in this folder, yours stays, nothing is updated, and it prints the commands to put yours aside. [Your own settings files](ARCHITECTURE.md#your-own-apart-from-the-repo) never get in the way of an update.

An update comes from the address that git calls `origin` in this folder, the one you cloned from unless you changed it, and `watari update look` names it. Each finished version is signed, and `watari update` takes it only if the Watari you have knows the key, so whoever takes over that address cannot send you one. What `watari update newest` brings is not signed: with it, whoever can write there decides what is built and run on your computer. To change to somebody's fork, which has another key, pull it by hand and run `./setup.sh again`.

If you change the source here yourself, `./setup.sh again` builds and installs what is in this folder.

## Uninstalling

Log out, log in on a text console and run `./setup.sh remove`. It says what it will do and asks once. It restores the old settings of greetd and GTK, puts back your own settings that it had put aside, removes empty folders that the desktop made, and keeps and names any file that was changed. At the end it lists everything that stays, with the command to remove it: the packages, this folder, your notes, and the clipboard history, which may contain passwords you copied. To empty the clipboard history first, run `watari clipboard forget everything` before you uninstall. If the step cannot finish, for example because pacman is busy, run it again.

## If the login screen does not let you in

Ctrl+Alt+F2 is a text console. Log in there and run `sudo systemctl disable greetd`.

## Keyboard, graphics cards and screens

- **Keyboard:** the login and every desktop use the layout that `localectl` shows; `sudo localectl set-x11-keymap de` sets a German one. Our shortcuts go by the character on a key, except the digits, which go by position: M-1 to M-9 are the row above the letters on every layout. [A few with punctuation do not work on some layouts](ARCHITECTURE.md#the-keyboards-layout).
- **NVIDIA:** install NVIDIA's own driver first; [the Arch wiki](https://wiki.archlinux.org/title/NVIDIA) says which one your card needs. The setup and `watari doctor` say if it is missing. The desktop ran on real NVIDIA cards (a GTX 1660 Super, an RTX 4060 Ti, an RTX 5060, an RTX 5060 Ti and an RTX 5070) in rented virtual machines, with the description of a monitor in place of one.
- **Two graphics cards:** on xmonad only the first card with a screen is used, and a screen on the other stays dark. `watari doctor` names such screens. `MINATO_CARD=/dev/dri/card1` in `/etc/environment` chooses another.
- **Screens:** each desktop puts them side by side. For another arrangement write [kanshi's profiles](../kanshi/.config/kanshi/config) into `~/.config/kanshi/own`; `wlr-randr` lists the names. The island is on every screen.
- **Wi-Fi in the island** goes through NetworkManager. The setup installs it but does not start it, as another program may already manage your network.
