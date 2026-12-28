#version 100
//_DEFINES_
#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif
// What is behind glass: a blurred picture with its colours changed, cut to a rounded box.
// GLES 2. With `mediump` alone the grain is coarser.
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
// see content.frag
uniform vec2 origin;
uniform vec2 across;
uniform vec2 down;
uniform vec4 box;
uniform float radius;
// brightness, contrast, saturation and grain
uniform vec4 look;

float inside(vec2 at) {
    vec2 half_size = box.zw * 0.5;
    vec2 q = abs(at - box.xy - half_size) - half_size + radius;
    float d = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - radius;
    return clamp(0.5 - d, 0.0, 1.0);
}

// Any number from 0 to 1 for each pixel. No sine of large numbers: each card has its own.
float grain(vec2 at) {
    vec2 q = fract(floor(at) * vec2(0.1031, 0.1137));
    q += dot(q, q.yx + 27.19);
    return fract((q.x + q.y) * (q.x * 1.37 + 0.71));
}

void main() {
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color.a = 1.0;
#endif
    vec2 at = origin + v_coords.x * across + v_coords.y * down;
    color.rgb = mix(vec3(dot(color.rgb, vec3(0.2126, 0.7152, 0.0722))), color.rgb, look.z);
    color.rgb = ((color.rgb - 0.5) * look.y + 0.5) * look.x;
    // Half a step of the screen's colours at least, or soft slopes would show as stripes.
    color.rgb += (grain(at) - 0.5) * max(look.w, 1.0 / 255.0);
    color.rgb = clamp(color.rgb, 0.0, 1.0);
    gl_FragColor = color * alpha * inside(at);
}
