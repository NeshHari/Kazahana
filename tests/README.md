# Tests

The checks start the real desktop on Minato without a screen or a graphics card, press keys through a virtual keyboard, and compare what xmonad and the island report, or the pixels. `tests/check/run` builds Minato from this repo first and runs on any Linux machine with nix; its first lines explain the options. Minato's own checks are in `minato/check` ([minato/README.md](../minato/README.md)).

| Path | What it is |
| --- | --- |
| `check/run` | all checks of this repo, or some of them by name |
| `check/contracts` | the rules for the source files; takes seconds and needs no desktop |
| `check/style` | whether our Rust is laid out as `rustfmt.toml` says, and what clippy finds. `layout` or `clippy PART` does only one of them, `mend` lays the files out |
| `check/w-es` | draws every widget, panel and wallpaper and the lock with OpenGL ES, which refuses shaders that desktop OpenGL lets pass |
| `check/looks` | not a test: takes a picture of every panel, the lock and the login, in each theme, at a size and scale of your choice (`tests/check/looks 2560x1440@1.5 light`) |
| `check/desk`, `check/snap` | not tests: a desktop to try things on, and quick pictures of widgets and panels |
| `contrib/run` | not a test: runs xmonad-contrib on four windows and prints what each part did |
| `guest` | a virtual machine with a graphics card, for the checks that need Hyprland |
| `dev/new` | makes a new widget, panel, key and more, with everything that belongs to it |
| `dev/shader-cost`, `honey-cost`, `ghostty-shader`, `colab` | how much time the shaders and effects take on different machines |
| `dev/yutori/compare` | the memory and processor time of two versions of the repo, at rest and after each busy moment |
| `dev/moment`, `dev/ui` | not tests: pictures of the clock in every look, of the ends of the bar, and of what hangs from the island for a moment |
| `dev/radios` | simulated Wi-Fi and Bluetooth, for a virtual machine without them |
| `dev/film` | not a test: records the demo film, with a script pressing the keys |
| `dev/nix/vinput` | the virtual keyboard and mouse |

The tests of the motion need no desktop: `node --test seseragi/tests/water.test.mjs`. Neither do Watari's: `cargo test` in its folder.
