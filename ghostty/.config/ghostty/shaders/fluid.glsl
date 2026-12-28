// The cursor draws a little oil behind it, and the text lies on top of it.
//
// Each key leaves a small pool of oil at the cursor, with a thread behind it along the bottom
// of the line. While you type fast this is one ribbon; when you type slowly the thread is drawn
// into the pool before the next key. Deleting pulls it back. A jump of the cursor stretches it
// thinly across the way. On a new line, or one line up or down, a little oil appears at the new
// place. When you stop, it flattens and fades.
//
// It is drawn under the text: letters keep their exact colour, their smoothed edges blend into
// the oil as they did into the background, and the alpha never changes.
// After LASTS seconds the picture is unchanged.

#define STRENGTH 0.7  // how strong it looks, 0 to 1; 0 is invisible
#define LASTS 0.90    // seconds until all is over
#define HOLD  0.30    // seconds the pool stays whole before it begins to sink
#define TAIL  5.6     // how far the ribbon reaches behind a key, in letters
#define PACE  0.13    // seconds in which it draws in by one letter: an ordinary typing speed
#define THICK 0.33    // half the ribbon's thickness at the pool, as a share of the line height
#define FILM  0.25    // how far its colours stray from the accent to both sides, in radians of hue
#define QUICK 0.045   // a jump followed by another within this many seconds draws nothing

// The two springs of HONEY in seseragi/water.mjs, neither of which overshoots: the front arrives
// in 0.155 s; the body follows a target that itself moves on a spring, 0.21 s each.
const float FRONT = 44.929583, BODY = 33.162311;
// What is left of the way after t seconds: 1 at the start.
float front(float t) { float x = FRONT * max(t, 0.0); return (1.0 + x) * exp(-x); }
float rest_(float t) { float x = BODY * max(t, 0.0); return (1.0 + x * (1.0 + x * (0.5 + x / 6.0))) * exp(-x); }

// Each shape gives the distance to its edge, negative inside, and the direction in which that grows.
vec3 pool(vec2 p, vec2 at, vec2 h, float round_) {
    vec2 c = p - at;
    round_ = min(round_, min(h.x, h.y));
    vec2 q = abs(c) - h + round_, o = max(q, 0.0);
    float away = length(o);
    vec2 slope = away > 0.0 ? o / away : q.x > q.y ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
    return vec3(away + min(max(q.x, q.y), 0.0) - round_, slope * vec2(c.x < 0.0 ? -1.0 : 1.0, c.y < 0.0 ? -1.0 : 1.0));
}
vec3 bead(vec2 p, vec2 at, float r) {
    vec2 c = p - at;
    float away = length(c);
    return vec3(away - r, away > 1e-5 ? c / away : vec2(0.0, 1.0));
}
// Joins two shapes smoothly, as seseragi's Pool does. Where both edges face the same way nothing
// is added.
vec3 join(vec3 a, vec3 b, float reach) {
    vec3 near = a.x < b.x ? a : b, far = a.x < b.x ? b : a;
    reach *= clamp(1.0 - dot(near.yz, far.yz), 0.0, 1.0);
    float h = max(0.0, 1.0 - (far.x - near.x) / max(reach, 1e-3));
    return vec3(near.x - h * h * h * reach / 6.0, mix(near.yz, far.yz, 0.5 * h * h));
}

// A drop lying on a surface: the cap of a circle, `wide` to each side and `high`, its middle at x.
vec3 lens(vec2 p, float x, float foot, float wide, float high) {
    float r = (wide * wide + high * high) / (2.0 * high);
    vec3 d = bead(p, vec2(x, foot + high - r), r);
    return foot - p.y > d.x ? vec3(foot - p.y, 0.0, -1.0) : d;
}

// The middle of the cell a cursor is in. A bar and a block are as high as the font's
// line (the row can be higher: adjust-cell-height), an underline lies at its bottom.
vec2 middle(vec4 cursor, float line) {
    return cursor.xy + vec2(0.5 * cursor.z, cursor.w > 0.5 * line ? -0.5 * cursor.w : 0.45 * line);
}
float apart(vec4 a, vec4 b) {
    vec4 d = abs(sqrt(a) - sqrt(b));
    return max(max(d.r, d.g), max(d.b, d.a));
}
vec3 turned(vec3 c, float by) {
    const vec3 grey = vec3(0.57735027);
    return clamp(c * cos(by) + cross(grey, c) * sin(by) + grey * dot(grey, c) * (1.0 - cos(by)), 0.0, 1.0);
}

void mainImage(out vec4 colour, in vec2 at) {
    colour = texelFetch(iChannel0, ivec2(at), 0);

    float t = iTime - iTimeCursorChange;
    if (t >= LASTS || iFocus == 0 || iCursorVisible == 0) return;

    vec4 here = iCurrentCursor, there = iPreviousCursor;
    // Another height is another font or another kind of cursor: no move.
    if (there.z <= 0.0 || abs(here.w - there.w) > 0.5) return;

    // From here on lengths are in lines of text, and the cursor is at 0, 0.
    float line = here.w > 0.8 * here.z ? here.w : 2.3 * here.z;
    vec2 now = middle(here, line), way = (now - middle(there, line)) / line, p = (at - now) / line;
    float far = length(way);
    if (far < 0.25) return;

    bool level = abs(way.y) < 0.5, key = level && far < 0.7;
    // A move to near the start of a lower line is a new line or the next prompt, and one line up
    // or down is a step: oil appears at the new place. Nothing is drawn for other moves straight
    // up or down (a window that changes its height), to the first column (output, a progress bar
    // that begins again), or up to the first lines (a cleared screen).
    bool early = here.x < 4.0 * line, first = here.x < 1.2 * line, straight = abs(way.x) < 0.25;
    bool wells = !first && ((early && way.y < -0.5 && way.x < 0.0) || (straight && abs(way.y) < 1.35));
    if (!key && !wells && (straight || first || (early && way.y > 0.5 && here.y > iResolution.y - 3.5 * line))) return;

    // Nothing reaches further than this.
    vec2 low = min(vec2(0.0), -way), high = max(vec2(0.0), -way);
    if (key) low.x = min(low.x, -TAIL * far);
    if (any(lessThan(p, low - 1.1)) || any(greaterThan(p, high + 1.1))) return;

    vec2 off = p + way * clamp(-dot(p, way) / (far * far), key ? -TAIL : 0.0, key ? TAIL : 1.0);
    if (dot(off, off) > 1.3) return;

    float ahead = front(t), behind = rest_(t);
    float sunk = smoothstep(HOLD, LASTS, t);
    // The pool: round the cursor, behind it where that is thin and something was written.
    bool thin = here.z < 0.3 * line;
    vec2 size = vec2(max(0.36, 0.5 * here.z / line + 0.13), mix(0.47, 0.20, sunk)), home = vec2(0.0);
    float flat_ = smoothstep(0.0, 0.6, sunk);
    if (thin) home.x = key ? -0.5 * far : -0.12;
    float foot = -0.48;  // it lies on this
    home.y = foot + size.y;
    vec3 d;
    if (key) {
        d = pool(p, home - vec2(way.x * ahead, 0.0), size, 0.40);
        // The ribbon behind it. A shader knows only the last move, so the thickness is worked out
        // from how long ago the cursor was at each letter, at PACE seconds a letter. That makes
        // it continuous from one key to the next.
        float left_ = way.x > 0.0 ? TAIL - t / PACE : 0.0;
        if (left_ > 0.0) {
            float s = clamp(-p.x / far, min(0.5 + ahead, left_), left_), r = THICK * pow((left_ - s) / TAIL, 2.0) + 0.012;
            d = join(d, bead(p, vec2(-s * far, foot + r), r), 0.42);
        }
        if (way.x < 0.0) {
            float l = far * (0.1 + 1.7 * behind), s = clamp(p.x, 0.0, l), r = mix(0.26, 0.03, sqrt(s / l)) * (1.0 - sunk);
            d = join(d, bead(p, vec2(s, foot + r), r), 0.42);
        }
    }
    else if (wells) {
        float up = 1.0 - front(t - 0.04);
        d = lens(p, home.x, foot, (size.x + 0.16) * mix(0.4, 1.0, up) + 0.15 * sunk, max(mix(0.46, 0.12, sunk) * up, 0.02));
    }
    else {
        vec2 a = home - way * ahead, b = home - way * behind, w = b - a;
        float l = length(w);
        if (l > 11.0) { b = a + w * 11.0 / l; w = b - a; l = 11.0; }
        // Along a line it runs at the bottom, so that it does not look like a strikethrough.
        float drawn = clamp(l / 1.6, 0.0, 1.0), u = clamp(dot(p - a, w) / max(l * l, 1e-4), 0.0, 1.0);
        float r = mix(mix(0.40, 0.17, drawn), mix(0.40, 0.055, drawn), smoothstep(0.0, 0.35, u));
        float end = mix(0.15, 0.30, clamp(behind * 1.4, 0.0, 1.0));
        vec2 on = a + w * u;
        if (level) on.y = mix(on.y, foot + r, drawn);
        d = join(pool(p, a, size, 0.40), bead(p, on, r * (1.0 - sunk)), 0.42);
        d = join(d, bead(p, vec2(b.x, level ? mix(b.y, foot + end, drawn) : b.y), end), 0.42);
    }
    // Left alone, it sinks into a flat drop.
    if (!wells && flat_ > 0.0) d = mix(d, lens(p, home.x, foot, size.x + 0.12 + 0.2 * sunk, mix(0.8, 0.12, sunk)), flat_);
    // Keep it inside the window.
    vec2 in_ = min(at, iResolution.xy - at) - 1.0;
    d.x = max(d.x, -min(in_.x, in_.y) / line);

    float dot_ = 1.0 / line, cover = clamp(0.5 - d.x * line, 0.0, 1.0);
    if (!key) cover *= smoothstep(QUICK, 2.0 * QUICK, t);
    if (cover <= 0.0) return;

    // The background colour, read beside the cursor at the very top and bottom of the line, where
    // there are no letters: first after the cursor, then before it. If top and bottom differ on
    // both sides, the background is unknown and nothing is drawn.
    vec4 ground, below;
    for (int k = 0; k < 2; k++) {
        float x = k == 0 ? here.x + here.z + 1.0 : here.x - 2.0, aside = k == 0 ? 0.2 * line : -0.2 * line;
        ground = texelFetch(iChannel0, ivec2(x, now.y + 0.5 * line - 1.0), 0);
        below = texelFetch(iChannel0, ivec2(x + aside, now.y - 0.5 * line + 1.0), 0);
        if (apart(ground, below) <= 0.004) break;
    }
    if (ground.a <= 0.0 || apart(ground, below) > 0.004) return;

    // How much of this pixel is text: its difference from the background, relative to the largest
    // difference among its neighbours.
    float ink = apart(colour, ground), most = 0.0;
    ivec2 i = ivec2(at);
    for (int k = 0; k < 4; k++)
        most = max(most, apart(texelFetch(iChannel0, i + (k < 2 ? ivec2(1 - 2 * k, 0) : ivec2(0, 5 - 2 * k)), 0), ground));
    if (ink > 0.004) cover *= 1.0 - min(ink / max(most, 0.12), 1.0);
    if (cover <= 0.0) return;
    // And how much text is around it, within 0.2 lines; nearer pixels count more.
    float close = most > 0.2 ? 0.16 : 0.0;
    for (int k = 0; k < 20; k++) {
        float u = (float(k) + 0.5) / 20.0, a = 2.399963 * float(k);
        close += 0.2 * (1.0 - u) * min(apart(texelFetch(iChannel0, ivec2(at + 0.2 * line * sqrt(u) * vec2(cos(a), sin(a))), 0), ground), 0.5);
    }

    // The picture is linear with premultiplied alpha; the palette is neither.
    // Mixing square roots tints dark and light backgrounds equally.
    vec3 bare = sqrt(ground.rgb / ground.a);
    bool day = dot(bare, vec3(0.3, 0.6, 0.1)) > 0.5;
    float deep = clamp(-d.x / 0.34, 0.0, 1.0);
    deep = sqrt(deep * (2.0 - deep));
    // Vary the hue with the thickness, like a film of oil, but only as far as the accent's
    // neighbours, and hardly at all for yellow, which would turn green.
    vec3 own = iPalette[13];
    float film = FILM * (1.0 - 0.85 * smoothstep(0.0, 0.22, min(own.r, own.g) - own.b));
    vec3 dye = turned(own, film * sin(5.0 * deep + 1.7 * p.x + 0.8 * p.y));
    // Light from above and a little from the left: a sheen along the edge, brightest there,
    // and what went through gathers at the far side.
    float lit = dot(d.yz, vec2(-0.447, 0.894)), wide = max(0.034, 0.8 * dot_);
    float edge = (d.x + 1.2 * wide) / wide, sheen = exp(-edge * edge);
    // No sheen or shine near a letter, so that it stays readable.
    float calm = 1.0 - 0.95 * smoothstep(0.0, 0.16, close);
    sheen *= calm;
    float shine = (d.x + 0.12) / max(0.045, dot_);
    shine = exp(-shine * shine) * smoothstep(0.55, 1.0, lit) * calm;
    float s = STRENGTH * (1.0 - sunk);
    vec3 oil;
    if (day) {
        oil = mix(bare, dye, s * (0.19 + 0.21 * deep));
        oil = mix(oil, dye * 0.9, s * sheen * (0.50 - 0.25 * lit));
        oil = mix(oil, vec3(1.0), s * 0.9 * shine);
    }
    else {
        // Mix so that gold over a blue background becomes amber, not grey.
        vec3 rich = dye * pow(dye / max(max(dye.r, dye.g), max(dye.b, 0.01)), vec3(0.8 + 0.8 * deep));
        oil = mix(bare, rich, s * (0.32 + 0.14 * deep + 0.34 * (1.0 - deep) * smoothstep(0.4, -1.0, lit)));
        oil = mix(oil, dye * 0.85 + 0.15, s * sheen * (0.30 + 0.60 * smoothstep(-0.2, 1.0, lit)));
        oil = mix(oil, dye * 0.4 + 0.6, s * 0.45 * shine);
    }
    oil = clamp(oil, 0.0, 1.0);
    colour.rgb = clamp(colour.rgb + (oil * oil - bare * bare) * ground.a * cover, 0.0, colour.a);
}
