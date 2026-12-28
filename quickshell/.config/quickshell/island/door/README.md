# The door's world

The scene of the lock and the login: the wallpaper, with the snow-fairy bird of the logo in it. When
the screen locks, the wallpaper stays where it is, the windows leave
and the bird lands; when it unlocks, the bird flies off and the windows come back. Other code uses only
`Scene.qml`; its properties and signals are described at its top.

`qs -p …/island/door-demo.qml` shows it by itself, with a key for every place, mood, weather and hour
(it lists them), and slow motion with S. `PICTURE=/path/to/one.jpg` uses your own picture.

**Nothing moves by itself.** Snow and rain hang in the air as in a
print, and fall a little with each event. So a screen locked all
night draws no frames, and all movement answers something somebody did.

## The places

The wallpaper decides where the bird sits and what reacts (`places/`). Each place is a
file with the name of its scene; the interface they share is `places/Place.qml`.

| Place | The bird sits | A letter | Wrong password | Right password |
|---|---|---|---|---|
| `Yoake` | on a bare branch from the right, below the disc | a bud opens | the branch shakes, the buds shut | it flies before the disc |
| `Susuki` | on a low bough beside the great disc, grass before its feet | a firefly, by day a petal, comes and stays | the wind goes through the grass once and takes them | it flies before the disc |
| `Garyu` | on the back of the dragon, between two spines | embers wake between the scales | the sleeper breathes in, they go out | they run down the whole body |
| `Nagisa` | on the great stone in the sand | a ring runs out through the sand, and the sand keeps it | a wave comes up and smooths it | it flies out with the three white birds |
| `Own` | on the branch of Yoake, in front of any other picture | a bud opens | as Yoake | it flies up and away |

How strongly the scene reacts to a letter varies, so the letters cannot be counted from it.
If a picture is missing or broken, the theme's own scene is shown and the log says so.

Text has a contrast of at least 4.5:1 against the picture itself. In a picture of your own
`shaders/veil.frag` darkens the part under the text just enough, or lightens it on a light theme.

Each scene has two sets of colours (`dress`): Rosé Pine has the second one of Garyu and Nagisa, Gruvbox that of Yoake and Susuki.
There, and in a theme that shares the pictures of another (`walls`), the text takes the hue of the theme's own text, at the lightness of the place's `ink`, so its contrast stays the same
(`worn` in `Scene.qml`).

## The bird

| Mood | What it does |
|---|---|
| `asleep` | a ball, eyes shut, tail down; where it snows, snow on its head |
| `awake` | one eye, then the other, then it shakes itself and hops nearer to the field; it looks at the pointer, or at what is typed |
| letters | it nods, and winks now and then |
| `capitals` | its tuft goes up |
| `looking` | head to one side, listening |
| `no` | it shakes its head once, tuft down; the second time in a row (`wrongs`) it looks puzzled, from the third on it waits patiently |
| `tired` | its lids grow heavy and it sinks a little |
| `open` | it laughs and crouches (`poised`), opens its wings and flies in front of the light, and if `home` is set on to there, getting smaller; then it emits `gone()` |

Any mood can change into any other halfway. With `Water.reduced` nothing moves, and the old
picture cross-fades into the new one.

## Locking and unlocking

The lock and the desktop are two programs, but the change from one to the other looks like one movement.

**Locking.** `lock.sh` writes to `locking`. The island saves the wallpaper of each screen and its state
(`wall.json`, read by `DoorPaper.qml`), and fades the windows into the light of the wallpaper
(`parts/DoorDusk.qml`) until only the wallpaper is left. The first frame of the lock is that wallpaper
(`Wall.qml`), pixel for pixel, and then the bird comes out of the island (`arrive()`). The lock does not wait
for the island: without it, it finds out the chosen wallpaper itself.

**Unlocking.** When the password is right the lock stops at `poised` and sends `state()`: the position and
speed of each spring, the order of the buds, the state of the wallpaper. Nothing that was typed is in it. The
island loads its own scene with that state (`take()`), draws it and reports back, and only then does the
lock end. `release()` lets the movement go on at the same speed (`parts/DoorWay.qml`). `Way.qml` with
`shaders/way.frag` draws the opening, which grows from the disc with a lit edge. The desktop's
wallpaper continues from the state of this one (`Backdrop.unlocked`), so nothing jumps.
`renew()` draws cached pictures again after the window's scale has changed.

Add every new spring to `springs` too, or it jumps at the handover. `tests/check/w-lock-place`
compares the two pictures pixel by pixel, and `w-lock-walls` the lock's wallpaper with the desktop's.

**The login** has the same scene, with the wallpaper and theme last used on the desktop. It does not read
your home: `Greeting.qml` writes them into `/var/cache/island-login`, a folder made by `setup.sh login`
that only you can write and only the login screen can read.

## How it is made

- `place.mjs` finds things in the wallpapers on a screen of any shape: `spot()` for a point in the
  picture, `disc()` for the light, `scene()` for the name of the scene. It does not depend on Qt.
  `places/ukiyo.mjs` and `places/shore.mjs` have the layouts of the places.
- `Wall.qml`: the desktop's own `LivingScene`, or the picture cropped as the desktop crops it. It is drawn into
  a texture, and again only when something in it moves.
- `Bird.qml`, `shaders/bird.frag`: the bird in 3D. There is no model and no picture of it: the
  fragment shader ray-marches a signed distance field, the function `field`. The body is the
  logo's outline, a sum of cosines, as a solid of revolution; the head can turn. All lengths are
  in the logo's units, and seen from the front at rest its outline, eyes and beak are where the logo
  has them, which the check measures. The tail and the open wings are flat, lit feathers. The place's
  light (`light`) changes only the bird's colours, never its shape.
- A pose is a handful of numbers for the shader (awake, direction of the head, crouched, ruffled,
  wings), each on a `seseragi` spring in `Bird.qml`. So any pose changes into any other, and once the
  springs are at rest the shader does not run and the bird costs nothing.
- `shaders/flat.frag`: the same bird without depth, as in the logo. `Bird.lit` chooses: 0 is
  flat, above 0 is 3D. `Bird.ground: false` leaves out its shadow, for a bird that stands on nothing.
  In the scene it is turned by some ten degrees and fluffed up; `Bird.straight: true` is the logo's
  view, exactly from the front and smooth.
- `Air.qml`: snow, rain and fog, only when they are outside too. `Night.qml`: dims the scene when nobody is there.
- The light on the bird: `Bird.keyLight` comes from the direction of the disc, `fillLight` from all
  round, `rimLight` shines through the down at its edge, and `strength` scales them all (0 is the logo's
  own colours). A spring moves each from one light to the next. They only darken, so white stays white, and the cheeks keep most
  of their pink. A strong `fill` turns the bird blue, so keep it pale. Its shadow (`ground`, `bed`) is made for a
  thin branch; a place with something broader draws its own and sets `shades`.
- The time is in `parts/Door.qml` with `parts/DoorDepth.qml`: digits in the theme's font and the
  place's `ink`, with a thin edge of the same light. They stay on the side of `timeRoom` that is
  nearer to the edge of the screen, and so does the password field in `fieldRoom`.
- `places/Branch.qml`: the branch of Yoake, Susuki and Own, from a layout in `places/ukiyo.mjs`. Each limb is a `Stroke.qml`
  (`shaders/brush.*`), painted like a brush stroke as the bird arrives; the blossoms are `Bloom.qml`.
- `places/Felt.qml` decides how many buds are open or lights are lit. Each letter adds a varying amount, so the scene never
  shows how many letters there are.
- `places/Meadow.qml`: the wallpaper's nearest blades of grass again, in front of the bird (`seseragi/shaders/meadow.*`, which shares
  `tiles.glsl` and `grass.glsl` with `susuki.*`), with a tuft before its feet. `Mote.qml` is one firefly or one petal.
- `tests/check/w-door-ukiyo` checks where everything stands and measures the contrast of the text, on living and on still pictures.
- `Mark.qml`: the logo at any size, made of the same bird, flat, with `Sun`, `Limb` and `Sprig`.
- `still.sh SIZE THEME [OUT.png]`: saves the 3D bird as a square picture, awake, from the front, on a
  transparent background. THEME is any theme's name, like `ukiyo-light`; the square is the logo's. It
  needs `qs` and a running desktop, but no graphics card. It shows `Still.qml`, in a window
  of one transparent pixel.
- All motion is on `seseragi` springs. What follows something else depends on the progress of
  that, not on a timer: the second eye opens when waking is half done. So it can also run backwards.

## Adding things

- **A place**, for a new living scene: add its name to `scene()` and its light to `disc()` in `place.mjs`, and a file
  with that name to `places/`, beginning with `Place { … }`. Set where the bird stands (`roost`), where the text
  goes and in what ink, and what reacts. Then add its name to the lists in `tests/check/w-door-scene`.
- **A mood**: add a name to `mood` in `Scene.qml`; in `Bird.qml` set the target of each spring in its `to`,
  and push one in `onMoodChanged` for anything that happens once. Add a key in `Demo.qml`, and the name to
  `way` in `tests/check/w-door-scene.qml`.
- **A weather**: `look()` in `sky.mjs` turns weather codes into amounts of snow, rain and fog. A new kind needs a
  number there, a spring in `Scene.qml` and its drawing in `air.frag`.
- **After changing a shader** run `shaders/build.sh` (needs `qsb`), and keep the `.qsb` beside it. Changes to the
  bird's shape go into both `bird.frag` and `flat.frag`.
- Then run `tests/check/w-door-scene`.
