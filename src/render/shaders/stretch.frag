#version 450
#extension GL_GOOGLE_include_directive : require
#include "stretch_rules.glsl"
// The frame stretched to a smaller picture, each pixel the frame's pixel at its place scaled
// down in whole numbers (`x * frame width / picture width`: what the CPU's copy of the screen
// into a texture takes), so that the two pictures are the same pixels. The alpha is full, as that
// copy makes it.
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D frame;
layout(set = 3, binding = 0) uniform Picture {
    ivec4 size; // the picture's width and height
};
void main() {
    ivec2 at = ivec2(gl_FragCoord.xy);
    ivec2 from = textureSize(frame, 0);
    result = vec4(texelFetch(frame, stretch_source(at, from, size.xy), 0).rgb, 1.0);
}
