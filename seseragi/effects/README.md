# Effects

Light and water effects for what Seseragi moves. Each runs on a spring or on Water's clock, so it can be interrupted, costs nothing at rest and does not start while `Water.reduced` is on. `qs -p seseragi/effects.qml` plays all of them but `Rim`, `Uneri`, `Brim`, `Kasa` and `Bowl`, in four themes.

| Part | What it does | Give it | ms per frame |
|---|---|---|---|
| `Glass` | A panel's edge as thick glass: a lit rim, with the wallpaper refracted along it | the Pool's boxes, a small blurred wallpaper, a speed | 0.06 |
| `Depth` | The shadow, by height and speed | the surface, `lift` 0 to 1, a speed | under 0.03 |
| `Sheen` | Light passes over a surface once as it opens | `on` | under 0.03 |
| `Touch` | A surface gives under a press, and rings run out from the finger and are reflected at the sides | `press(x, y)`, `release()` | under 0.03 |
| `Glow` | The accent's glow under the selection | the surface, `on` | under 0.03 |
| `Rim` | An outline with a gradient of two colours | the surface's `radius`, `color`, `end` | under 0.02 |
| `Behind` | Dims what is behind an open panel: lightly near the panel, more at the edges | `part` 0 to 1, the panel's middle | under 0.03 |
| `Trail` | Motion blur that grows with the speed | the item, a speed; `hollow: 1` for a translucent one | under 0.03 |
| `Arrival` | A drop joins a pool: the surface bulges, swings and throws off droplets | `land(x, area, strength)` | under 0.02 |
| `Wash` | A new theme: a drop of its accent wells up where it was asked for, for as long as the change takes, and opens into a clear ring with the new desktop behind it | `before`, a picture of the old; `well(point, colour, day)`, `hold()` once the picture is there, `flow(…)` when all is done | not measured |
| `Plunge` | A large drop of a colour falls into the screen and bursts; its ring takes the colour to every corner | `home`, `at`, `press(colour)`, `rim` for the light on its edges; `reached` when to change | as `Wash` |
| `Uneri` | A ring of oil that swells with the music and throws off drops on a beat | the lines of `watari hear` | under 1 |
| `Brim` | A thick liquid that lies in a pill as far as a song has come. What is heard comes in at its front and runs back as waves | `value` 0 to 1, `pace`, the lines of `watari hear`; `pour()` for the next song | 0.03 (shader, on a Mac) |
| `Kasa` | A bar filled as far as there is of something, with a liquid that behaves by what is measured | `value` 0 to 1, `stuff`, `color` and `to`; `drop()`, `stir(much, way)` | not measured |
| `Bowl` | A round glass of which as much is wet as something has come, with room for a number in its pale middle. What it measures decides how it behaves: a timer (`clock`) swings with the seconds and runs out, a stretch of work (`tide`) comes in and its break goes out, what is done (`pool`) falls in as a drop | `kind`, `value` 0 to 1, `on`, `seen`; `last` for the last seconds | 0.06, in the bar 0.02 (shader, on a Mac) |
| `Ooze` (in Seseragi) | A drop of honey lands, spreads to its sides and lies flat | [its section](../README.md#ooze) | 0.03 (shader) |
| `Ripple` (in Seseragi) | From one wallpaper to the next | the top of its file | 0.2 |
| `Pool`, `Pond` (in Seseragi) | The liquid surface | [their](../README.md#pool) [sections](../README.md#pond) | see below |

Measured on a virtual machine's graphics card at 1920x1080 with `effects-bench.qml`; "under" where even hundreds of copies did not fill a frame. `tests/dev/shader-cost/effects` measures the shaders alone, on a Mac. `Ooze` was measured only there: 0.03 ms, or 0.06 when it covers all of 1920x1080 and 0.21 for 3840x2160.

## The budget

A frame lasts 16.7 ms at 60 Hz and 6.9 ms at 144 Hz, and has to include the windows and the rest of the desktop. So these are the limits for the graphics card, at 1920x1080 (four times as much at 3840x2160):

| | Limit | Measured on a Mac |
|---|---|---|
| At rest | nothing: no frame is drawn | |
| Everything that moves while a panel opens, changes or closes: `Pool`, `Glass`, `Depth`, `Sheen`, `Behind`, a highlight and its text | 1 ms together | 0.2 |
| A single effect that is over within a second: `Ooze`, `Ripple`, `Wash`, `Plunge` | 3 ms, and only one that covers the screen at a time | 0.04 to 0.07 |
| A strand of seven bubbles (`Soap`) with its necks, and one of them tearing | no more than a full-screen `Ripple` | 0.05 to 0.06, the `Ripple` 0.07 |
| What runs for long: `Uneri` | 1.5 ms, and no other expensive effect beside it | 1.2 |

A new part has to fit into its row. Each by itself on that Mac, the fastest of 40 rounds, in ms:

| | 1920x1080 | 3840x2160 |
|---|---|---|
| `Pool`, pill and panel | 0.012 | 0.035 |
| `Pool`, with three drops and a shadow | 0.014 | 0.039 |
| `Pool` of eleven boxes, with a shadow | 0.025 | 0.073 |
| `Pond`, a card of 276x190 with a shadow | 0.008 | 0.013 |
| `Poured`, `Dipped` | 0.016, 0.015 | 0.014, 0.015 |
| `Glass`, `Depth`, `Sheen`, `Behind` | 0.039, 0.033, 0.022, 0.018 | |
| `Ooze`, `Ripple`, `Wash` | 0.031, 0.070, 0.042 | |
| `Plunge`: falls, bursts, runs out | 0.01, 0.043, 0.037 | |
| Seven `Soap`: still, running together, tearing, with droplets only | 0.040, 0.048, 0.058, 0.041 | |
| `Uneri`, whole screen | 1.2 | 5.5 |

These are the shaders alone, on a fast card. The proportions carry over to other cards, the milliseconds do not. `Uneri` is by far the most expensive; on a weak card it exceeds its limit at 3840x2160 and should be drawn at half the size there. `Pool`, `Pond` and honey have not been measured on the virtual machine's card yet: `ONLY="pool,pool of eleven,pond,honey,uneri"` with `effects-bench.qml`.

## How they are made

- **`Rings`** gives Ripple its waves. The slope of the water depends only on the distance from where the drop fell, so it is computed once a frame for a row of 1024 or 2048 distances, and every pixel looks it up. Just after the impact the slopes are ten times as steep as later, so Ripple limits them relative to what is usual at that moment; a fixed limit clipped the waves into hard bands.
- **Reflected waves** are computed as if from a second drop, mirrored at the side: the method of images.
- **Trail** does not draw copies. The shader intersects the ray along the movement with the rounded box, which gives exactly how much of the last thirtieth of a second the item covered each pixel.
- **Arrival** keeps the volume. The bulge and the droplets in the air together always have the area that came in (`effects.mjs`, `effects.test.mjs`). The surface is fixed at its two ends, so a narrow one loses a little of a wide bulge there.
- **Uneri** is one distance field: a ring whose edge is a smooth curve through 32 frequency bands on either side, and up to eight drops joined to it with a smooth minimum. The distance to the edge gives the thickness, and the thickness gives the light. The calculations are in `uneri.mjs`. It is shown by the island's `uneri.qml`, not by the demo.
- **Brim** keeps the last 32 loudnesses, so its surface is the last seconds of the song: each moves back from the front, is smoothed by its neighbours and dies away. While it is fed it steps with the lines of `watari hear` and is drawn with every second one, 30 times a second. It is not on Water's clock then, because a song that plays for an hour is no movement that others should wait for; only a seek, a new song and the calm after the last sound are. The calculations are in `brim.mjs`. Like Uneri it needs a sound, so `tests/check/w-music` shows it, not the demo.
- **Kasa** (嵩, how high the water stands) is one set of rules with other numbers for each `stuff`, in `kasa.mjs`. The front is a spring. What moves the front heaps the liquid up there, and that runs along the surface as a wave, 16 heights long, is thrown back at the closed end and dies away; the front's face leans as it runs and rocks once it stands. `water` swings up to 5 pixels past its mark, `light` lights up instead of moving, `heavy` and `thick` take their time, `stream` is pushed on from behind with each piece that arrives, `choppy` is only stirred. At rest all of them are a plain bar with a line of light on the edge, and nothing is drawn. A change of less than 0.6 pixels is made without a movement. `tests/check/w-kasa` shows them.
- **Bowl** wets the wall by the share, not by the height: at a quarter the lowest quarter of the ring is full, so it is read as exactly as an arc, and half is a level line. All of it swings as one, by turning, so there is never more or less of it. Only what happens to it is on Water's clock: a value that jumps, a drop, a pause. The seconds and the slow waves go on for as long as somebody looks, `rate` times a second, and a small one in a bar leaves them out. Time that passes is one picture for each new value. The calculations are in `bowl.mjs`; `tests/check/w-bowl` shows it, not the demo.
- **Plunge** divides the screen into one slice per droplet, so a pixel only has to compute the droplet of its own slice, and fifteen droplets on tearing necks cost as much as one. The front is a circle that bulges towards each droplet. The lighting is in `gush.glsl`, and only the part of the screen it covers is drawn. The calculations are in `plunge.mjs`: a second press while the drop is in the air makes it larger, a later one drops another into the hollow of the first, and at most two are on the ground.
- **Wash** is a relative of Plunge: the same light (`gush.glsl`), but no droplets, so that what is read under it stays clean. The drop only ever grows, by the logarithm of the time, so it never stands still, and a picture taken of it in the middle always lies below it. The ring is honey as it lets go and a lens once it is thin: it shows the picture of the old bent, not itself. The drop is drawn only where it lies, the ring over the whole screen. The calculations are in `wash.mjs`.
- **Shadows** are a box blurred with a Gaussian, computed with the error function of the distance to its edge. One lookup, no blur pass.

## Adding one

Add a `.qml` here, a line in `qmldir`, a shader in `shaders/` if it needs one (`../shaders/build.sh`, and `vertexShader:` beside `fragmentShader:`, as [Seseragi's page](../README.md#using-and-changing-it) explains), and calculations in `effects.mjs` with a test. Then:

1. `visible` is false, or its `Loader` empty, while there is nothing to see.
2. It is moved by a `Spring`, or by `advance(dt)` after `Water.add(root)`, never by a `Timer` or a Qt animation.
3. Under `Water.reduced` it does not start.
4. On a light theme shadows are a thin tint of a colour, because black looks like dirt.
5. It has an example in `demo.qml`, in `effects-bench.qml` and in `tests/check/w-effects`.
