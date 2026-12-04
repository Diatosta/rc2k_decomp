#version 450
// The next smaller level of a picture: each texel the average of the four it covers in the level
// above (the last row and column counted twice when the level above is odd or one texel wide),
// rounded as `rc2k_core::gfx::texture_levels::lower_levels` does, so that the card's levels are the same bytes
// as the ones made from the game's pixels.
layout(location = 0) in vec2 uv;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D above;
void main() {
    ivec2 at = ivec2(gl_FragCoord.xy) * 2;
    ivec2 last = textureSize(above, 0) - 1;
    ivec2 far = min(at + 1, last);
    ivec4 sum = ivec4(round(texelFetch(above, at, 0) * 255.0))
        + ivec4(round(texelFetch(above, ivec2(far.x, at.y), 0) * 255.0))
        + ivec4(round(texelFetch(above, ivec2(at.x, far.y), 0) * 255.0))
        + ivec4(round(texelFetch(above, far, 0) * 255.0));
    result = vec4((sum + 2) >> 2) / 255.0;
}
