#version 450
#extension GL_GOOGLE_include_directive : require
#include "sharp_rules.glsl"
// A 3D drawn smaller than the screen enlarged over it with sharp scaling: the screen pixel at the
// fragment reads the small picture (drawn in the corner of its texture) at `sharp_position`,
// through a linear sampler. The picture's sizes are floats in the uniform: the screen's width and
// height, then the drawn picture's.
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D small_picture;
layout(set = 3, binding = 0) uniform Sizes {
    vec4 sizes; // the screen's width and height, the small picture's
};
void main() {
    vec2 place = sharp_position(floor(gl_FragCoord.xy), sizes.xy, sizes.zw);
    result = texture(small_picture, place / vec2(textureSize(small_picture, 0)));
}
