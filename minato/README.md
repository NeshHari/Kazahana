# Minato

Minato (港, a harbour) is a Wayland compositor in Rust, for people who want xmonad on Wayland. It shows the windows and moves them; xmonad decides where they go.

It is part of [Kazahana](../README.md), whose xmonad runs on it and on no other compositor. `watari run xmonad` starts it, and `./setup.sh minato` builds and installs it as a package ([PKGBUILD](pkg/PKGBUILD)).

It has run on eight real NVIDIA cards: a GTX 1660 Super with an Intel Xeon W-2133, two RTX 4060 Ti with an AMD Ryzen 9 3900X and an Intel Core i5-11400, three RTX 5060 with a Ryzen 9 3950X, a Ryzen 9 5950X and an EPYC 7K62, an RTX 5060 Ti with a Ryzen 9 9950X, and an RTX 5070 with a Ryzen 9 5900XT. This is its first release, and [some things were never tried](#what-doesnt).

## What it is made of

- [Smithay](https://github.com/Smithay/smithay) (MIT) for the Wayland protocol, graphics cards and input. It and `wayland-backend` (MIT) are in `vendor/` (0.7.1 and 0.3.17) with our patches, first of all because a single message from any program could crash the desktop there; `vendor/MINATO.md` lists them.
- [wayland-client](https://github.com/Smithay/wayland-rs) (MIT), for the window that `minato --window` opens on another desktop.
- Four of River's published protocol files (by Isaac Freund, MIT, in `protocols/`): window management, keys, input devices and layers. xmonad talks to its compositor through them, so they keep their names.
- `protocols/minato-looks-v1.xml`, its own protocol (MIT) for corners, shadows, blur and movement.
- No source code of River or of any fork of it.
- What is Minato's own: window placement, focus and keys, springs, blur, shadows and corners, screen sharing and crash recovery.

## What works

Checked without a screen, by `minato/check`:

- **xmonad** as it is configured here: tiles, floating windows, workspaces, focus, fullscreen, dragging with the pointer.
- **Windows on springs.** A movement can be reversed halfway and always ends exactly at its target. Neighbours move together, a minimised window goes into the island and comes out of it again, a tab fades in over the one before it, and a closing window fades below the one that takes its place. `tests/check/windows.py` checks every step.
- **Dragging.** A dragged window stays exactly under the pointer, even while xmonad lags a few steps behind. If you grab it while it is still moving, it finishes that movement relative to the pointer.
- **Fullscreen and glass.** A window alone on the screen gradually loses its border and round corners, with only black behind it. Translucent tabs change without the wallpaper showing between them, their bar fades in and out, and a shrinking translucent window keeps its content up to the edge. `checks/glide` checks frames of all this in slow motion.
- **Programs that move their own edge**, as Utakata does when a note gets longer or shorter: the border goes with the content on every frame, without a spring of its own. A single change of size still has one. `checks/own-size` checks it.
- **Touchpad gestures.** Three fingers up or down switch workspaces. The windows follow the fingers, one swipe can pass several workspaces, and letting go early goes back. Pinches, holds and all other swipes go to the program.
- **Input devices.** Touch screens, drawing tablets, and a layout for each keyboard. `~/.config/minato/input` configures them with lines such as `touchpad tap off`; the settings are listed in `src/devices.rs`. By default touchpads tap, scroll naturally and are off while you type.
- **Hyper.** Caps Lock held is Ctrl, Super, Alt and Shift; tapped it is Caps Lock or Escape (`src/hyper.rs`). The island's settings and `~/.config/keys/hyper` choose it, and Watari passes the choice on in `~/.config/minato/hyper`; `keyboard hyper off` in `input` wins over that. `checks/hyper` presses it.
- **The pointer hides** while you use the keyboard: at once when you type, two seconds after one of the desktop's own keys. The first movement or click shows it again where it was. It stays visible while a button is held and while a game has locked it. Its image comes from the cursor theme.
- **Input methods**, for Chinese, Japanese and others: tried with fcitx5 and ibus in a terminal. They never open over the lock.
- **Night light.** `gammastep` sets the colours of every screen, new ones too, and they are restored after a switch to another console.
- **Several screens**, each with its own size, scale, rotation and refresh rate. They can be plugged in, unplugged, moved and turned off (`wlr-randr`, `kanshi`, `wlopm`). The windows of a removed screen are kept. With the lid shut, a laptop's own screen leaves the layout while another one is connected.
- **The lock** covers every screen, new ones too. Only the lock program that was accepted can open it. If it dies the screens stay black and locked, and no key ends Minato or reaches a window.
- **X11 programs** through `xwayland-satellite`, which starts with the first of them.
- **Virtual keyboards** (`wtype`, on-screen keyboards, remote desktops) take the same path as real ones, through xmonad's keys, the lock and the input method. Each program has its own keymap.
- **Type-ahead.** You can go on typing right after the key that opens the launcher. A surface that asks for exclusive keyboard focus gets it without waiting for xmonad, and keys typed before that are held back for up to a second. xmonad says when (`hold_keys` in `minato_looks_v1`). xmonad's own bindings are not held back, and the lock discards held keys.
- **Smaller protocols:** idle timers (`swayidle`) and idle inhibitors, clipboard managers, drag icons, pointer locks for games, windows that ask for attention.
- **Screen sharing and recording** of a screen, a part of it, or one window, which is complete even if it is covered or on another workspace. It also works from Firefox through the desktop portal. While locked, nothing of the desktop is captured.
- **Sandboxed programs** that announce themselves (`security-context-v1`, as Flatpak does) see only the globals an ordinary window needs. Hidden from them are screen capture, virtual input, clipboard managers, input methods, layer surfaces, the lock, window lists, screen settings, idle times and the window manager's protocols ([the table](#who-can-bind-each-global)). The portal can still share a screen with them, after asking. `checks/boxed` holds the list and fails for a new global that is not on it.
- **Drag and drop** is cancelled when the lock or another console comes, not dropped on what lies below.
- **Blur** behind Ghostty, bars and menus, over the wallpaper and over other windows.
- **The island**, with its launcher, control centre and wallpapers.
- **Damage tracking.** Only what changed and is visible is drawn, and nothing while nothing moves. A check draws every frame a second time from scratch and compares the two. A window on another workspace costs no frame however often it draws, and a video only draws the screen it is on.
- **Room to spare.** Where the computer cannot keep up or is short of memory, blur and shadows get simpler and come back later ([Yutori](#yutori)). What nobody sees gives its memory back.
- **xmonad crashes:** Minato starts it again, and the windows stay where they were.
- **Misbehaving programs** that send nonsense, never read, or use up file descriptors lose their own connection without affecting others. Each run of `checks/wild` sends 400,000 requests, right, nearly right and broken, and fails if Minato ends or panics. Everything a program used is freed when it ends.
- **Stress runs** (`minato/stress SECONDS SEED`, not part of `minato/check`): windows, keys, screens, locks and broken programs in random order, the same for the same seed. A run fails if Minato ends, logs an error or does not answer, or if the last lock cannot be opened.
- **Out of memory:** the programs Minato starts have a higher `oom_score_adj` than Minato itself, so that the kernel prefers to kill those. The score is checked; memory was not really used up.

Checked on the screens of virtual machines (VMware Fusion 26.5, driver vmwgfx, rendering on the Mac's graphics chip):

- It takes the screen, the keyboard and the mouse, and gives them back when you change consoles, while locked too.
- Two displays: unplugged and plugged in again with windows on them and while locked, one turned off and on again, one rotated at scale 1.25.
- The lock on both, an X11 program beside Wayland ones, and a recording of moving windows.
- 60 frames a second while windows move, at 1920x1080 and at 4096x2160. With one processor and 2 GB of memory, 5 of 26,795 frames were late in over eight minutes of swaps, workspace changes and pointer movement without a pause.
- Night light as far as the driver: it accepts the gamma table and keeps it, and the old one is restored afterwards. A virtual machine's picture does not change with it, so the result has not been seen.
- Simulated touchpads, touch screens, tablets and keyboards through the kernel and libinput (`minato/hands`).
- A lost graphics context, refused commits, page flips that are never reported, and a card that goes away and comes back.
- Displays without vblank, as this one is by default, which report a page flip at once. Minato then keeps the frame rate itself; before that it drew over 1,000 frames a second.

## Yutori

Yutori (ゆとり, room to spare) is how the whole desktop uses less when there is less. Minato follows the one file that Watari writes for it, `$XDG_RUNTIME_DIR/watari/yutori`, and also the time its own frames take. It leaves out decoration in two steps, the costliest first. Movements stay as they are.

1. The glass of windows and menus shows only the blurred wallpaper, not the windows behind it. That blur exists already, so it costs nothing while things move.
2. No shadows either.

It goes one step down for each second in which a third of the frames took longer than 0.8 of the screen's interval, and to step 1 while Watari says that memory is short or the battery nearly empty. After 20 calm seconds one step comes back. If it soon has to go again, the wait doubles, up to 16 minutes. Each change fades over 0.8 seconds.

Memory is given back like this:

- Blur: 10 seconds after the last glass was seen.
- The second copy of a window that is out of sight: at once.
- The pictures of hidden windows: only while memory is short. They are made again from the program's own buffer.
- The screen's buffers: when the screen goes off, and after 5 seconds in which a fullscreen program's own picture goes straight to the screen.

`MINATO_YUTORI` sets it by hand: `0` always draws everything, for films and exact pictures; `1` and `2` stay at that step; `room` follows Watari but not the frame times; `on` follows both. Unset, a screen is `on` and `--headless` is `0`. `checks/yutori` tests all of this. No real graphics card has shown yet whether 0.8 and a third are the right limits.

## If it crashes

Watari sets three variables when it starts the session:

- `MINATO_GUARD=1` keeps a small second process, the guard, that starts Minato again after a crash. The console behind it stays closed: until Minato is back it shows one colour, black or `MINATO_GROUND`, and swallows all keys, so nobody sees what was typed. If the screen was locked, it comes back black and locked. The programs that were open are lost. If Minato crashes within five seconds of its start and was not locked, the guard gives up. Minato started by hand on a console has a guard too, unless `MINATO_GUARD=0`.
- `MINATO_GROUND=RRGGBB` is the colour an unlocked screen shows until there is a wallpaper: the main colour of the picture that Watari shows a moment later.
- `MINATO_LOCK=COMMAND` is the lock program that Minato starts after a crash while locked, when a lock program dies, when one does not respond for 40 seconds while somebody is pressing keys, and when one has shown nothing for 40 seconds on a screen that is on. After that only this program and its children may take over the lock, unless they start a session of their own (`setsid`). Without `MINATO_LOCK` the screen stays black until some lock program comes. Minato started by hand has none.

For films, `MINATO_FINISH=1` draws each frame to its end before it is sent. It is for recorders that read the screen from the card, such as gpu-screen-recorder, with NVIDIA's own driver: they know of no fence and now and then record a frame that is still being drawn, with the wallpaper but no windows. A monitor never shows such a frame. It costs the time that the card needs for each one, so it is off.

If the guard is killed together with Minato, Watari starts both again after about two seconds. Only when Minato was started by hand does the console stay black. `printf '\e]R'; reset`, typed blind, brings it back. None of this protects you if somebody is logged in on another console.

## What doesn't

- **It has not run on graphics by AMD or Intel.** [The eight real cards](../WAYLAND-STATUS.md#the-desktop-on-a-real-nvidia-card) are all from NVIDIA. They were rented, as virtual machines with the card to themselves, and drew at 2560x1440 on their HDMI output with a made-up description in place of a monitor: the GTX 1660 Super at 60 Hz, the others at 144 Hz. On the RTX 4060 Ti beside the Ryzen 9 3900X 11 to 23 of about 1,150 to 1,300 waits between frames were too long when the focus changed while the card idled at 210 MHz; with its clock locked at 1800 MHz there were none. Cards from AMD and Intel were only imitated from recordings; [hardware/README.md](hardware/README.md#what-was-tried-where) says what is real, what is imitated and what was never tried. If you have such a card, `minato/hardware/report` tests it in two minutes and shows you a text with nothing private in it. It sends nothing.
- It has not been tried with a real touchpad, touch screen or tablet. The wheels, rings and buttons on a tablet itself do nothing.
- Two graphics cards in one computer: only one is used, the first that has a screen (`MINATO_CARD=/dev/dri/cardN` takes another). If that card goes, or loses its last screen, Minato looks at the others. A second screen on another card stays dark, and Minato's log says so.
- Known from the imitated cards and not fixed: no night light with NVIDIA's own driver before 545; of two 4K screens at 144 Hz the second stays dark on an RX 6400 or 6500 XT; with `nouveau` each pointer movement redraws the whole frame. [The list](hardware/README.md#what-is-still-wrong) has the commands that show them.
- In a window of another desktop (`minato --window`) it has only one screen. Night light, pointer locks, touchpad gestures and the clipboard stay with the desktop around it. Drawing on the same graphics card as that desktop is written but was never tried.
- There is no tearing for games and no HDR. Explicit sync was on with NVIDIA's own driver on the GTX 1660 Super, the RTX 4060 Ti and the RTX 5060. Variable refresh rate, 10 bits per channel and direct scanout of fullscreen programs were only tried on imitated cards.
- Without `MINATO_LOCK`, any program can replace a lock program that died and unlock the screen; the protocol allows that. Any program outside a sandbox can also lock the screen and send keys (`wtype`), at the lock too.
- Flatpak's own sandbox has not been tried, only one built by hand. All X11 programs share one X server, so a sandboxed program that may use X11 is not isolated from the others.

## Compared with the compositor before it

Until 24 December 2026 this desktop ran on a fork of River. Both were measured with the same xmonad, windows and motions. On a virtual machine's screen at 1920x1080 they were level: 24 to 34 ms of processor time for a swap, and some 16 ms of waiting for the next frame. Minato's longest wait was longer, 34 ms against 21 to 29. Without a graphics card Minato took about half the processor time. Nothing was measured on a physical computer.

## Measured

On 23 December 2026, in a small virtual machine with one processor and a screen at 1920x1080 and 60 Hz:

| | |
| --- | --- |
| From a key to the first frame of a swap | 20 ms (up to 40) |
| From a pointer movement to its frame | 9 ms; at 60 Hz it cannot be below 8 on average |
| Pixels blurred per frame of a swap | 155,000 of 2,073,600 |
| The same while a window is minimised or restored | 125,000 |
| Processor time for one swap | 22 ms, and 57 while the screen is being recorded; no frame was late |
| Memory after 200 windows came and went | 1.5 MB less than before |

On 26 December 2026, before and after Minato took part in [Yutori](#yutori). Both ran without a screen at 1920x1080, side by side in a virtual machine where the processor draws; the middle of three runs. `minato/measure rest unseen kept glass short` prints these numbers.

| | before | after |
| --- | --- | --- |
| Nothing moves: frames, and how often Minato wakes | 0, 1.4 a second | the same |
| A window on another workspace draws all the time: frames composed for it | 56 a second | 0 |
| The same: wake-ups, processor time | 114 and 8 ms a second | 58 and 4 ms a second |
| A video plays on one of two screens: frames composed for the other | 61 a second | 0 |
| Pictures held 14 s after the last glass closed | 28 MB | 15 MB |
| The same with the glass on another workspace | 35 MB | 22 MB |
| Ten windows on another workspace while memory is short | 22 MB | 15 MB |
| After a hundred windows came and went | 15 MB, as at the start | the same |

Processor time per frame at each step of Yutori, and how many frames were late. Three Minatos ran at once, so none could keep up:

| | everything | step 1 | step 2 |
| --- | --- | --- | --- |
| Swap | 47 ms, 54% late | 31 ms, 20% | 27 ms, 17% |
| Fullscreen | 78 ms, 89% | 43 ms, 54% | 36 ms, 47% |
| A window into the island and out | 63 ms, 84% | 31 ms, 19% | 30 ms, 19% |
| Dragging a glass window | 26 ms, 23% | 15 ms, 0% | 14 ms, 0% |
| Change of workspace | 25 ms | 26 ms | 24 ms |

On an imitated AMD card at 3840x2160 ([hardware](hardware/README.md)), three runs each, the memory Minato shares with the card:

- A fullscreen program shows its own picture for ten seconds: from 437 to 324 MB. Before, it stayed as it was.
- The screen goes off: 127 to 157 MB are left. Before, all of the 175 to 205 MB stayed.

What a real card saves has not been measured.

## Trying it

From the folder of the whole repo:

```sh
(cd minato && nix-shell --run "cargo build --release")   # or cargo alone, on Arch
nix-build minato/tools.nix -o minato/.tools              # what some of the checks need, X11 among them
minato/check                                           # a few minutes; minato/check lock screens runs only those
minato/try start 1920x1080 && minato/try shot now.png    # then minato/try stop
```

On a text console, `minato -c xmonad` starts it on the screen. Ctrl+Alt+Backspace ends it, and Ctrl+Alt+F1 to F12 change consoles.

## In a window

`minato --window -c xmonad`, started on any Wayland desktop, shows the whole desktop in one window with the title and app id `minato`. `watari live xmonad` and some of the checks use it.

- Its one screen is called `WL-1`. It has the size of the window and the scale of the outer desktop, until a program inside, such as `wlr-randr`, sets another scale. `MINATO_SIZE=1280x800` requests a size; `@1.5` after it sets the scale.
- Keys, pointer, wheel and touch come from the outer desktop, unless it uses them itself. Keyboard layout and repeat are Minato's own setting (`~/.config/minato/input`). When the window loses the keyboard, keys that are down are released.
- It draws on the outer desktop's frame callbacks. A minimised window gets none, and Minato then goes on at about four frames a second.
- Frames are passed on the graphics card if both can use the same one, otherwise through shared memory. The first lines of the log say which, and why.
- Closing the window ends it with exit code 0. If the outer desktop goes away it ends with 1 and an error.
- It never touches the console, the graphics card's connectors or input devices, has no guard process, and a lock inside covers only the window.

## Licence

Minato's own code is under the [GPL, version 3 or later](../LICENSE); `vendor/` and `protocols/` are under MIT. The licence notices of its libraries and protocols go into `/usr/share/licenses/minato/`; [notices](pkg/notices) collects them, and stops the build if a licence turns up that the package does not name.

## Who can bind each global

"All" includes sandboxed clients, which connect through a security-context socket. "Outside" means clients of the ordinary socket.
No global is reserved for the desktop alone. The lock changes how requests are handled; it does not revoke bindings.
The table follows the two lists in `checks/boxed.py`, including interfaces that depend on the driver.

| Who | Globals | While locked |
| --- | --- | --- |
| All | `wl_compositor`, `wl_subcompositor`, `xdg_wm_base`, `zxdg_decoration_manager_v1`, `wp_viewporter`, `wp_fractional_scale_manager_v1`, `wp_single_pixel_buffer_manager_v1` | Windows can update behind the lock. Only the lock scene is shown once covered. |
| All | `wl_shm`, `wl_drm`, `zwp_linux_dmabuf_v1`, `wp_linux_drm_syncobj_manager_v1`, `wp_cursor_shape_manager_v1`, `wp_presentation`, `wp_fifo_manager_v1`, `wp_commit_timing_manager_v1` | Buffers, timing and presentation stay available. They give no read access to other surfaces. |
| All | `wl_output`, `zxdg_output_manager_v1` | Output geometry stays visible. |
| All | `wl_seat`, `zwp_relative_pointer_manager_v1`, `zwp_pointer_constraints_v1`, `zwp_pointer_gestures_v1`, `zwp_tablet_manager_v2` | Input follows lock focus. Grabs and gestures are released when locking. |
| All | `wl_data_device_manager`, `zwp_primary_selection_device_manager_v1` | Clipboard and primary selection follow keyboard focus. Existing offers may survive. |
| All | `xdg_activation_v1`, `xdg_system_bell_v1`, `zwp_idle_inhibit_manager_v1`, `zwp_text_input_manager_v3`, `zwp_keyboard_shortcuts_inhibit_manager_v1` | Activation and shortcut requests cannot give a window lock focus. Desktop idle inhibitors and text input step aside. The bell remains available. |
| Outside | `zwlr_screencopy_manager_v1`, `ext_image_copy_capture_manager_v1`, `ext_output_image_capture_source_manager_v1`, `ext_foreign_toplevel_image_capture_source_manager_v1` | Output capture can show the lock. Single captures of windows are refused, and recordings of them wait. |
| Outside | `zwlr_data_control_manager_v1`, `ext_data_control_manager_v1` | Unfocused clipboard managers retain access. Treat them as trusted throughout the session. |
| Outside | `zwp_virtual_keyboard_manager_v1`, `zwlr_virtual_pointer_manager_v1` | Virtual input reaches the lock like physical input. This includes remote control and is covered by `checks/typing`. |
| Outside | `zwp_input_method_manager_v2` | The input method loses its grab and cannot take a new one. |
| Outside | `zwlr_layer_shell_v1`, `river_xkb_bindings_v1`, `river_layer_shell_v1`, `minato_looks_v1` | Layer surfaces and desktop effects stay behind the lock. Desktop controls remain bound. |
| Outside | `ext_session_lock_manager_v1` | The accepted lock owns unlock. Recovery depends on `MINATO_LOCK`. |
| Outside | `zwlr_output_manager_v1`, `zwlr_output_power_manager_v1`, `zwlr_gamma_control_manager_v1`, `river_input_manager_v1` | Display, gamma and input settings remain writable. They can disrupt use of the lock. |
| Outside | `ext_foreign_toplevel_list_v1`, `zwlr_foreign_toplevel_manager_v1`, `ext_idle_notifier_v1` | Titles, window state and idle times can still disclose activity. |
| Outside | `wp_security_context_manager_v1`, `river_window_manager_v1` | Sandbox creation and window management remain available. Lock focus takes priority. |
