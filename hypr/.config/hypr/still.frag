#version 300 es
// Hyprland shows the first frames of a new screen as its middle, twice as large. This draws the
// screen pixel for pixel, which undoes that (see monitor.added in hyprland.lua).
precision highp float;
uniform sampler2D tex;
layout(location = 0) out vec4 dot_;
void main() { dot_ = texelFetch(tex, ivec2(gl_FragCoord.xy), 0); }
