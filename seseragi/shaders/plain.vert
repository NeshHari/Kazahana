#version 440
// The corners of a picture as they are, for every effect that has no other wish. Qt has the same built in, but where it gets
// OpenGL ES, as from NVIDIA's driver, its own is written in an older version than our fragment shaders, and the two need not fit.
layout(location = 0) in vec4 qt_Vertex;
layout(location = 1) in vec2 qt_MultiTexCoord0;
layout(location = 0) out vec2 qt_TexCoord0;
// The first two of every effect's numbers. The names are its own: a block of another shape must not have the same.
layout(std140, binding = 0) uniform plainly {
	mat4 qt_Matrix;
	float qt_Opacity;
} plain;
void main() {
	qt_TexCoord0 = qt_MultiTexCoord0;
	gl_Position = plain.qt_Matrix * qt_Vertex;
}
