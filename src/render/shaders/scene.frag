#version 450
// What `rasteriser::Triangle` does to a pixel, before the blending.
layout(location = 0) noperspective in vec4 colour;
layout(location = 1) noperspective in float fog;
layout(location = 2) in vec2 uv;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D picture;
// What the game paints into a texture with a big picture (`rc2k_core::gfx::paint_layer`): colours,
// and how much of each of its texels is painted over, both at the game's own copy's size.
layout(set = 2, binding = 1) uniform sampler2D paint_colour;
layout(set = 2, binding = 2) uniform sampler2D paint_cover;
layout(set = 3, binding = 0) uniform Pixel {
    vec4 fog_colour;
    float alpha_reference;
    int alpha_function; // Direct3D's comparison; 0: no alpha test
    int mixing;         // state 0x15
    int flags;          // 1 textured, 2 the texture has alpha, 4 fog, 0x10 painted over (layers bound),
                        // 0x20 the paint is a tint, drawn as specks; the diagnostic cuts from bit 8
};
// `gpu_cut`'s shader cuts, one flag bit each (all clear: the shader as it always was).
bool cut(int n) { return (flags & (0x100 << n)) != 0; }
// A number in [0, 1) from a cell of the big picture: the same cell always the same number.
float cell_noise(ivec2 cell) {
    uvec2 c = uvec2(cell);
    uint h = c.x * 0x9E3779B1u ^ (c.y + 0x7F4A7C15u) * 0x85EBCA77u;
    h ^= h >> 15; h *= 0x2C1B3C6Du; h ^= h >> 12; h *= 0x297A2D39u; h ^= h >> 15;
    return float(h >> 8) * (1.0 / 16777216.0);
}
// The texel with what the game painted over it. A tint covers part of each of the game's texels,
// as specks one big-picture texel each (their number follows the picture's size); seen from far,
// where a pixel is more than a texel of the big picture, it is the mean of them.
vec4 painted_over(vec4 texel, vec2 coord, vec2 slope_x, vec2 slope_y) {
    if ((flags & 0x20) == 0) {
        float cover = texture(paint_cover, coord).r;
        return mix(texel, texture(paint_colour, coord), cover);
    }
    ivec2 own = textureSize(paint_cover, 0);
    ivec2 big = textureSize(picture, 0);
    vec2 inside = coord - floor(coord);
    ivec2 at = min(ivec2(inside * vec2(own)), own - 1);
    float cover = texelFetch(paint_cover, at, 0).r;
    if (cover <= 0.0) return texel;
    vec3 speck = texelFetch(paint_colour, at, 0).rgb;
    float footprint = max(length(slope_x * vec2(big)), length(slope_y * vec2(big)));
    float here = cell_noise(min(ivec2(inside * vec2(big)), big - 1)) < cover ? 1.0 : 0.0;
    float share = mix(here, cover, smoothstep(0.7, 1.4, footprint));
    return vec4(mix(texel.rgb, speck, share), texel.a);
}
bool passes(float value) {
    switch (alpha_function) {
    case 1: return false;
    case 2: return value < alpha_reference;
    case 3: return value == alpha_reference;
    case 4: return value <= alpha_reference;
    case 5: return value > alpha_reference;
    case 6: return value != alpha_reference;
    case 7: return value >= alpha_reference;
    default: return true;
    }
}
void main() {
    vec2 slope_x = dFdx(uv);
    vec2 slope_y = dFdy(uv);
    vec4 out_colour = colour;
    if (cut(5)) { // flat
        result = out_colour;
        return;
    }
    if ((flags & 1) != 0) {
        vec4 texel = cut(2) ? vec4(0.5) : texture(picture, cut(3) ? vec2(0.5) : uv); // tex, texhot
        if ((flags & 0x10) != 0) texel = painted_over(texel, uv, slope_x, slope_y);
        if (mixing == 1 || mixing == 7) out_colour = texel;
        else if (mixing == 4) out_colour = texel * colour;
        else out_colour = vec4(texel.rgb * colour.rgb, (flags & 2) != 0 ? texel.a : colour.a);
    }
    if (alpha_function != 0 && !cut(1) && !passes(out_colour.a)) discard;
    if ((flags & 4) != 0 && !cut(0)) { // fog
        float kept = clamp(fog, 0.0, 1.0);
        out_colour.rgb = out_colour.rgb * kept + fog_colour.rgb * (1.0 - kept);
    }
    result = out_colour;
}
