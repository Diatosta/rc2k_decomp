#version 450
#extension GL_GOOGLE_include_directive : require
#include "pixel_names.glsl"
#include "pixel_rules.glsl"
// What `rasteriser::Triangle` does to a pixel, before the blending.
layout(location = 0) noperspective in vec4 colour;
layout(location = 1) noperspective in float fog;
layout(location = 2) in vec2 uv;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D picture;
layout(set = 3, binding = 0) uniform Pixel {
    vec4 fog_colour;
    float alpha_reference;
    int alpha_function; // Direct3D's comparison (`ALPHA_*`); 0: no alpha test
    int mixing;         // `MIXING_*`
    int flags;          // `FLAG_*`; the diagnostic cuts from bit 8
};
// `gpu_cut`'s shader cuts, one flag bit each (all clear: the shader as it always was).
bool cut(int n) { return (flags & (0x100 << n)) != 0; }
void main() {
    vec4 out_colour = colour;
    if (cut(5)) { // flat
        result = out_colour;
        return;
    }
    if ((flags & FLAG_TEXTURED) != 0) {
        vec4 texel = cut(2) ? vec4(0.5) : texture(picture, cut(3) ? vec2(0.5) : uv); // tex, texhot
        out_colour = mixed(colour, texel, mixing, flags);
    }
    if (alpha_function != 0 && !cut(1) && !alpha_passes(alpha_function, alpha_reference, out_colour.a)) discard;
    if (!cut(0)) out_colour = fogged(out_colour, fog, fog_colour, flags); // fog
    result = out_colour;
}
