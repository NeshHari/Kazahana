#version 100
// One picture over the next. `part` is how much of the one it reads that is: not always
// all of it, as half of an odd number of pixels is not a whole one.
attribute vec2 corner;
uniform vec2 part;
varying vec2 v_coords;

void main() {
    v_coords = corner * part;
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
