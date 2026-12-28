# What is safe here, and what is not

Kazahana is new. One engineer designs and tests it, with Claude writing the code ([how](../README.md#how-it-was-made)), and nobody from
outside has reviewed its security. If your safety or your work depends on a locked screen, wait.

Another AI, GPT-6.3 Astra, reviewed the lock, the clipboard, updates, moving between desktops and sound. On 26 December 2026 it said to keep Kazahana off a machine
that must stay locked or that has the only copy of your work. The 20 faults it named that day have a fix, and it has not looked again.

The lock was tried by checks without a screen, in virtual machines, and on 27 December 2026 on a rented machine with an RTX 4060 Ti. What was done and what came of it is in [docs/security.md](../docs/security.md).

## If you find a security hole

Please do not open an issue. [Report it in private on GitHub](https://github.com/NeshHari/Kazahana/security/advisories/new) and say how to reproduce it. You get an answer, and a credit if
you like. There is no bounty. Only the newest state of `main` gets fixes.

## The lock

**What it does**, on xmonad with Minato, as its checks show:

- It covers every screen, including one that is plugged in while it is locked.
- Only the right password opens it. The system checks it (PAM), and a few wrong ones make you wait. The password is written to no file and no log.
- If the lock's program dies, the screens stay black and locked, and it is started again. If Minato dies, its small guard starts it again, black and locked.
- While it is locked, no program gets a picture of the desktop, and no key reaches a window. The keys for sound, music and brightness still work.

On niri and Hyprland the same lock runs. If it dies, the screens stay locked and it is started again. If the script that starts it (`lock.sh`) is killed too, nobody
starts it: log in on another console (Ctrl+Alt+F3). For niri, run `~/scripts/lock.sh` there with that desktop's `WAYLAND_DISPLAY`. Hyprland itself says on the screen what to type.

**What it does not do:**

- **Stop a program that already runs as you.** When a lock dies, Minato accepts only a lock that it started
  itself in its place. But a program that runs as you can read your files and press keys anyway, and no lock stops that.
  On niri and Hyprland it can also put its own lock in the place of a dead one, or open it.
- **Lock other consoles.** If you are logged in on another one (Ctrl+Alt+F3), anybody at the keyboard can use it. If you started the desktop
  by hand from a console, and Minato and its guard both die, and what starts in their place cannot be locked either, you are back on that console: the screen is black, but it takes what is typed.
- **Stop somebody with a screwdriver or a USB stick.** Nothing here is encrypted. Use disk encryption for that.
- **Clear a typed password from memory at once.** Its bytes can stay in the lock's own memory until it is opened. Only root can read that, or whoever reads swap or hibernation from a disk that is not encrypted.
- **Hide everything.** Among other things it shows the time, the song with its cover, when your next event is, and how many notices wait, never their text ([all of it](../docs/PRIVACY.md#what-the-lock-screen-shows)).

**Tried on a real graphics card** on 27 December 2026, on all three desktops: a wrong password is refused and the right one opens it. With the lock's program killed ten times on each,
and its outputs taken away and put back, no window was ever in the picture. Waking from sleep, a real monitor's cable and a laptop's lid have not been tried.

## The clipboard

**What it does:**

- What you copy stays on this computer, in a file that only you can read.
- It does not keep what a program marks as secret, or anything copied while a password manager it knows was in front.
  `watari clipboard` lists those, `watari clipboard never APP` adds one.
- `watari clipboard forget everything` empties it.

**What it does not do:**

- **Recognise every password.** One copied from the browser's own manager, an extension or a terminal looks like any other text. It is
  kept, unencrypted, among the last 750 copies, even after a restart.
- **Keep other programs from reading it.** Any program that runs as you can read it.

## Updates

**What they do:**

- `watari update` takes a version only if it is signed, with the key that came with the version you have ([watari/signers](../watari/signers)).
  A new version cannot bring its own key, so whoever takes over the address you cloned from cannot send you one.
- Before that nothing of it is built or run, and nothing on your computer changes.

**What they do not do:**

- **Check the first clone.** Only https does that.
- **Check `watari update newest`.** What lies between two finished versions is not signed, and it says so.
- **Make sure that you hear of a new version.** Whoever controls the address can hide one.
- **Say that a version has no faults.** The signature says who made it, and no more.

## Every program that runs here

It can take a picture of the screen, read the clipboard and type keys, without asking you. Do not run a program
you do not trust here. If you need it all the same, put it into a sandbox.

**In a sandbox**, on Minato: Flatpak and others can mark a program as sandboxed (`security-context-v1`). Such a program gets its own windows, the keys
typed into them, and the clipboard while one of them has the focus. It cannot see the screen or other windows, send keys or move the pointer, watch the clipboard,
draw over everything, lock, change the screens, or learn when you are away. For a picture of the screen it has to ask the desktop portal, and that asks you. `minato/checks/boxed` has the full list.

**What it does not do:**

- **Recognise a sandbox that does not mark its programs.** Newer versions of Flatpak do; without the mark, Minato treats a program like any other.
  This was tried with a made-up sandbox and a browser in it, not with Flatpak itself.
- **Separate X11 programs from each other.** A program that may use X11 can see the windows of all other X11 programs, read their keys and type into them, in a sandbox or not. `flatpak override --nosocket=x11 --nosocket=fallback-x11 APP` stops it.
- **Close what else a sandbox lets through**, such as your files or the network. Minato controls only the screen, keys and the clipboard.
- **Work the same on niri and Hyprland.** What they keep from a sandbox is up to them.

What leaves the computer, and what is stored where, is in [docs/PRIVACY.md](../docs/PRIVACY.md).
