# Security checks

What was checked before 0.1.0, how, and with what result. What each part promises, and how to report a hole, is in [SECURITY.md](../.github/SECURITY.md).

## Scope and threat model

In scope: somebody at the keyboard of a locked screen, other users of the same computer, and hostile text or files that reach the desktop (names of
files, networks and devices, window titles, notices, songs, copied text, calendars, sums).
Out of scope: a program that already runs as you, root, somebody who has the disk, and faults in what this is built on (PAM, Quickshell, Smithay, niri, Hyprland, the kernel).

## Verified checks

**Linux** is aarch64 without a screen, **guest** a QEMU machine with a software graphics card, **VM** Arch in VMware on a Mac, and **card** a rented virtual
machine with an RTX 4060 Ti passed through to it and a Core i5-11400, on which `setup.sh` had put the desktop. No monitor was attached: its outputs had a virtual one. All results are from 27 December 2026.

| Check | Command or method | Where | Result |
| --- | --- | --- | --- |
| Only the right password unlocks | 31 PAM error codes, broken PAM rules, PAM's process killed or hung; `tests/check/run w-lock-wrong w-lock-hard w-lock-rough` | Linux | locked after each |
| The lock's program dies | `tests/check/run w-lock-robust w-hypr-lock`; on the card's machine killed ten times each on xmonad, niri and Hyprland, recorded at 60 frames a second | Linux, guest, card | black, then the lock again; no frame shows the open window |
| Minato dies while locked, its guard too | `minato/check lock`; on the card's machine each killed, then both at once | Linux, card | black for about two seconds, then locked: Watari starts both again |
| Screens change while locked | the card's output taken away and put back three times, a second one added, on all three desktops | Linux, card | locked, no window seen |
| The password is written nowhere | arguments, environments, new files, core dumps and the journal searched for it | Linux, card | not found. It can stay in the lock's own memory, see SECURITY.md |
| Hostile names run nothing | `tests/check/run w-odd-files`; names with `$( )`, backticks, quotes, a leading `-` and HTML as files, notices, songs, titles, Wi-Fi, Bluetooth and tray | Linux, VM | shown as text, nothing ran, no address was asked |
| Sums run nothing | 11.2 million made-up inputs for the island, 0.8 million for Utakata; there is no `eval` | Linux | nothing ran, no crash |
| Nothing listens on the network | `ss -ltnup` as root | Linux, card | none of our programs |
| Other users cannot get in | modes of sockets and private files; X11 tried as a second user | Linux, card | runtime folder 0700, private files 0600, X11 refused |
| Known holes in the Rust libraries | `cargo audit`, `cargo deny check`, builds with `--locked` | Linux, card | no vulnerability. Four advisories without a fixed version: `paste`, `ttf-parser` and `cgmath` are unmaintained, and one function of `cgmath` that nothing here calls is unsound |
| The installer keeps your files | `tests/check/run w-setup`; on the card's machine, which had a login screen of its own: installed, removed, installed again | Linux, card | asks before it moves anything. `./setup.sh remove` put the old login screen back to the byte, and left no file of ours in the system |
| Updates are signed | `tests/check/run w-update`; on the card's machine one signed version, one signed with another key, one not signed | Linux, card | the first was taken, the other two refused with nothing changed |

## Outbound network

No telemetry, no account. This is every address that the desktop's own code asks. When and what it sends is in [PRIVACY.md](PRIVACY.md#what-goes-out-by-itself).

| Address | For | Asked |
| --- | --- | --- |
| `api.open-meteo.com`, `air-quality-api.open-meteo.com` | weather | only after you chose a place |
| `geocoding-api.open-meteo.com` | finding that place | when you search for it |
| `www.ecb.europa.eu` | exchange rates | when you write about money, once a day at most |
| the address that a player or web page names, often `i.scdn.co` or `i.ytimg.com` | a song's cover | **by itself** when a song begins. Never an address in your own network. There is no switch yet |
| the server you cloned from | updates | when you ask; daily only after `watari update daily on` |

`setup.sh` and `watari update` also fetch packages and sources while they run ([list](PRIVACY.md#while-setupsh-runs)). NetworkManager, which is not ours, asks `ping.archlinux.org`.

## Caveats

- No independent person has audited this. These checks were written and run by the same hands as the code.
- The lock leaves the password to the system's PAM. If your PAM rules let somebody in, so does the lock.
- Read `setup.sh` and `setup/` before you run them. They say what they will do and ask, but there is no dry run.
- Not tried yet: waking from sleep (the lock comes first and the rented machine did go to sleep, but it does not wake, with this desktop or without), pulling a real monitor's cable,
  a laptop's lid, a fingerprint reader, a real Bluetooth device, and AMD or Intel graphics.
