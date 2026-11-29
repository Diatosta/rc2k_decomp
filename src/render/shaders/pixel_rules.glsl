// The scene pixel's arithmetic, shared by `scene.frag` (the PC and Mac GPUs) and the handheld's
// GL ES scene shader: what a pixel's alpha test, texel mixing and fog do. The numbers are named
// by `pixel_names.glsl` (the GL ES program gets the same `#define`s from the batches).

// Whether the alpha test `function` (Direct3D's comparison, `ALPHA_*`) keeps a pixel of alpha
// `value`; a function that is none of them keeps it.
bool alpha_passes(int function, float reference, float value) {
    if (function == ALPHA_NEVER) return false;
    if (function == ALPHA_LESS) return value < reference;
    if (function == ALPHA_EQUAL) return value == reference;
    if (function == ALPHA_LESS_OR_EQUAL) return value <= reference;
    if (function == ALPHA_GREATER) return value > reference;
    if (function == ALPHA_NOT_EQUAL) return value != reference;
    if (function == ALPHA_GREATER_OR_EQUAL) return value >= reference;
    return true;
}

// The pixel made of the vertex colour and the texel, by the pass's `mixing`; the alpha of a
// modulated pixel is the texel's only when the texture has one (`FLAG_TEXTURE_HAS_ALPHA`).
vec4 mixed(vec4 colour, vec4 texel, int mixing, int flags) {
    if (mixing == MIXING_TEXEL) return texel;
    if (mixing == MIXING_PRODUCT) return texel * colour;
    return vec4(texel.rgb * colour.rgb, (flags & FLAG_TEXTURE_HAS_ALPHA) != 0 ? texel.a : colour.a);
}

// The pixel toward the fog's colour by how much of it the fog keeps; the alpha stays.
vec4 fogged(vec4 colour, float fog, vec4 fog_colour, int flags) {
    if ((flags & FLAG_FOG) == 0) return colour;
    float kept = clamp(fog, 0.0, 1.0);
    return vec4(colour.rgb * kept + fog_colour.rgb * (1.0 - kept), colour.a);
}
