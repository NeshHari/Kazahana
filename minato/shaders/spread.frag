#version 100
// GLES 2. A picture half the size of a wide screen has more places than `mediump` can tell
// apart; where that is all there is, the blur is a little uneven.
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D tex;
varying vec2 v_coords;
// The two halves of a dual Kawase blur: `up` 0 halves the picture, 1 doubles it.
uniform vec2 texel;
uniform vec2 most;
uniform float reach;
uniform float up;

vec4 take(vec2 by) {
    // Stays inside: what is beyond the edge of the screen is like the edge.
    return texture2D(tex, clamp(v_coords + by * texel * reach, texel * 0.5, most));
}

void main() {
    vec4 sum;
    if (up < 0.5) {
        sum = take(vec2(0.0)) * 4.0;
        sum += take(vec2(-0.5, -0.5)) + take(vec2(0.5, -0.5)) + take(vec2(-0.5, 0.5)) + take(vec2(0.5, 0.5));
        sum /= 8.0;
    } else {
        sum = take(vec2(-1.0, 0.0)) + take(vec2(1.0, 0.0)) + take(vec2(0.0, -1.0)) + take(vec2(0.0, 1.0));
        sum += 2.0 * (take(vec2(-0.5, -0.5)) + take(vec2(0.5, -0.5)) + take(vec2(-0.5, 0.5)) + take(vec2(0.5, 0.5)));
        sum /= 12.0;
    }
    gl_FragColor = sum;
}
