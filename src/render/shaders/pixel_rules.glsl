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

// Where a coordinate lands when a picture repeats in a place of its own (`window`: the least u and
// v, then the first u and v past the place) instead of the whole page: wrapped into the place, and
// held half a texel inside it so that the filter never reads the picture next to it. The third
// word's sign marks the mirrored repeat along u, the fourth's along v (each copy flipped against
// its neighbour on that axis; the words are above the least coordinate, so a sign is free there).
// A window with nothing in it leaves the coordinate as it is.
bool window_is_set(highp vec4 window) {
    return abs(window.z) > window.x && abs(window.w) > window.y;
}
highp vec2 wrapped_in_window(highp vec2 at, highp vec4 window, highp vec2 texels) {
    if (!window_is_set(window)) return at;
    highp vec2 past = abs(window.zw);
    highp vec2 size = past - window.xy;
    highp vec2 from = at - window.xy;
    highp vec2 plain = from - size * floor(from / size);
    highp vec2 turned = from - 2.0 * size * floor(from / (2.0 * size));
    turned = mix(turned, 2.0 * size - turned, greaterThan(turned, size));
    bvec2 mirrored = lessThan(window.zw, vec2(0.0));
    highp vec2 along = mix(plain, turned, mirrored);
    highp vec2 margin = min(vec2(0.5) / texels, size * 0.5);
    return clamp(window.xy + along, window.xy + margin, past - margin);
}
