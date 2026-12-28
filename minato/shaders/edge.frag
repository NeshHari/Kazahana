#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
varying vec2 v_coords;
uniform vec2 size;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
// A border (soft 0) or a shadow (soft: how far it spreads): `outer` filled
// with the colour, which runs to `end` at its lower right, with `hole` left out. Both in pixels of this shape.
// GLES 2; the renderer puts the version and its defines before the first line.
uniform vec4 color;
uniform vec4 end;
uniform vec4 outer;
uniform float outer_radius;
uniform vec4 hole;
uniform float hole_radius;
uniform float soft;

float edge(vec2 at, vec4 box, float radius) {
    vec2 half_size = box.zw * 0.5;
    vec2 q = abs(at - box.xy - half_size) - half_size + radius;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - radius;
}

float grain(vec2 at) {
    vec2 q = fract(floor(at) * vec2(0.1031, 0.1137));
    q += dot(q, q.yx + 27.19);
    return fract((q.x + q.y) * (q.x * 1.37 + 0.71));
}

void main() {
    vec2 at = v_coords * size;
    float d = edge(at, outer, outer_radius);
    float fill;
    if (soft > 0.0) {
        // `max`, for a card that reckons both ways before it chooses
        float t = clamp(0.5 - d / max(2.0 * soft, 0.001), 0.0, 1.0);
        fill = t * t * (3.0 - 2.0 * t);
        // a slope this long has fewer steps than pixels
        fill = clamp(fill + (grain(at) - 0.5) / 255.0 * step(0.001, fill), 0.0, 1.0);
    } else {
        fill = clamp(0.5 - d, 0.0, 1.0);
    }
    fill *= 1.0 - clamp(0.5 - edge(at, hole, hole_radius), 0.0, 1.0);
    float along = clamp(dot(at - outer.xy, outer.zw) / max(dot(outer.zw, outer.zw), 1.0), 0.0, 1.0);
    gl_FragColor = mix(color, end, along) * fill * alpha;
}
