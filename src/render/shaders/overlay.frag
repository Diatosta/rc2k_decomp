#version 450
#extension GL_GOOGLE_include_directive : require
// The game's 2D layer over the 3D: every pixel the game has not written still holds the mark
// (`gpu::UNWRITTEN`), and shows what is under it.
#include "overlay_rules.glsl"
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D canvas;
void main() {
    vec4 pixel = texelFetch(canvas, ivec2(gl_FragCoord.xy), 0);
    result = vec4(pixel.rgb, overlay_alpha(pixel));
}
