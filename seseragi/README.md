# Seseragi

Seseragi (せせらぎ, the murmur of a small stream) is a fluid motion engine, for people who write interfaces in Qt Quick or [Quickshell](https://quickshell.org). It is part of [Kazahana](../README.md), and can be used without it.

What it moves has weight and thickness, runs together where it touches and tears when it is pulled apart. Any movement can be interrupted and keeps its speed.

`qs -p seseragi/gallery.qml` shows most parts live, with sliders for their numbers, and `qs -p seseragi/effects.qml` the effects. `strand.qml` shows the soap bubbles with your own pictures. [MOTION.md](MOTION.md) explains the model.

| You want | Use |
|---|---|
| shapes that merge and separate like liquid | [`Pool`](#pool) |
| a highlight that flows from one button to the next like honey | [`Pour`](#pour), drawn by [`Poured`](#poured), the text over it by [`Dipped`](#dipped) |
| a thick drop that lands and fills a box | [`Ooze`](#ooze) |
| soap bubbles on a strand, one of them large | [`Foam`](#foam), each drawn by [`Soap`](#soap), leaving their box through [`Spout`](#spout) |
| a panel or card that takes the size of its content | [`Pond`](#pond) |
| a box that stretches as it moves | [`Drop`](#drop), drawn by [`Bead`](#bead) or anything else |
| to drag something and let it glide on | [`Hand`](#hand) |
| items in a row that move together | [`Body`](#body) |
| items in a row that appear one after another | [`Wave`](#wave) |
| to animate a number: a width, a position, an opacity | [`Spring`](#spring) |
| to smooth the jumps of a size you do not control | [`Extent`](#extent) |
| a number whose digits roll | [`Roll`](#roll) |
| to animate a colour | [`Tint`](#tint) |
| slow motion, no motion, the named characters | [`Water`](#water) |
| a transition between pictures, a blur, a pointer, a living wallpaper | `Ripple`, `Blur`, `Arrow`, `LivingScene`: each file says at its top how to use it |
| light, glass, shadows, a colour that bursts over the screen, a ring that moves with music, a bar or a round glass that fills | the parts in [effects](effects/README.md) |

```qml
import QtQuick
import qs.seseragi // without Quickshell: import "seseragi"

Rectangle {
    id: bar
    property bool open: false
    width: wide.value; height: 40; color: "#89b4fa"
    Spring { id: wide; to: bar.open ? 600 : 200; feel: Water.flow }
    TapHandler { onTapped: bar.open = !bar.open }
}
```

## Characters

`feel: [settle time in seconds, overshoot]` sets how something moves. The overshoot is a share of the distance. Any two numbers work. These have names:

| | Settles in, overshoot | For |
|---|---|---|
| `Water.still` | 0.33 s, none | text, colour, opacity |
| `Water.calm` | 0.43 s, none | large things |
| `Water.flow` | 0.40 s, 3.5% | most things |
| `Water.drop` | 0.56 s, 9% | small things that land |
| `Water.snap` | 0.20 s, 0.1% | under a finger |
| `Water.honey` | 0.34 s, none | thick liquid |

## What all of them share

Change `to` at any time: the movement goes on from its current position and speed. `moving` is true while it moves, and `settled()` is emitted once when it arrives. `enabled: false` puts it at its target at once. `epsilon` is the largest invisible change: 0.2 for pixels, 0.002 for a value from 0 to 1. If it is too small it costs frames; if it is too large the movement ends in a tiny jump.

On a mistake (a `feel` with one number, a `to` that is not a number) a part logs one line beginning with `seseragi:` and does not move, or goes straight to its target. The clock still stops.

In the tables below, a number or name at the end of a description is the default. In the examples, `open`, `chosen` and `volume` are properties of your own.

### Spring

Animates a number towards a target.

| | | |
|---|---|---|
| `to` | real | the target |
| `value` | real | the current value. Bind to this |
| `velocity` | real | in units per second |
| `feel` | list | its character. `Water.flow` |
| `epsilon` | real | 0.2 |
| `most` | real | the largest overshoot, in units, for any distance. 0 is no limit |
| `follow` | bool | for a `to` that moves continuously, as under a finger: moves with it instead of lagging. Without this, `Water.snap` is 0.06 s behind |
| `enabled` | bool | |
| `moving`, `held` | bool | whether it moves; whether a `Hand` holds it |
| `jump(x)` | | go to `x` at once. Ends a binding on `to` |
| `from(x)` | | start at `x` and move to `to`, keeping the binding on `to` |
| `shift(d)` | | add `d` to the value and keep the speed, for when the item itself has jumped |
| `push(v)` | | add to the speed, in units per second |
| `hold()`, `put(x, v)`, `release()` | | stop the clock for it, place it, let it go. `Hand` does this for you |
| `settled()` | signal | |

```qml
Spring { id: turn; to: open ? 180 : 0; feel: Water.drop; most: 6 }
Rectangle { width: 40; height: 4; rotation: turn.value }
```

### Body

Positions in a row, coupled to each other: push one and its neighbours follow, and all come to rest together.

| | | |
|---|---|---|
| `to` | list of real | the targets. An added item starts at its target |
| `values`, `velocities` | list of real | current positions and speeds |
| `link` | real | how strongly neighbours are coupled, 0 for not at all. 0.6 |
| `feel`, `epsilon`, `enabled`, `moving` | | as for all |
| `jump()` | | go to the target at once |
| `settled()` | signal | |

```qml
Body { id: dots; to: [0, 1, 2, 3].map(i => i * 18 + (i > chosen ? 19 : 0)) }
Repeater { model: 4; Rectangle { required property int index; x: dots.values[index] ?? 0; width: 11; height: 11 } }
```

### Wave

Items in a row that appear one after another, from one of them outward. Reversed halfway, it runs back from where it is: the last to appear are the first to go, and those it has not reached do not move.

| | | |
|---|---|---|
| `count` | int | how many |
| `on` | bool | whether they are shown |
| `from` | real | the index it starts at. 1.5 is between two |
| `gap` | real | seconds from one to the next. 0.025 |
| `within` | real | the last starts no later than this, in seconds; a long row gets shorter gaps. 0 is no limit |
| `values` | list of real | 0 to 1 for each; with overshoot briefly more than 1 |
| `feel`, `epsilon`, `enabled`, `moving` | | as for all |
| `jump()`, `again()` | | go to the end at once; start from the beginning |
| `settled()` | signal | |

```qml
Wave { id: wave; count: 8; on: open; from: chosen }
Row {
    spacing: 6
    Repeater { model: 8; Rectangle { required property int index; readonly property real part: wave.values[index] ?? 0; width: 20; height: 20; opacity: Math.min(1, part); scale: 0.7 + 0.3 * part } }
}
```

### Extent

Smooths a size that is decided elsewhere. If that size jumps, for example when one panel replaces another or a row is removed, `value` moves smoothly to the new one. If it is already being animated step by step, `value` follows without lag.

| | | |
|---|---|---|
| `to` | real | the size decided elsewhere |
| `value` | real | the size to draw |
| `velocity` | real | the speed of the smoothed part |
| `leap` | real | a change from rest that is larger than this counts as a jump. 6 |
| `feel`, `epsilon`, `enabled`, `moving` | | as for all |
| `jump()` | | go to `to` at once |
| `settled()` | signal | |

```qml
Extent { id: high; to: open ? 160 : 40 }
Rectangle { width: 200; height: high.value; clip: high.moving }
```

### Pond

A panel that takes the size of its content, as the island's notch does. When the content grows, shrinks or is replaced, the panel's size follows on a spring while the text stays still on whole pixels. It can open out of the button that was pressed and close back into it. All of this can be reversed halfway.

| | | |
|---|---|---|
| `content` | list | the items in it. Each gives its size (`implicitWidth`, or else `width`) and `Pond` positions it, so set no anchors and no `x`. Only one is shown at a time; `Pond` sets their `opacity`, `visible` and `enabled` |
| `holds` | Item | the one that is shown; by default the first. With `null` the size stays as it was |
| `pad` | real | the padding round it |
| `wide`, `high` | real | a fixed size to animate to instead. 0 is the content's size |
| `goalWidth`, `goalHeight` | real, read | the size it is moving to, or has. The content may depend on these, never on the `width` of the `Pond` |
| `stays` | int | the point that stays still while the size changes: `Item.TopLeft`, `Item.Top`, `Item.Center`, … Use the one you anchor it by |
| `radius` | real | its corners. 16 |
| `open` | bool | whether it is shown. Closed, it draws nothing |
| `seed`, `seedRadius` | rect, real | the box it opens out of and closes into, in its own coordinates. Without a width it grows in place |
| `feel`, `opens` | list | the character of its size, `[0.34, 0.004]`, and of opening and closing |
| `flows` | bool | `false` turns the motion off |
| `shown` | real, read | how far it is open, 0 to 1 |
| `body`, `corner` | rect, real, read | its current outline in its own coordinates, and its corner radius: for a `Glass`, a `Depth`, the basin of an `Ooze` |
| `drawn` | bool | `false` draws no surface, for when you give `body` to a `Pool` of your own |
| `color`, `edge`, `shade`, `shadeSize`, `shadeDrop`, `reach` | | its surface, as for `Pool` |
| `others`, `othersRadius` | list of rect, real | up to ten more boxes of the same liquid, in its own coordinates, that merge with it and separate |
| `moving` | bool, read | |
| `jump()` | | go to the target at once |
| `settled()` | signal | |

```qml
Pond {
    id: card
    x: 40; y: 60; pad: 12; radius: 14; color: "#1e1e2e"
    open: volume !== 40; seed: Qt.rect(0, -40, 90, 30); seedRadius: 9
    holds: chosen === 2 ? rows : word
    Text { id: word; text: "Two rows"; color: "#cdd6f4" }
    Column { id: rows; Repeater { model: 2; Rectangle { width: 200; height: 40; color: "#313244" } } }
}
```

### Drop

A box with a spring on each side. The leading side is faster, so the box stretches on the way and contracts on arrival.

| | | |
|---|---|---|
| `x`, `y`, `width`, `height` | real | the target, in pixels |
| `left`, `right`, `top`, `bottom`, `wide`, `high` | real | the current sides and size |
| `stretch` | real | how much sooner the front arrives; 0 keeps the box rigid. 0.3 |
| `most` | real | the largest overshoot of a side, in pixels. 12 |
| `feel`, `enabled`, `moving` | | as for all |
| `jump()` | | go to the target at once |

```qml
Drop { id: mark; x: chosen * 90; width: 80; height: 30; feel: Water.drop }
Rectangle { x: mark.left; y: mark.top; width: mark.wide; height: mark.high; radius: 8 }
```

### Bead

Draws a horizontal `Drop` with a big head, a neck and a tapering tail, lit from above.

| | | |
|---|---|---|
| `drop` | Drop | the one to draw |
| `ink` | color | |
| `tail` | rect | the current position of the round rear end, for a `Trail` |

```qml
Drop { id: bead; x: chosen * 18; width: 30; height: 11; stretch: 0.55 }
Bead { drop: bead; ink: "#89b4fa" }
```

### Pour

A rounded box that is poured from one place to the next. The front starts at once, the thick body follows slowly, and the liquid between them thins to a thread, tears and is drawn in. It reaches a neighbour in 0.35 s and the farthest target in less than 0.5 s, without overshoot. A new target halfway continues from its position and speed. At rest it is exactly its box.

| | | |
|---|---|---|
| `go(x, y, width, height, radius)` | | flow there. If nothing is shown yet, it grows there |
| `hop(x, y, width, height, radius)` | | fade out here and in there, without the way between |
| `hold(left, right, top, height, radius, wide, rightward, gone)` | | sets its shape directly, for example from a finger. `wide` is its width when not stretched, `gone` how much of it has reached the front, from 0 (thick) to 1 (a thread) |
| `within` | empty | a rectangle it stays inside on its way, in case its targets move meanwhile |
| `put(x, y, width, height, radius)` | | its target has moved: moves it along at once, also halfway |
| `leave()` | | shrink away in place |
| `jump()` | | finish at once |
| `x`, `y`, `width`, `height`, `radius` | real | the target |
| `there` | real | how far it has grown, 0 to 1 |
| `shown`, `moving` | bool | whether any of it is visible; whether it moves |

```qml
Pour { id: light; Component.onCompleted: { go(0, 0, 80, 30, 9); jump(); go(90, 0, 60, 30, 9); } }
Poured { pour: light; color: "#cba6f7" }
```

### Poured

Draws a `Pour` in one draw call. Put it into the item whose coordinates the `Pour` uses. At rest a plain `Rectangle` would look the same.

| | | |
|---|---|---|
| `pour` | Pour | the one to draw |
| `color` | color | |
| `was`, `dye` | color, real | the previous colour, and how far it has changed to `color`; 1 is all the way |
| `end`, `wasEnd` | color | for a gradient: the colour of the far side, now and before |
| `trail` | color | the colour its rear takes on the way |
| `glow`, `glowSize` | real | the strength of the glow round it, 0 for none, and its width in pixels, 7 |

```qml
Pour { id: under; Component.onCompleted: go(20, 10, 120, 34, 9) }
Poured { pour: under; color: "#89b4fa"; glow: 0.4 }
```

### Dipped

Text with a `Pour` running under it: one colour over the `Pour` and another beside it, split exactly at its edge, so that it is readable in every frame. While `Dipped` is visible it draws `of` in its place.

| | | |
|---|---|---|
| `pour` | Pour | the one that runs under the text |
| `of` | Item | the text. Only its alpha is used, not its colour |
| `at` | point | the position of `of`, in the coordinates of the `Pour` |
| `shown` | real | the scale at which `of` is shown there. 1 |
| `beside`, `over` | color | the text's colour outside the `Pour` and over it |
| `dots` | real | the device pixel ratio. 1 |

```qml
Pour { id: below; Component.onCompleted: go(0, 0, 40, 30, 9) }
Poured { pour: below; color: "#cba6f7" }
Text { id: word; text: "Honey"; font.pixelSize: 20 }
Dipped { pour: below; of: word; beside: "#cdd6f4"; over: "#11111b" }
```

### Ooze

A thick drop that lands, seen from above. It sinks, carries on a little in the direction it was thrown, spreads as one round front to the sides of its basin, fills the corners last and lies flat 0.56 to 0.68 s after it touched. It never draws back. It is centred on where it lands. If another drop lands meanwhile, the first finishes where it was; up to three run at once.

| | | |
|---|---|---|
| `diameter` | real, 200 | the size of the drop as it touches |
| `ink`, `shine`, `shade` | color | its body, its gloss, its shadow and dark side; the alpha is the strength. On a light theme use a thin tint for `shade`, not black |
| `basin`, `corner` | rect, real 10 | the box it fills, in its own coordinates, and the radius of its corners. Without a width there is no edge |
| `picture`, `pictureRect` | Item, rect | the picture below, which is refracted through it, and its position |
| `gather` | real, 1 | how much of the picture is squeezed into the drop as it touches, 0 to 1 |
| `bare` | color, transparent | the colour of the part of the basin it has not reached yet |
| `lean` | point | its velocity as it touches, in pixels per second. Set it before `touch` |
| `drawn` | point | how elongated it is as it touches: the direction, with a length of up to 0.6. It becomes round while it spreads |
| `touch(speed)`, `land(speed)` | | it touches now; it is let go now and touches in 0.08 s |
| `start(strength)`, `most`, `strength` | real | the same with a strength from 0 to 1; the largest strength allowed; the strength it landed with |
| `stop()` | | remove it at once |
| `active`, `moving` | bool, read | whether it runs |
| `covered`, `sunk` | real, read | the share of the basin it has covered, and how flat it lies. Both only grow, and are 1 at rest |
| `clock`, `time` | real, read | seconds since it was started, and since it touched |

```qml
Ooze {
	x: 200 - width / 2; y: 150 - height / 2; diameter: 160
	basin: Qt.rect(-x, -y, 400, 300); ink: "#59cba6f7"
	Component.onCompleted: { lean = Qt.point(900, 0); touch(900); }
}
```

### Hand

Connects a drag to a `Spring`. While held, the spring is exactly where the finger puts it. When let go it continues at the finger's speed of the last 0.08 s, or stays if the finger rested first.

| | | |
|---|---|---|
| `spring` | Spring | the one it moves |
| `gain` | real | how far the spring moves for one unit of the finger |
| `low`, `high` | real | the limits, in the spring's units |
| `give` | real | how far it can be pulled past the limits, with growing resistance. 0 |
| `rests` | bool | whether a pause counts as standing still. Set `false` for a wheel, which only ends by sending nothing more |
| `held`, `speed`, `end` | | whether it is held; the finger's speed; where the spring would glide to |
| `take(at)`, `moveTo(at)`, `move(by)` | | start a drag; move to a position; move by a distance |
| `letGo(choose)` | | end the drag. Set the spring's target in `choose(end)` |

```qml
Spring { id: page; to: 0; epsilon: 0.001 }
Hand { id: hand; spring: page; gain: -1 / 600; low: -1; high: 1; give: 0.2 }
Item {
    x: -page.value * 600; width: 600; height: 300
    DragHandler {
        target: null
        onActiveChanged: active ? hand.take(activeTranslation.x) : hand.letGo(end => page.to = Math.max(-1, Math.min(1, Math.round(end))))
        onActiveTranslationChanged: if (active) hand.moveTo(activeTranslation.x)
    }
}
```

### Pool

Rounded boxes of one liquid, six by name and up to five more in a list, with outline and shadow, in one draw call. Boxes near each other merge. As they separate, a neck forms, thins and tears; its volume is taken from the two boxes.

| | | |
|---|---|---|
| `a` … `f` | rect | the boxes. One without a width is absent. `a` is the main one: each box connects to the nearest one before it |
| `radiusA` … `radiusF` | real | their corners |
| `reach` | real | the distance at which they attract each other, in pixels. The neck tears at a third of it. A box inside another attracts nothing. 18 |
| `reachB` … `reachF` | real | the same for a single box |
| `more` | list of rect | up to five more, in the colour of `a`. Give the largest number you need from the start, and leave the unused ones without a width |
| `moreRadius`, `moreReach` | real | their corners and their reach |
| `volume` | real | how much of a neck's volume is taken from its boxes. 1 |
| `color`, `edge`, `shade` | color | fill, outline, shadow |
| `toneB` … `toneF` | color | a separate colour for a box, which blends into the others where they touch |
| `shadeSize`, `shadeDrop` | real | the softness and the vertical offset of the shadow |

```qml
Spring { id: out; to: open ? 1 : 0; feel: Water.drop; epsilon: 0.002 }
Pool {
    width: 400; height: 80; reach: 26
    a: Qt.rect(100, 20, 160, 34); radiusA: 17
    b: Qt.rect(226 + 46 * out.value, 20, 34, 34); radiusB: 17; toneB: "#f38ba8"
    color: "#1e1e2e"; edge: "#40cdd6f4"; shade: "#80000000"
}
```

### Roll

A number whose digits roll to the next value, each by the shortest way. Other characters stand still. At rest it is plain text. Do not use it for a value that changes every second, because it would never be at rest.

| | | |
|---|---|---|
| `text` | string | `12:45`, `80%` |
| `color`, `font` | | use tabular figures: `font.features: ({ tnum: 1 })` |
| `feel`, `enabled`, `moving` | | as for all |

```qml
Roll { text: volume + "%"; color: "#cdd6f4"; font.pixelSize: 30 }
```

### Tint

Animates a colour in OKLab, Björn Ottosson's colour space, so that the middle is neither duller nor darker than both ends.

| | | |
|---|---|---|
| `to` | color | the target |
| `value` | color | the current colour. Bind to this |
| `feel`, `enabled`, `moving` | | as for all. `Water.still` |
| `settled()` | signal | |

```qml
Tint { id: ink; to: chosen === 2 ? "#89b4fa" : "#585b70" }
Rectangle { width: 20; height: 20; color: ink.value }
```

### Foam

The layout and motion of a strand of bubbles: any number of them on a gentle arc, with the selected one large in the middle. They come out of a box and go back into it, move as one body, and can be dragged and thrown. As the selection moves, the area one bubble loses goes to the next.

| | | |
|---|---|---|
| `count`, `place` | int, real | how many, and which one is selected |
| `area` | size | the space they hang in, in pixels |
| `large`, `small` | real | the radius of the middle one, and of those farthest out |
| `middle` | real | how far down the area the large one hangs, as a share of its height. 0.46 |
| `home`, `out` | rect, bool | the box they come out of, and whether they are out |
| `stands` | int | a bubble that is in its place from the start and does not come out of the box; -1 is none |
| `from`, `till` | int, read | the first and the last visible bubble, seven at most |
| `at(i)` | | bubble i: its centre `x`, `y`, its radius `r`, its elongation `squash` along the angle `lean`, `near` (1 in the middle, 0 far away), `there` (0 in its box, 1 out), `empty`, and `tear`, the seconds since its skin tore, or -1. It returns the same object every time, so do not keep it |
| `take(x, y)`, `drag(x, y)`, `letGo()` | | drag the strand; the point you took stays under the finger. `letGo` returns the index it will stop at: set `place` to that |
| `poke(i, x, y, strength)` | | the pointer is there: from 0 to 1 the bubble dents, below 0 it leans towards it, 0 ends it |
| `burst(i, x, y)`, `refill(i)` | | tear its skin there, or where it was poked last, after which it closes again small and clear; bring its picture back |
| `jump()` | | finish all movement at once |
| `steps` | int, read | counts up whenever something moved |
| `moving`, `held` | bool, read | |
| `settled()`, `gone()` | signal | they have come to rest; they are all back in the box |

```qml
Foam { id: foam; count: 5; place: 2; area: Qt.size(800, 500); home: Qt.rect(340, 0, 120, 30); out: true }
Repeater { model: 5; Rectangle { required property int index; readonly property var b: foam.at(index); x: b.x - b.r; y: b.y - b.r; width: 2 * b.r; height: width; radius: b.r } }
```

### Soap

Draws one bubble of a `Foam` with a picture in it. It positions itself: put it into the item whose coordinates the `Foam` uses. Do not name the `Foam`'s id `foam`, because that would mean the property itself.

| | | |
|---|---|---|
| `foam`, `index` | Foam, int | which one |
| `picture`, `pictureBefore`, `pictureAfter` | Item | the picture in it, and in the ones before and after |
| `fit`, `fitBefore`, `fitAfter` | size | how much of each picture is shown |
| `cover(wide, high, close)` | | the `fit` with which a picture of this size fills a bubble; `close` is a zoom, 2 shows half as much |
| `heart`, `heartBefore`, `heartAfter` | point | the focal point of each picture, 0 to 1 each way. The view never leaves the picture. 0.5, 0.5 |
| `wall` | Item | a small copy of the wallpaper, whose colours tint the reflections. White |
| `sun` | point | the position of the moon or sun on the wallpaper, 0 to 1 each way. Outside of that none is reflected, but the light still comes from there. From above |
| `glow` | color | the colour of that moon or sun. White |
| `dim`, `ink` | real, color | fades the bubble to the colour `ink`, by `dim` |
| `drop` | color | its colour while it leaves its box: the box's own. `ink` |
| `skin` | real | the strength of the soap film's colours and reflections. 1 |
| `night` | bool | whether the theme is dark |
| `empty` | real | 1 is clear, without its picture |

```qml
Foam { id: strand; count: 1; area: Qt.size(400, 300); out: true }
Rectangle { id: face; width: 64; height: 64; color: "#89b4fa"; layer.enabled: true }
Soap { foam: strand; index: 0; picture: face; fit: cover(64, 64) }
```

### Spout

Draws a `Foam`'s bubbles leaving their box and coming back: the box swells, and drops hang from it on necks that thin and tear. It is a `Pool` of the box and the bubbles near it, and draws nothing when there are none. Put it under the bubbles, at 0, 0 of the item whose coordinates the `Foam` uses, in the colour of the box.

| | | |
|---|---|---|
| `foam` | Foam | the one it belongs to |
| `radius` | real | the corners of the box; by default fully round |

```qml
Foam { id: strand; count: 5; area: Qt.size(800, 500); home: Qt.rect(340, 0, 120, 30); out: true }
Spout { foam: strand; color: "#1e1e2e" }
```

### Water

The shared settings, and the one clock for all parts, which stops while nothing moves.

| | | |
|---|---|---|
| `still`, `calm`, `flow`, `drop`, `snap`, `honey` | list | the characters |
| `reduced` | bool | no motion, for people it makes sick: everything goes to its target at once. `settled()` is still emitted |
| `speed` | real | 0.1 is slow motion |
| `moving` | int | how many parts are moving |
| `behind` | int | yours to count: how many of those nothing needs to wait for, such as a moving wallpaper |
| `mix(from, to, part)` | color | mixes two colours in OKLab |
| `ticked(dt)` | signal | after each step, with its length in seconds |

Your own part joins the clock with `Water.add(this)`. It needs a function `advance(dt)` that returns whether there is more to do, and has to call `Water.forget(this)` when it is destroyed.

## Why not `Behavior` and `NumberAnimation`

They have a fixed duration and start from a standstill, so a change halfway gives a jolt. A spring has no duration, only a position, a speed and a target.

Every step is the exact solution of the spring's equation, not a numerical estimate, so a slow frame still lands in the right place and the motion cannot become unstable. The clock stops when the last spring is at rest; after that nothing is computed or drawn.

## Beyond Qt

The same kind of spring moves the windows of the compositors. Their characters are in `FEELS` in `water.mjs`, which does not depend on Qt. `seseragi/build` turns them into the stiffness and damping of a unit mass, which is what Minato, niri and Hyprland take, and writes those into their configurations.

## Using and changing it

All commands are for the root of the repository.

- **Installing**: `seseragi/copy-to ~/.config/quickshell/YOURS/seseragi` copies it into a Quickshell configuration. It is QML, JavaScript and shaders that `qsb` has compiled to SPIR-V, GLSL 330 and 300 es, HLSL 5.0 and MSL 1.2, so the same files run on x86_64 and ARM. The parts were tried with OpenGL and OpenGL ES on Linux; with Metal, on a Mac, only the shaders alone.
- **A new part** is a file, a line in `qmldir` and a section above. Put private properties below the line `// Private`. Then run `seseragi/build`, which writes the island's copy and the desktops' numbers (`seseragi/build --check` says whether they are up to date).
- **After changing a shader** run `seseragi/shaders/build.sh`. It needs `qsb` from Qt Shader Tools.
- **Every `fragmentShader:` has a `vertexShader:` beside it**, `shaders/plain.vert.qsb` if it has nothing to do. Without one Qt takes its own, which is written in an older GLSL, and OpenGL ES may refuse to join the two. The effect is then not drawn.
- **Tests**: `node --test seseragi/tests/*.test.mjs seseragi/effects/*.test.mjs` tests the motion, the clock, the liquid and this page; `hard.test.mjs` in both folders tries absurd frame times, empty sizes and `NaN`. `qs -p seseragi/lifetimes.qml` runs the parts and every example here. `bench.qml` measures frame times and says at its top how to run it.

## Limits

`Pool` joins at most eleven boxes, and each has one neck. While a `Pond` moves it clips its content to its box, not to the round corners, so leave some `pad`. `Ripple` needs both pictures in memory while it runs.

## Licence

Under the [GPL, version 3 or later](../LICENSE), the shaders too. A program distributed with Seseragi in it has to be compatible with that licence.
