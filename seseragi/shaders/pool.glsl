// What Pool tells its two shaders, by the names of its properties. MORE: eleven boxes
// and not six (pool-more.*.qsb, see build.sh); a Pool of six pays nothing for them.
layout(std140, binding = 0) uniform buf {
	mat4 qt_Matrix;
	float qt_Opacity;
	float toned;
	vec2 area;
	vec4 a;
	vec4 b;
	vec4 c;
	vec4 d;
	vec4 e;
	vec4 f;
	float radiusA;
	float radiusB;
	float radiusC;
	float radiusD;
	float radiusE;
	float radiusF;
	float reachB;
	float reachC;
	float reachD;
	float reachE;
	float reachF;
	float volume;
	float shadeSize;
	float shadeDrop;
	vec4 color;
	vec4 toneB;
	vec4 toneC;
	vec4 toneD;
	vec4 toneE;
	vec4 toneF;
	vec4 edge;
	vec4 shade;
#ifdef MORE
	mat4 four;       // four boxes, a column each, and the fifth
	vec4 last;
	float moreRadius;
	float moreReach;
#endif
} u;
