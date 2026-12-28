# Stand-ins for graphics cards

Minato has run on [eight real cards](../../WAYLAND-STATUS.md#the-desktop-on-a-real-nvidia-card), all from NVIDIA: a GTX 1660 Super, two RTX 4060 Ti, three RTX 5060, an RTX 5060 Ti and an RTX 5070, rented as virtual machines, with a made-up description in place of a monitor. It has not run on graphics by AMD or Intel. This folder emulates such cards until somebody with a real one runs `minato/hardware/report`.

**A stand-in is not the card.** It follows what a driver's source or a recording says. Anything else, only a real card can show.

## The tools

| Command | What it does | What it shows | What it cannot show |
| --- | --- | --- | --- |
| `minato/hardware/shaders` | Compiles every shader of Minato and Smithay with Mesa's compilers for 37 chips, without drawing | That the chip's compiler accepts them, and how long the programs get | What they look like and how fast they are; NVIDIA's own compiler, which may not be redistributed in this form; nouveau for cards after Volta |
| `minato/hardware/card start NAME` | Runs Minato on a stand-in for one of the real cards in `cards/`: its planes, formats, sizes and properties as recorded by [drmdb](https://drmdb.emersion.fr), the kernel's rules for commits, and the driver's habits from `habits` | That Minato copes with a card of that shape, asks only for what it has, and shows the right picture | Speed, tearing, real timing and colours; driver behaviour that is not in `habits`. The processor draws, not the card's driver |
| `minato/hardware/faults` | Runs test cases on such a stand-in. Most are faults: lost or repeated flip events, refused commits, unplugged screens, sleep, a driver reset, a card that vanishes. Others are games, films, high resolutions and several screens | That Minato survives, responds, and has a picture again afterwards | Whether a real card fails in the same way. A real reset can end the program from inside its driver |
| `minato/hardware/matrix` | Runs all those cases on the cards you name and writes the results as a table | The same. It takes hours, so `minato/check` leaves it out | |
| `minato/hardware/pairs` | Runs 20 cases with two stand-ins in one computer: in either order, unmarked, asleep, broken, without connectors, coming and going | Which card Minato takes, and what happens to screens on the other | How long a real card takes to wake, whether it can show what the other drew, and how fast |
| `minato/hardware/vkms` | Starts a small virtual machine with the kernel's virtual card, vkms, in several shapes: no cursor plane, overlays, two screens, forty replugs in a row, unplugged for good | That Minato works with the kernel's real code for commits, planes, colours and hotplug. The kernel's checksum of the finished frame shows what reaches the screen | Anything about a vendor's driver |
| `minato/hardware/report` | For a volunteer with a real card: takes two minutes and ends with a text that you can read and then send, or not. Tried on the screen of a VMware machine | How Minato does on that card | |

You need `cargo build --release` in `minato/` and in `minato/hardware/`, and the checks' tools (`nix-build tests/check/tools.nix -o tests/check/.tools`). `shaders` and `vkms` fetch the compilers and a kernel through nix the first time.

`minato/check hardware` compiles the shaders for all chips and runs the most important faults, in 75 seconds. A known fault can be listed in `known`: the check then reports it as "known, not fixed", and fails once the fault is fixed but still listed.

## What is still wrong

Found on the stand-ins and not fixed. Details are further down.

| What you would see | On which cards | The command that shows it |
| --- | --- | --- |
| A screen on the second card of a computer with two stays dark. The log names it | any two cards | `minato/hardware/pairs amd-vega-apu+nvidia-rtx4060 other_plug` |
| Night light does nothing | NVIDIA's own driver before 545 | none: the case `night` passes, because the picture stays right. N2 |
| Of two 4K screens at 144 Hz the second stays dark | RX 6400 and 6500 XT | `minato/hardware/faults amd-rx6500 two_sharp` |
| Nothing, but each pointer movement redraws the whole frame | those without atomic commits: `nouveau` by default, and Radeons up to about 2012 | `minato/hardware/faults nouveau-gtx1060 pointer`, `minato/hardware/faults amd-hd6450 pointer`. N4 |

## The results

The results below are of December 2026. In them:

- **passed**: Minato survives, responds, and the card shows what Minato draws.
- **fixed**: the case failed at first, Minato was changed, and it passes now.
- **fails**: it still fails.

Seven cases are newer than the results and are not in them: `connector_denied`, `flip_denied`, `flip_refused`, `flip_busy`, `flip_pulled`, `mode_returns` and `locked_dead`.

The NVIDIA, AMD and Intel fixes were made separately and then joined. After that a sample of 226 runs was done, with each of the 61 cases of that day at least once and all 18 cases of `pairs` on one pair. Only what is listed above failed. The full runs were not repeated.

## NVIDIA cards

**These are stand-ins: recordings of real cards, with habits read in NVIDIA's sources. NVIDIA's own EGL and shader compiler did not run for the results in this section.** They did on the [real cards](#what-was-tried-where).

There are thirteen recordings with NVIDIA's own driver, one of them of a card without connectors, and four with nouveau. drmdb has no desktop RTX 4060, no RTX 3050 with NVIDIA's driver and no plain GTX 1660, so their nearest relatives are used, under their own names.

A recording does not say which driver release it comes from. The release was inferred from what the card offers (sync objects, gamma tables, new properties), and each file says so. `card start nvidia-gtx1650:565.77` emulates another release on the same card, and `nvidia-gtx1650,away-turns-off=1` another habit, here that of `fbdev=0`.

What the release changes, read in 525.147 to 621.73 (`habits` names the files):

| From | What is new | Before |
| --- | --- | --- |
| 545 | A gamma table (`GAMMA_LUT`), so night light | None: night light does nothing, see N2 |
| 555 | Sync objects: explicit sync for programs | None |
| 560 | A commit can carry a fence (`IN_FENCE_FD`) | Refused. Minato has to wait for the drawing itself |
| 570 | `fbdev=1` by default: a text console of its own | The screens go off when the console changes |
| 595 | `modeset=1` by default | Without it Minato sees no card at all; distributions set it |

All releases have these in common. By default the driver has no vblank events. If it never reports a frame as shown, it answers "busy" to everything until a blocking commit comes. Unless `NVreg_PreserveVideoMemoryAllocations=1` is set, the card's memory is lost in sleep. NVIDIA's open and closed kernel modules share the source for this part, so the stand-in does not tell them apart.

### Card, driver and case

All 40 cases ran on the twelve with connectors, with the driver release in brackets: GTX 1050 Ti (535), GTX 1060 laptop (535), RTX 2060 (535), RTX 3060 Ti (535), RTX 3060 (550), RTX 4060 Ti (550), GTX 960 (555), GTX 1650 (570), GTX 1050 laptop (580), GTX 1660 SUPER (610), RTX 4060 laptop (610), RTX 5060 (610). The result was the same on all of them:

- **Fixed**: `flip_stuck`, `link`, `sleep`, `sleep_off`, `sleep_whole`, `sleep_stuck`.
- **Passed**: `plain`, `unready`, `pointer`, `flip_lost`, `flip_twice`, `late`, `no_memory`, `no_space`, `busy`, `test_refused`, `no_picture`, `no_buffer`, `no_table`, `night`, `console`, `console_busy`, `mode_refused`, `mode_dark`, `other_screen`, `plugged`, `two`, `lost`, `dark`, `dark_stuck`, `dark_refused`, `out`, `rates`, `layouts`, `cursor`, `cursor_72`, `cursor_200`, `cursor_400`, `rhythm`, `gone`.
- **Not possible** on the GTX 1050 laptop, which has one connector: `two`, `out`, `rates`.

`night` passes before 545 only in the sense that nothing bad happens; the colours do not change.

The 14 cases in which the release could matter also ran with the RTX 4060 laptop as 535, the GTX 1650 as 560, the same with `fbdev=1`, and the RTX 5060 as 610 with `fbdev=0`. `flip_stuck`, `sleep_whole` and `sleep_stuck` were fixed; `plain`, `unready`, `pointer`, `night`, `console`, `console_busy`, `two`, `dark`, `dark_stuck`, `out` and `rhythm` passed. `fbdev` is emulated by the habit `away-turns-off`.

With nouveau, from the kernel, the same 40 cases passed except for these:

| Case | GTX 750 Ti, Linux 5.10 | GTX 1060, Linux 6.18 | GTX 1070, Linux 5.6, atomic commits on | RTX 4090, Linux 6.18 |
| --- | --- | --- | --- | --- |
| `pointer` | **fails** | **fails** | passed | **fails** |
| `link` | fixed | fixed | fixed | fixed |
| `sleep`, `sleep_off`, `sleep_whole`, `sleep_stuck` | passed | passed | fixed | passed |

### What was found on them

- **N1. One frame that NVIDIA's driver never finished froze the screen for good.** Minato took "busy" for temporary and never made the blocking commit that clears it. Fixed. `minato/hardware/faults nvidia-rtx4060 flip_stuck`
- **N2. No night light with NVIDIA's driver before 545.** The driver offers no gamma table there, so `gammastep` is refused. Minato would have to colour the picture itself. Not fixed. `minato/hardware/faults nvidia-gtx1050ti night`
- **N3. Releases with a two-part number**, such as 565.77 or 580.142, were taken for older than 560, and Minato waited for each drawing itself. Found in the source and fixed; no case here covers it.
- **N4. The pointer has no plane of its own with nouveau** while atomic commits are off, which is nouveau's default, because Smithay then uses no planes. It looks right, but each pointer movement redraws the whole frame. Not fixed. `minato/hardware/faults nouveau-gtx1060 pointer`
- **N5. With nouveau a DisplayPort link that went bad stayed dark**, again while atomic commits are off, because Minato retrained the link only by an atomic commit. Fixed: it turns the screen off and on again. `minato/hardware/faults nouveau-gtx1060 link`
- After a sleep the pointer was a pale square (7 below), and a DisplayPort link that went bad stayed dark (4 below), on every card with NVIDIA's driver. Both fixed.

### What stays unknown

- Everything in NVIDIA's own EGL and compiler: whether the shaders compile, how fast they are, and whether the formats and modifiers it offers look right. The compiler may not be redistributed in a form that runs without a card. With nouveau's compiler all 28 shaders compile for the chips of the GTX 750 Ti, 960, 1050, 1060 and 1070; it does not start for the GTX 16 and RTX cards.
- Fences. Mesa's software renderer creates none, so no stand-in has ever been handed one.
- Overlays. The cards have them, but no test program here makes a buffer that could go on one.
- Variable refresh rate and HDR. Two cards in one laptop have [their own section](#two-cards-in-one-computer).
- Whether a real card fails in exactly this way. Many people report the freeze after sleep for 545 to 590; nobody has shown its cause on their machines.

## What was tried where

- **real**: on that card. For NVIDIA it was a GTX 1660 Super with driver 580.95.05, and an RTX 4060 Ti, an RTX 5060 and an RTX 5060 Ti with driver 620.85.02, for an hour or less each, the RTX 5060 for longer, with a made-up monitor. A second RTX 4060 Ti and a second RTX 5060 followed, with the same driver and a made-up monitor too.
- **imitated**: on its stand-in, and it passed.
- **fixed**: Minato did it wrong on the stand-in and does it right now; the number is in [the list below](#faults-of-minato-found-this-way).
- **never**: not tried in any form.

| What can go wrong | AMD | NVIDIA, its own driver | Intel | nouveau | VMware's card |
| --- | --- | --- | --- | --- | --- |
| Minato starts and its picture is right | imitated | real | imitated | imitated | real |
| Its shaders compile | imitated: 17 chips, GCN 1 to RDNA 4, and two of r600 | real | imitated: 11 chips, 2012 to Arc B | imitated: Kepler to Volta | real |
| Drawing on the card's own driver is right, and quick enough | never | real | never | never | real, on the Mac's chip |
| Frames in time on a real display | never | never; without one, 9 to 16 of 780 were late at 60 Hz, and at 144 Hz from none to 23 of about 1,300 | never | never | real |
| A frame is finished before it is sent | imitated: its kernel waits | fixed: 2, before 560 | imitated: its kernel waits | never | never measured |
| The pointer on the cursor plane | fixed: 3; fails on the old ones without atomic commits: N4 | fixed: 3 | fixed: 3 | fails without atomic commits: N4 | hidden by the kernel |
| No cursor plane, no overlays, many overlays | imitated, on vkms | imitated, on vkms | imitated, on vkms | never | never |
| A flip event is lost | fixed: 1 | fixed: 1 | fixed: 1 | imitated | never |
| A flip event comes twice, or up to 5 frames late | imitated | imitated | imitated | imitated | never |
| A commit is refused: busy, no memory, no space, test says no | imitated | imitated | imitated | imitated | never |
| Another console and back, many times, in the middle of a frame | imitated | imitated | imitated | imitated | real |
| Sleep, and the card's memory is lost | imitated | imitated | imitated | imitated | never |
| A screen replugged 15 to 40 times in a row; a second screen | imitated | imitated | imitated | imitated | real, a few times |
| A new mode is refused, or the screen stays dark after it | imitated | imitated | imitated | imitated | never |
| A DisplayPort link goes bad | fixed: 4 | fixed: 4 | fixed: 4 | fixed: N5 | has none |
| The driver is reset and the graphics context lost (only Minato's part, as the processor drew here) | fixed: 5 | fixed: 5 | fixed: 5 | imitated | never |
| The card is gone for good | imitated | imitated | imitated | imitated | never |
| Night light | imitated; real kernel code on vkms | imitated | imitated | imitated | its driver ignores it |
| Two cards in one computer | [see below](#two-cards-in-one-computer) | see below | see below | never | never |
| 10 bit, variable refresh rate, a game or a film on the card's planes, 4K at 144 Hz, three screens | see [AMD](#amd-cards) below | never; 1440p at 144 Hz is real | never | never | never |
| HDR, tearing | never | never | never | never | never |

Minato also starts on Mesa's Intel driver without a card behind it, and the driver compiles its shaders. On AMD's and nouveau's it starts too, but no compiled code was seen, so it is not certain which driver drew.

virtio's card was only imitated, and only in the first row. That row was tried on every recording in `cards/`, the others mainly on the RX 6700 XT, RTX 4060 and Iris Xe.

## Two cards in one computer

Most gaming laptops have two: one in the processor, with the built-in screen, and a second one to which the HDMI connector is often wired. **Minato drives one card.** A screen on the other stays dark.

`minato/hardware/pairs` ran all its cases on four pairs of stand-ins, before and after the fixes. All four gave the same results:

- AMD Raven Ridge + NVIDIA RTX 4060, NVIDIA's own driver
- Intel Iris Xe + NVIDIA GTX 1050, NVIDIA's own driver
- Intel UHD 630 + NVIDIA RTX 4060, NVIDIA's own driver
- AMD Raven Ridge + AMD RX 6700 XT

| Case | What happens there | Before | Now |
| --- | --- | --- | --- |
| `builtin` | Only the built-in screen | passed | passed |
| `any_order` | The kernel numbers the cards one way or the other; one is marked as the first | passed, the same card each time | passed |
| `unmarked` | No card is marked as the first. The one with the screen has the higher number | **fails: black from the start** | passed |
| `wrong_mark` | The other card has the mark, as reported for a laptop with AMD and NVIDIA | **fails: black from the start** | passed |
| `no_plugs` | The second card has no connectors at all (RTX 4050) | passed | passed |
| `no_plugs_first` | The same, unmarked, and that one has the lower number | **fails: black from the start** | passed |
| `first_broken` | The card that Minato picks cannot be opened | **fails: Minato ends** | passed |
| `slow_first` | The card that Minato picks takes 3 seconds to wake | passed, it waits | passed |
| `asleep` | The second card sleeps | passed: it is never opened, so it can stay asleep | passed |
| `other_gone` | The second card vanishes | passed | passed |
| `together` | Another console, and sleep | passed, except the pointer: 7 below | passed |
| `other_plug`, `other_plugged` | A screen on the second card, from the start or plugged in later | **fails: it stays dark, and nothing says why** | **fails: it stays dark**, and the log names it |
| `switched` | The built-in screen is handed to the other card, and back | **fails: dark until it is handed back** | passed |
| `no_screen` | The only monitor is off at the login, and is later switched on, off and on | **fails: Minato ends** | passed |
| `arrives` | An external card with a screen is plugged in | **fails: that screen stays dark.** The built-in one keeps working | **fails: it stays dark**, and the log names it |
| `in_and_out` | It comes and goes twelve times in a row | passed | passed |
| `leaves` | Minato was told to use the external card (`MINATO_CARD`), and it is pulled out | **fails: the built-in screen stays black** | passed |
| `leaves_unsaid` | The same, but a failed frame tells of it before udev does | **fails: the built-in screen stays black** | passed |
| `leaves_and_comes` | The same, and it comes back | passed | passed: it stays on the built-in one |

`no_screen` and `leaves_unsaid` came later, on 27 December, and ran on the first pair only. Since then the stand-in's seat also refuses a card that is still open, as logind does. Minato gave a card back too late for that, which is what ended it in `no_screen`.

If your monitor is on the second card, it stays dark and `wlr-randr` does not list it, while the built-in screen works. The log says "these screens stay dark, because Minato drives only one graphics card: DP-1 on /dev/dri/card1". Minato reads that from `/sys/class/drm`, which wakes no card. `MINATO_CARD=/dev/dri/card1` takes the other card instead.

The kernel's mark, `boot_vga`, can be missing or wrong because it is only set on devices of the class "VGA" (`pci-sysfs.c`), and the graphics in some AMD processors are of another class. [A report of June 2026](https://lkml.iu.edu/2606.2/09515.html) has such a laptop. Since 2025 the kernel has a better one, `boot_display` (`drm_sysfs.c`). Minato does not read it and takes a card that has a screen.

**Driving screens on a second card** would take, in this order: a list of cards instead of one, each with its own events, pauses and frame timing; showing on one card what the other drew, by sharing the buffer where possible and copying it where not; leaving a card asleep until a screen is plugged into it. The first part can be tested here, and `pairs` has the cases for it. The rest needs such a laptop. None of it is built.

Never tried in any form: a real card asleep, copying between cards, programs that draw on the second card, NVIDIA's driver without its display part (`modeset=0`), a real external card.

## Intel graphics

All 27 cases ran on stand-ins for these, and all pass now:

| Card | Found in | Driver, Linux |
| --- | --- | --- |
| HD 520 | laptops of 2015 and 2016 | i915, 7.1 |
| UHD 620 | laptops of 2017 and 2018 | i915, 6.18 |
| UHD 630 | desktops of 2020 | i915, 6.18 |
| N100 | small, cheap computers | i915, 6.9 |
| UHD 770 | desktops from 2021 | i915, 7.1 |
| Arc A380 | | i915, 6.15 |
| Arc B580 | | xe, 6.17 |
| Panther Lake | laptops of 2026 | xe, 7.2 |

- `link` (4 below) and `sleep` (7 below) failed on all eight before they were fixed.
- **No card behaved differently from the others.** The stand-ins differ only in planes, formats, sizes and properties. The driver's habits are taken as the same for all, from its source; in truth some depend on the generation, and `habits` says which.
- **Not tried**: an N95, N97 or N305, because the copy of drmdb used here has none (the N100 is of the same family); an HD 620; Intel's own rendering, because the processor drew here; the third screen of a card from before 2020, which can scale only one plane.

## AMD cards

**These are stand-ins too.** The shapes are recordings from drmdb, the driver's behaviour was read in the source of Linux 7.3, and the processor draws.

| Recording | Card | Display engine | What is special |
| --- | --- | --- | --- |
| `amd-hd6450` | Radeon HD 6450, 2011 | DCE 5, `radeon` | no atomic commits, so no planes: only frames and a cursor |
| `amd-hd7850` | Radeon HD 7850, 2012, GCN 1 | DCE 6, `amdgpu` | the old part of `amdgpu`, as recorded on Linux 5.9: no atomic commits either |
| `amd-r7-360` | Radeon R7 360, 2015, GCN 2 | DCE 8 | the cursor cannot have a pipe of its own |
| `amd-rx580` | RX 470 to 590, one PCI id for all | DCE 11.2 | the same, and no modifiers |
| `amd-rx5600-old` | RX 5600 or 5700, one PCI id for both | DCN 2 | Linux 5.10: before modifiers |
| `amd-rx5500` | RX 5500 | DCN 2 | five screens |
| `amd-rx6500` | RX 6500 XT or 6400 | DCN 3.0.3 | only two screens |
| `amd-rx6600` | RX 6600 | DCN 3.0.2 | |
| `amd-rx7600` | RX 7600 | DCN 3.2.1 | an RX 7700 XT has the same shape |
| `amd-picasso` | Ryzen 3000G and 3000U, Vega 8 | DCN 1 | |
| `amd-cezanne` | Ryzen 5000G and 5000U | DCN 2.1 | |
| `amd-680m` | Ryzen 6000, 680M | DCN 3.1 | |
| `amd-780m` | Ryzen 7040 and 8040, 780M | DCN 3.1.4 | |
| `amd-deck` | Steam Deck | DCN 3.0.1 | Valve's kernel, with extra properties |

**RX 9060 XT: drmdb has none.** The nearest is `amd-rdna4`, an RX 9070 of the same generation.

### The cases on them

48 cases ran on these and on `amd-polaris`, `amd-radeon`, `amd-rdna2`, `amd-rdna4` and `amd-vega-apu`. `minato/hardware/faults CARD` does one card in 10 minutes, `minato/hardware/faults - "CARD CASE"...` single cases.

| Case | Result |
| --- | --- |
| `pointer` | **fails** on `amd-hd6450`, `amd-hd7850` and `amd-radeon`, passed on the others |
| `two_sharp` | **fails** on `amd-rx6500`, passed on the others |
| `too_fast`, `no_room` | fixed, on all |
| `waits` | fixed. Not tried on `amd-hd6450`, `amd-hd7850`, `amd-cezanne`, `amd-radeon` and `amd-vega-apu` |
| `too_many` | fixed, on `amd-780m`, `amd-680m` and `amd-radeon`. Not tried on the others |
| `three_sharp` | fixed on `amd-rx6600`, `amd-rx5500` and `amd-polaris`, passed on `amd-rx580`, `amd-hd7850`, `amd-r7-360`, `amd-rx5600-old` and `amd-rdna2`. Not tried on the others |
| `link`, `sleep_link` | not tried: AMD's driver repairs the link itself |
| `plain`, `unready`, `flip_lost`, `flip_twice`, `flip_stuck`, `late`, `no_memory`, `no_space`, `busy`, `test_refused`, `no_picture`, `no_buffer`, `no_table`, `night`, `console`, `console_busy`, `sleep`, `sleep_off`, `mode_refused`, `mode_dark`, `other_screen`, `plugged`, `two`, `lost`, `game`, `game_small`, `film`, `edges`, `large`, `smaller_mode`, `deep`, `sharp`, `three`, `reset`, `resets`, `reset_sent`, `sleep_often`, `sleep_pulled`, `gone` | passed on all |

A case is not tried where the card has no part for it or its driver never does it; `faults` says which. Seven single runs failed once and passed when repeated, six of them on `amd-polaris`. After the fixes only the cases that had failed ran again, and all cases on `amd-rx6600` and `amd-hd6450`.

What was found, all of it in Minato, none of it a crash or a frozen desktop:

- **a. A program that asked for fullscreen before it showed anything was ignored**, on any card. It opened as a tile, and a screen with a variable refresh rate (FreeSync) never waited for it. Fixed. `minato/hardware/faults amd-rx6600 waits`
- **b. A screen whose preferred mode is refused stayed dark**, though a smaller one would work. AMD's display code refuses modes beyond what the card or the cable can carry. Fixed. `minato/hardware/faults amd-rx6600 too_fast`
- **c. The same for a second screen** without enough bandwidth left beside the first. Fixed. `minato/hardware/faults amd-rx6600 no_room`
- **d. A screen that was one too many stayed dark after another one was unplugged.** Fixed. `minato/hardware/faults amd-680m too_many`
- **e. When fast high-resolution screens are too much only together, the last one stayed dark** if all are there from the start. Each is tested while the others are still off, so the refusal comes only with the first frame, and Minato then gave the screen up. Fixed for three screens: Minato looks at the connected screens once more and finds a smaller mode for the third (`minato/hardware/faults amd-rx6600 three_sharp`). **Not fixed** for two on an RX 6500, where the first takes all the bandwidth and Minato would have to lower the mode of both (`minato/hardware/faults amd-rx6500 two_sharp`).

Two limits are deliberate: FreeSync starts only for a program that asks for fullscreen itself, not for a window under Super+Shift+F; and it is off on HDMI, where Smithay would have to switch the screen off for a moment.

### Where AMD's habits come from

Paths are in `drivers/gpu/drm/` of Linux 7.3. The rest is in `habits`.

| Habit or case | Where it comes from |
| --- | --- |
| The pointer over a film or a scaled picture: refused before DCN, takes a pipe of its own from DCN 1, no problem from DCN 4.0.1 (`edges`, `film`, `game_small`) | `amd/display/amdgpu_dm/amdgpu_dm_cursor.c`, `amdgpu_dm_crtc_get_cursor_mode`; `amdgpu_dm.c`, `amdgpu_dm_atomic_check` |
| As many pipes as screens, and a fast high-resolution screen takes two (`three`, `two_sharp`, `sharp`) | `amd/display/dc/resource/*/*_resource.c`, `dc/dml/dcn*/dcn*_fpu.c`. The limit is a GUESS for RDNA 3 and later |
| A mode too large for the card or the cable is already refused by the test commit (`too_fast`, `no_room`) | `amdgpu_dm.c`, `dc_validate_global_state`. The pixel clock limit in the cases is made up |
| No atomic commits: no planes, and no direct scanout | `radeon/`; `amdgpu/dce_v6_0.c`; Smithay's `backend/drm/compositor` |
| No modifiers before GFX9 | the recordings |
| The driver repairs a bad DisplayPort link itself and never reports it (so `link` and `sleep_link` do not apply) | `amdgpu_dm_irq.c`, `radeon_connectors.c`. Only the files that handle hotplug were read |
| A reset loses the context, and perhaps buffers in the card's memory (`reset`, `resets`, `reset_sent`) | `amdgpu/amdgpu_device.c` |
| Sleep keeps the card's memory (`sleep_often`, `sleep_pulled`). `sleep` loses it, which is harsher than AMD | `amdgpu_device.c`, eviction before sleep |

The stand-ins cannot show: Mesa's driver ending a program after a reset, the 1 to 2 s that some screens need to light up, flicker with two screens or a variable rate, panel self refresh in laptops, HDR, speed.

## Faults of Minato found this way

All were found on stand-ins, not on a card, and all seven are fixed.

1. **One lost flip event froze that screen for good.** Minato started afresh, but Smithay still waited for the frame before and only queued what came. `minato/hardware/faults amd-rdna2 flip_lost`
2. **With NVIDIA's own driver before 560, frames were sent before they were drawn.** That driver takes no fence and, unlike all others, does not wait by itself. Minato ignored Smithay's `needs_sync()`, which reports this. `minato/hardware/faults nvidia-rtx4060 unready`
3. **Minato's own pointer never got the cursor plane**, because `Item::underlying_storage` in `paint.rs` gave Smithay nothing to copy. Each pointer movement redrew the frame, and each frame allocated a cursor buffer and threw it away. `minato/hardware/faults amd-rdna2 pointer`
4. **A DisplayPort link that went bad stayed dark.** The driver sets `link-status` to Bad and waits for the mode to be set again; Minato did not look. `minato/hardware/faults intel-gen12 link`
5. **After a driver reset there was no picture any more**, because Minato made no new graphics context. According to its source, AMD's Mesa driver would even end the program unless the context is a robust one. `minato/hardware/faults amd-rdna2 lost`
6. **A frame refused with EBUSY was tried again at once**, 467 times in ten seconds while a card was stuck. Seen after 1 was fixed.
7. **After a sleep in which the card's memory was lost the pointer came back as a pale square**, because its image was not uploaded again. `minato/hardware/faults nvidia-rtx4060 sleep`

**Night light works.** On vkms, with the kernel's real colour code, the checksum of the frame changes when `gammastep` sets its gamma table and is the old one again when it leaves: `minato/hardware/vkms night`. VMware's driver uses the table only for old 8 bit modes (`vmw_du_crtc_gamma_set`), so the picture cannot change there.

## Habits and where they come from

`habits` names a source for each, a file of the Linux kernel or of NVIDIA's open modules, or says GUESS. The recordings in `cards/` say which snapshot of drmdb they are from (MIT, its contributors). `record.py` makes one from a `drm_info` dump, and `target/release/shape` from the card of the machine it runs on. No code was taken from other compositors.

## Testing the stand-in

The kernel's own driver tests ([IGT](https://gitlab.freedesktop.org/drm/igt-gpu-tools), MIT) run against the stand-in with `minato/hardware/vkms igt-played`, and against vkms with `igt`. They found it too lenient in a dozen places, such as buffer sizes and flags, arrays outside the program's memory and flips on a dark screen; those are fixed. Still failing: buffers and blobs belong to the card and not to the file that created them, reading a card's own checksum of its frame, moving planes with the calls from before atomic commits, and odd numbers in some calls. Minato uses none of these.

Two more faults of the stand-in showed only with a newer Minato: asked for the time of the last vblank it slept until the next, and after a reset it refused new contexts too. If something fails on a stand-in, look for the fault on both sides.
