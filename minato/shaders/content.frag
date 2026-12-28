#version 100
//_DEFINES_
#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif
// GLES 2. Places on a screen need more than `mediump` promises: without `highp` corners are
// a little rough, and nothing worse.
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
varying vec2 v_coords;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
// What a window shows, cut to a rounded box. A place in the texture, times `across` and
// `down`, is one on the screen as seen from `origin`, whichever way the texture lies.
uniform vec2 origin;
uniform vec2 across;
uniform vec2 down;
uniform vec4 box;
uniform float radius;

float inside(vec2 at) {
    vec2 half_size = box.zw * 0.5;
    vec2 q = abs(at - box.xy - half_size) - half_size + radius;
    float d = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - radius;
    return clamp(0.5 - d, 0.0, 1.0);
}

void main() {
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color.a = 1.0;
#endif
    gl_FragColor = color * alpha * inside(origin + v_coords.x * across + v_coords.y * down);
}
