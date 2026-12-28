# Contributing

Thank you for wanting to help! Ideas, feedback, fixes and new widgets are all welcome, and so are questions.

The most useful thing today is a report from your own computer, most of all with AMD or Intel graphics or on a laptop: so far Kazahana has run in
virtual machines, eight of them with a real NVIDIA card. Try it, and open an issue to say what happened, even if everything worked. If you have two minutes more, run
`minato/hardware/report` from a text console: it writes down how Minato does on your graphics card, and sends nothing.

**What you send in gets the licence of the part it goes into**, and stays yours: GPL-3.0-or-later for code, BSD-3-Clause in `patches/`
and `xmonad/`, CC BY-SA 4.0 for pictures. The details are in [LICENSING.md](../docs/LICENSING.md). Please ask before you write something big.

## Find your way

[docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md) says where everything is, and lists the steps for adding a widget, a
key, a theme, an effect or a check. `tests/dev/new` creates the first files for most of them.

## Four rules

**1. Never edit a generated file.** Its first line says where it comes from. Change the source, run the command, and commit both:

| You change | You run |
| --- | --- |
| `keys/keys.toml` | `python3 keys/build` |
| `themes/*.toml` | `python3 themes/build` |
| `seseragi/` | `node seseragi/build` |
| a shader in `seseragi/` | `seseragi/shaders/build.sh`, then `node seseragi/build` |

**2. The contracts pass in every commit.** They check what several files have to agree on: every key is in the list, every
colour comes from the theme, Escape closes everything.

```sh
python3 tests/check/contracts                    # a few seconds: Python 3.11, and node for some
git ls-files -z '*.test.mjs' | xargs -0 node --test
tests/check/run contracts keys palette           # the real desktop without a screen: needs nix
```

In `watari/`, `utakata/`, `minato/` and `suikin/`: `cargo test`. After changing Rust code, `tests/check/style mend` formats it and
`tests/check/style` runs clippy. If you could not run something, just say which.

**What GitHub checks.** Each push and pull request runs the first two of these, `tests/check/style layout`, `python3 keys/build --check`,
`python3 themes/build --check` and `tests/check/scripts`, and a syntax check of each shell script ([check.yml](workflows/check.yml)). A red
cross says which one failed, with the same message as on your computer. Nothing there opens a window, draws, or builds Minato or the xmonad
config, so green does not mean that it works. Say what you tried on a screen.

**3. No River source in Minato.** Minato and the patches in `patches/` are written from River's published protocol files, which are free to
use. Please do not read or copy the source of River, of its forks or of patches to them when you work on these two: it is GPL version 3
only, and Minato is GPL-3.0-or-later and the patches BSD-3-Clause. If you know that source well, please leave these two to others;
everything else is open to you. In every part, ideas from other desktops are welcome and
[are credited](../docs/CREDITS.md), but not their code, pictures or names. Anything that does come from others is listed in [THIRD-PARTY.md](../THIRD-PARTY.md), with its licence.

**4. Say what you tested, and on what.** Give the machine with every number you measured, and whether it was a virtual one. Name what you could not try.

## How it should feel

Every action has a key. Escape always goes back. What cannot be undone asks twice. Everything that moves uses the springs of Seseragi, and with
"less motion" it hardly moves at all. Write plain, short words, on the screen and in commits.

## Sending it

Small commits, one thing in each, with a first line that says what changes for the user. In the pull request: what you did, how
you tried it, and a picture if the change is visible. Please write it yourself, or say so if a program wrote it with you.

Questions: [open an issue](https://github.com/NeshHari/Kazahana/issues/new/choose). Security holes, in private: [SECURITY.md](SECURITY.md).
