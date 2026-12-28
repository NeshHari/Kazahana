# What Minato changed in two libraries

Both are the published sources (MIT, see each `LICENSE.txt`) without tests and examples (the two `test_gbm_*.c` are not tests: the build asks with them what the system can do), used
through `[patch.crates-io]` in `minato/Cargo.toml`. Every change carries the words "Changed in
Minato". When a new version has them, the folder and its line in `Cargo.toml` can go. All of it was
found by `minato/checks/wild.py`; as published, each of the first three needs one message from any
program, and the whole desktop is gone.

## wayland-backend 0.3.17

- A null string where the protocol allows none (`xdg_toplevel.set_title(null)`) is an error of
  that client; the generated code unwrapped it. The same for the name in `wl_registry.bind`.
- What panics while one client is served costs that client, not the server. It is still told
  with place and backtrace, and `checks/wild` calls it a fall.
- A client is heard for at most 64 KB before the others get their turn; one that never stopped
  talking kept the server in one call for ever.
- An object that is ended while it is being made, or never made, costs at most its client.
- A client may have 1024 files waiting that no request has asked for, not any number.

## smithay 0.7.1

- `wl_subsurface.place_above` and `place_below` with the surface itself are an error, not a panic.
- A popup that is its own parent, by however many others, is refused; every walk up to the window
  was endless. So are more than 64 within each other.
- Subsurfaces nest at most 128 deep. Every walk through a tree calls itself for each level, and
  a deep one ran out of stack.
- A texture drawn into itself is an error of that drawing; it waited for ever for itself.
- A surface whose client failed in the middle of a change can still be looked at and put away. The
  same for what all of them share: a screen, its bars, the pointer, the keyboard. There
  `lock().unwrap()` became `lock().unwrap_or_else(PoisonError::into_inner)`, without the words: everywhere
  in `input`, `wayland`, `desktop`, `utils`, `output.rs` and what the renderer keeps of a surface. A grab
  that was in use when something panicked is over; every event after it would have panicked as well.
- What is dragged is dropped only where a button or a finger lets go of it. When its grab was taken away,
  as by a lock, that was a drop too, on whatever lay below; now it is cancelled.
- `wp_security_context_manager_v1` takes only a listening socket, as the protocol says, and its two files
  can be had by themselves: `src/door.rs` listens at them, for an error of `accept` ended the server.
- The keymap of a virtual keyboard is read, not mapped. One that was shorter than its client said
  ended the server with SIGBUS, one of no length with SIGSEGV.
- A surface that says in more than 1024 pieces what changed has changed everywhere; one that says
  in more than 256 what is opaque is taken as not opaque; a region holds 4096 pieces. Each piece is
  compared with every other, so a hundred thousand of them, which no rule forbids, stopped the
  desktop for as long as that took.
- A seat's keyboard can exchange its keymap, with all that is held in it, for another one (`Hand`),
  hear modifiers without a key, and say whether a program has seen a key go down. `send_keymap` is
  public. So `src/typing.rs` takes the place of `wayland/virtual_keyboard`, which sent what a program
  types past the window manager's keys, the input method and everything else, straight to the window.
- An input method is told the keymap again when it is another one. It heard only of the first, and
  took the keys of a second keyboard for what they are not.
- A client that asks for a pointer when it lies on a surface of the client already is told so. It
  heard nothing until the pointer was moved to another surface and back.
- `GlesRenderer::forget_surface` lets go of the texture of a surface nobody sees. It is made again
  from the program's buffer. The textures of shared memory have a type with a name for that.
- A release of NVIDIA's driver may have two parts, such as 565.77. Such a one was taken for the
  oldest there is.
- `EGLContext::alone` says of a context from `from_raw` that no other shares its textures, as with the one
  Minato makes to hear of a lost card. It was taken for a shared one, and the renderer waited with `glFinish`
  after each texture it drew. NVIDIA's driver also kept 17 bytes for each of them, for good.
- A syncobj that a program brought is given back to the kernel when nothing needs it any more. It was
  kept until Minato ended.
