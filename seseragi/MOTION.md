# How things move

Seseragi is a fluid motion engine. What it moves has weight and thickness:

- [Shapes](#liquid) run together where they touch, and the neck between them tears.
- The [highlight](#honey) in a menu flows like honey, and a [dropped window](#a-drop-that-runs-out) spreads until it fills its place.
- [Soap bubbles](#bubbles) merge, swing and burst.
- [Water](#ripples-on-water) carries the waves of a [new wallpaper](#a-new-wallpaper).

Under most of it lies one model, the damped spring, which also moves the windows of every
desktop. It comes first here, because most of the rest is built on it. The sums live in
`water.mjs`. `seseragi/build` hands its numbers to xmonad (Minato), niri and
Hyprland, and writes `tests/motion.json`, against which the engine, the
island's copy of it and the compositors' settings are checked.

## Settle time and overshoot

A movement is described by two numbers: how long it takes to **settle**, in
seconds, and its first **overshoot**, as a share of the distance.
`[0.35, 0.005]` is for windows: about a third of a second, with half a percent
of overshoot.

A spring has settled when the remaining distance and the speed, divided by the
spring's own frequency to make it a distance, together are below 1% of the way.
For a damped spring this quantity only shrinks, so a movement settles once and
stays settled, and the settle time is a smooth function of the two numbers. The
overshoot fixes the damping ratio; the settle time then fixes the frequency,
which is found once by bisection and cached.

Minato, niri and Hyprland take a unit mass on a damped spring, so `stiffness`
and `damping` (or the ratio) are derived and never written by hand. The windows'
spring, `tile`, comes out at stiffness 224 and ratio 0.86.

## Properties

- **Interruptible.** The only state is position and speed. A new target halfway
  changes neither, so a reversed movement keeps its momentum and there is no jolt.
- **Frame-rate independent.** Every step is the exact solution of the equation,
  not an estimate: 30, 60, 144 or 1000 steps a second follow the same path.
- **Even steps, no jumps.** See "The clock" below.
- **Idle at rest.** The island's clock runs only while something moves.
- **`Water.reduced`** turns motion off: everything goes to its target at once.

## The clock

Qt reports the time since the last frame, and that value jitters by milliseconds
although the screen shows frames evenly. Using it directly makes a steady movement
shiver. So `pace()` estimates the screen's frame interval from the last nine ticks:
their median gives a rough value, and all ticks near a whole multiple of it give the
exact one. While most ticks fit, each step is a whole number of intervals, and the
accumulated error is corrected by a seventh per step. When they do not fit, a step is
the measured time. That happens on a screen with an irregular variable refresh rate,
and when two screens with different rates tick at once, because Qt has one animation
clock for all windows of a program. Either way the movement stays true to time.

A gap of more than 42 ms (a panel being created, a window opening) is a stall and
counts as one interval: the movement pauses and goes on instead of jumping ahead. The
limit is a time and not a number of frames, because it depends on what the eye sees as
a jump; at 144 Hz five missed frames are still caught up. The first step of a movement
is also one interval, not the time since the clock last ran. Neither is ever longer than
those 42 ms: while a desktop starts every frame is late, and the interval estimated then is
not the screen's.

`tests/clock.test.mjs` simulates screens: 30 to 240 Hz with jitter, changing rates,
two screens at once, missed frames and stalls. At a steady rate it is never more than
3 ms off after the first second.

`tests/check/smooth` plays every movement in slow motion with `ISLAND_TRACE=1`, which
logs every position on each step, and `jolts.py` fails if anything suddenly speeds up
or slows down.

## No allocation per frame

Garbage collection stops the island for 30 to 100 ms, because it has many objects in
memory, and it is triggered by allocation, which means during a movement. So code that
runs on every step allocates as little as possible: a spring reuses the list for its
two numbers, the clock sorts in place, and the liquid's necks are computed in
`shaders/pool.vert`. In such code `const [x, v] = f()`, `for (… of …)`, `map` and
`Qt.rect` all allocate. One binding with one pass is better than three that each `map`.

## Under a finger

A spring whose target is a moving finger lags behind it: by 0.06 s with `snap`, which
is 60 pixels at a quick 1000 pixels a second. With `follow` the step is solved for a
target that moves from its position at the last step to its position at this one.
Relative to the target that is the same equation, so it is exact too, and the lag
disappears. The spring still has mass, so a trembling hand is smoothed.

`Hand` goes further and puts the spring exactly where the finger is. The finger's speed
is the slope of the line that best fits the last 0.08 s. Input events arrive in bursts,
so the last two alone could give twice the speed or none. If the finger rests for
0.02 s before it lets go, it throws nothing.

## Limiting the overshoot

The overshoot is a share of the distance. That is right for short distances and too
much for long ones: 9% of 18 pixels is lively, 9% of 800 is 72 pixels. `most` caps it
in units. The cap is rounded to eighths of an octave, so that only a few different
springs are needed.

## A wave

`waved()` sends a front along a row, one item every `gap` seconds, and every item it
has passed moves to 1. Reversed, the front runs back from where it is. A delay per item
could not do that: items that had not started yet would start after the reversal, only
to go back. When the front passes an item within a step, that step is solved in two
parts, so the wave is the same at every frame rate.

A long row would take too long: with 0.03 s between items, the fourteenth is still
arriving half a second after its panel has come to rest. `within` limits the time until
the last item starts, and `spaced` shortens the gaps to fit.

## Neighbours: a body

`together()` (and `Body` in QML) moves items in a row as coupled springs. Each has a
spring to its own target, and springs with strength `link` couple the distances that
neighbours still have to go. In its normal modes (the cosine shapes of a row with free
ends) such a row moves independently: in one mode all items move together, exactly with
the chosen character; in the others neighbours move against each other. Those are
stiffer the more they bend the row (their frequency is the character's times
`√(1 + link·bend)`), with the same damping ratio, so they die away first. Each mode is
solved exactly.

The effect: push one item and its neighbours follow, and all arrive together. Reverse
the row halfway and each keeps its speed. The workspace dots in the island's bar move
this way.

## Surface and panel travel

The workspace marker in the bar is a `Drop` drawn by `Bead`. At rest it is 30 pixels wide; the two horizontal springs of the `Drop` stretch it on the way. `Bead` revolves a cubic profile around the long axis, joins it to spherical ends and lights the front surface from above. Another spring moves the thick end from one side to the other when the direction reverses. The shader draws only the bounds of the marker with a one-pixel margin.

The neck between the big head and the tapering tail never gets thinner than 0.44 of the radius, and the dots the marker passes over merge into it.

## Liquid

`Pool` is a signed distance field of up to six boxes, or eleven with `more`. Two boxes nearer
than `reach` are joined by a cubic smooth minimum. Three things make it look like liquid:

- **The neck.** A plain smooth minimum joins two flat sides along their whole length and
  separates them all at once. So each box has a neck to the nearest one before it: the
  attraction is strong in the middle of the neck and zero beside it. `shaders/pool.vert`
  computes its position once a frame and narrows it as the gap grows, as surface tension
  does. At a third of `reach` it tears, and its two ends draw in.
- **Corners only.** Where both edges face the same way there is no corner to fill, so
  the attraction is multiplied by one minus the dot product of the two gradients. Without
  that, two boxes with aligned edges bulge where they overlap. A box wholly inside another
  has no attraction either. `Glass` covers two of these boxes and must use exactly the same
  formulas, or its edge shows as a hump of four pixels over every open panel; a test compares the two.
- **Volume.** The volume of the neck is taken from the two boxes: each shrinks on all sides
  by up to a pixel and a half and grows back when the neck is gone. The formula was fitted
  to what the shader fills; a test counts the pixels, and the error is under 2% of the whole.

`more` adds five boxes to the six. It uses the same two shaders, compiled a second time with
`MORE`, so that a `Pool` of six does not pay for eleven. Eleven is the most that OpenGL ES
is guaranteed to pass from the vertex to the fragment shader.

The edge does not shimmer, because the gradient of the distance is computed analytically
along with it. Screen-space derivatives would be the same for every block of two by two
pixels. Only the band near an edge needs all of this: elsewhere the plain distance is enough.

When one panel replaces another, the old one fades as the new one arrives, and the surface moves from one size to the other on two `Extent`s (`sideways`, `downward`). An `Extent` tells a jump from an animation: it smooths a change of more than 6 pixels from rest. A size that already changed on the steps before is being animated by something else, and it follows that directly. `Water.steps` counts the steps for this. Size alone would not decide it, because a list may open fast.

`Pond` packs this into one part for any panel, card or drop. Its outline is interpolated between
two boxes: the one that was pressed (`seed`) and its own, which itself changes on two `Extent`s.
So opening, closing and growing at the same time are one movement, exact at every frame rate, and
closing halfway needs no special case. The content is at its final position from the first frame
and is only uncovered, so text never shifts. The size at rest is a whole number of pixels, and an
even one if the centre is the point that stays still.

An open panel comes down from above the screen. Its content and its box in the `Pool` have the same offset, so its lower edge can pass through the bar and the content is not clipped by a growing rectangle. When the panel overshoots by a pixel or two, it takes the pill it covers along; otherwise the pill would show over its edge.

## Honey

The highlight under a row of buttons flows from one to the next like a thick liquid. It is a box with a front and a body. The front is on a spring without overshoot and arrives in 0.155 s. The body is on a spring whose target is itself on a spring, so it hardly moves at first and then speeds up. In between, the box is stretched to more than half the distance. `honeyStep` solves the two springs together, so the result does not depend on the frame rate.

The state is the distance of each from the target, not its position. When a list scrolls or a button moves, the target moves and the highlight moves with it, also halfway.

The thickness of the rear follows from the same numbers. While the body's moving target is still near the body, most of the liquid is there; once that target has arrived, only a thread is left behind. The liquid is lost from the front of the rear part, so its end stays where it was. When a wide, low row moves up or down, it narrows by no more than suits its height: the thread is then nearly as wide as the row, draws in at its sides and has no neck. `honeyForm` computes this in one pass without allocating, and `shaders/honey.glsl` joins the three parts as `Pool` joins its boxes.

## Shared formulas

`shaders/lump.glsl` has the rounded box with its gradient, and the smooth minimum. Pool,
Honey, Ooze, Uneri, Brim and Kasa include it; Uneri uses the softer `melt`, which is in the same file.
Honey's constants are `HONEY` in `water.mjs`. Ghostty takes a single file without
includes, so its `fluid.glsl` has exact copies of both, and `tests/thick.test.mjs` fails if
only one of them is changed.

## Letting go

`glide()` says how far something thrown travels. Drag takes away a share of its speed
(`drag`, 0.5 s) and friction a constant amount (`grip`, 200 units/s²), so a slow push
stops soon and a fast one goes far. `rubber()` is the resistance past the end of a
range: each further bit of pull has less effect than the one before, and the total
never reaches the limit.

## Ripples on water

`SPLASH` in `water.mjs` holds the constants of the dispersion relation of water, used by
`Rings` and `Ripple`. The surface is a sum of rings, one for each wavenumber k that
the impact excites. Each travels at ω(k)² = gravity·k + tension·k³. The
short ripples, driven by surface tension, run ahead of the long ones, driven
by gravity, and the middle becomes calm. Viscosity damps each at a rate of
2·viscosity·k² a second, so the finest fade first. `effects/Rings.qml` computes the
slopes once a frame into a one-dimensional texture for `Ripple`.

The burst of a new accent and the ring of a new theme have their own formulas (`effects/plunge.mjs`, `effects/wash.mjs`, see
[effects/README.md](effects/README.md)).

## A drop that runs out

A dragged window that is let go lands as a thick drop
(`OOZE`, `oozeForm()`, drawn by `Ooze`). It sinks, carries on a little in the direction it was
thrown, and spreads to the sides of its place, reaching the corners last.

- **One front.** The fluid is a growing disc, clipped by the sides of the basin. So it has
  one round front, reaches the nearest side first, and fills the last corner when the
  disc has reached it. Where the front meets a side the two are joined by the same
  formula as in `Honey` and `Pool` (`shaders/lump.glsl`), here from the inside.
- **It never draws back.** Nothing in it is on a spring. Every value is a monotonic function
  of the time since the touch and ends exactly at its target:
  1 − (1 − s)^p · (1 + p·s), with s from 0 to 1. The curve resembles a critically damped
  spring starting from rest, fast early and slow for long, but it ends in finite time. Its slope is
  p·(p + 1)·s·(1 − s)^(p − 1), zero at both ends and never negative.
- **A harder throw** makes p larger and the time shorter (0.68 to 0.56 s), and moves the
  disc's centre on by up to 0.8 of the drop's radius. The centre may never move farther than
  the front advances, or the rear would draw back. So every disc contains the one before it,
  and a test checks that for windows of every shape.
- **Not round at first.** A wobbling bubble is elongated when it lands (`drawn`): an ellipse with
  the drop's area. Both semi-axes grow to the same length and neither ever shrinks, so it
  becomes round by spreading and not by swinging back.
- **Thick, then flat.** The wider it is the lower it gets, and it is flat when it arrives.
  Only the sloping edge of the front refracts what is under it, and by less than one pixel per
  pixel; more would mirror the text at the edge.
- **The picture in it.** The bubble shows the whole picture of its window. At the touch the fluid
  shows that same shrunken picture, and releases it while it spreads (`gather`). With
  `bare` the place is empty until the front has passed, and the window appears with it.

All of this is computed once a frame. The shader has no loop and samples the picture once,
only at the edge and in the first part of the movement.

## A new wallpaper

`RIPPLE` and `rippleSlope()` are the same water on the whole screen. A drop falls at
the top, the new picture appears behind its waves, and the waves refract both
pictures as they pass. Adding up 64 rings for every pixel of a screen would be
too slow, so `shaders/ripple.frag` computes for each pixel which waves have just
reached it. After t seconds at distance r, those are the waves with the group
velocity ω′(k) = r/t, found by a few steps of Newton's method. This water has a
minimum group velocity (`CALM`), so the slower middle is calm. Further out there
are two such waves, a long one driven by gravity and a short one driven by surface
tension. The amplitude of each is its share of the impact, spread over the ring it
has reached, and damped by viscosity. The new picture appears behind the strongest
of them (`STRONGEST`), and the shortest, faint ones run ahead over the old picture.
The unit of length is chosen so that the new picture reaches the far corner as
the transition ends.

While windows are open the wallpaper behind them is blurred and dimmed. `soft` is the
blurred copy of the new picture, `softBefore` that of the old one and `softHad`
how much the old one was blurred, so both sides of the waves are equally blurred.
Without them the old picture is sharp.

## Bubbles

A strand of soap bubbles (`FOAM`, the `foam…` functions, drawn by `Soap`), with the
selected one large.

- **One position for all.** The strand has a single position on a spring. Every bubble
  follows it, with more delay the farther out it hangs, so the row stretches and
  closes up again and comes to rest from the middle outward.
  A finger sets the position, a throw carries it on (`glide`), and it always ends on a bubble.
- **Constant area.** Between two bubbles the sum of their areas stays the same: what one loses
  the other gains.
- **The neck.** Two bubbles that touch merge. The outline is the two circles and an arc
  that touches both (`foamHollow`). Rotated round the line between their centres it gives one
  solid, with an exact normal at every point, so light, film and picture need no seam. The neck
  lasts long after the two circles have separated, and pulls them together a little (`draws`). As
  they part it dries (`dry`), thins on a spring, and tears when it is thinner than `thin`.
  It therefore depends on the past: two bubbles at the same distance may be joined or not.
  Each side keeps its end of the neck, draws it in and swings from it.
- **Two pictures in one neck.** Each bubble draws its half of the neck and blends in the other's
  picture near the seam. Both use the same rule, so the halves match. The seam
  lies on the side of the shrinking bubble, so the picture flows the same way as the size.
- **Refraction.** The picture is seen through a thick ball: undistorted in the middle, compressed at
  the rim, with blue refracted more than red. `heart` is the point of the picture shown in
  the middle, as far as the edges of the picture allow.
- **The light comes from the wallpaper.** It falls from above. If the wallpaper has a moon or a
  sun it comes more from there, the more the nearer the bubble is to it (`foamLight`), so it differs a little
  between bubbles and changes as they move. The front of the skin reflects it as a soft arc
  along the rim, the back as a faint inverted one, both in the wallpaper's colours.
  The moon itself is reflected softly in the skin, but not in a neck, which curves two ways and
  would show it twice.
- **The film.** Light is reflected by the front and the back of the skin with half a wave of
  phase shift, so for the wavelength λ the reflected part is ½ − ½·cos(4π·n·d·cos θ / λ), with
  n = 1.33. The skin is thinner at the top, because the water in it runs down, and forms bands. The
  bands move with the distance the bubble has travelled (`way`, back and forth: `foamSwirl`), not with time, so at rest
  nothing changes and nothing is drawn.
- **Tearing.** The edge of a hole in a soap film moves at constant speed, because the tension
  is constant and the mass it collects grows in proportion to the distance (Taylor and Culick). So the
  hole opens evenly from where it was touched, over the whole ball in `tear` seconds, with a
  beaded roll of water at its edge. Where it meets the rim it throws off droplets
  (`foamDrop`), which fly straight on, slowed by the air and pulled down.
- **Out of the pill.** The drops hang from the pill as in any `Pool` (`Spout`), and get their
  picture as they separate. From a pill at the side of the screen, the bubbles that belong beyond the large one
  go round it, above and below in turn.
- **One that is already there.** `stands` is a bubble that does not come out of the pill, because it is painted on
  the wallpaper. It is in its place from the first step, and only the others come out. Its `skin` is 0, so it is a
  round piece of the wallpaper itself, and no pixel changes where it appears.

## On the desktops

On xmonad, Minato moves all windows with one clock and one spring
(`minato/src/spring.rs`), so they move as one body. niri and Hyprland take one spring per animation; they get the
same spring, but each window moves by itself.
