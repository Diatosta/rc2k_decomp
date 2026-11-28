#version 450
// A picture copied as it is, pixel for pixel, into a target of the same size (the colour a
// multisampled 3D pass starts from, `gpu::multisample`).
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D source;
void main() {
    result = texelFetch(source, ivec2(gl_FragCoord.xy), 0);
}
