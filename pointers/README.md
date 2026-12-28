# The pointers

Four mouse pointers, for the desktops of [Kazahana](../README.md): the round
arrow, the drop, the feather and the glass. No shape is taken from another theme.
Super+Ctrl+Shift+P changes to the next one; [Looks](../docs/LOOKS.md#pointers)
says how else to choose, and how to keep your own.

There are no picture files. Watari draws the pointers whenever the theme or the
accent changes, so they always have the current colours:

- `watari/src/pointer/draw.rs`: all cursor names, the sizes, and writing the
  files;
- `draw/pen.rs`: the drawing itself. A shape is a signed distance field, from
  which the body, the rim, the shadow and the highlight are drawn;
- `draw/kit.rs`: the outlines that the four styles share;
- `draw/arrow.rs`, `drop.rs`, `feather.rs`, `glass.rs`: the material of each
  style, and the shapes it draws differently.

Lengths are in units, 24 to a pointer, drawn in a square of 32 and cropped.
Every size is rendered separately: 24, 30, 32, 36, 40, 48, 60, 72 and 96; rarely
used X11 shapes have only four of them. The waiting pointer has 12 frames up to
size 48, 6 at 60 and 72, and stands still at 96, to write less to the disk at
each change of the accent. `Pen::whole`, `odd`, `snap` and `mid` put lines on
whole pixels, which keeps them sharp at 24. The point a shape function returns
is its hotspot.

One style takes some 5 MB, and some 50 ms to draw on four cores. To
measure it, run in `watari/`:
`cargo test --release how_long -- --ignored --nocapture`.

## Licence

Under the [GPL, version 3 or later](../LICENSE).
