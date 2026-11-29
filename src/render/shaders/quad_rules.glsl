// The 2D atlas' texel of a rectangle's pixel, shared by `quad.frag` and the handheld's GL ES
// program, which first define `atlas_texel(ivec2)` and `palette_texel(ivec2)` (the atlas' and
// the palettes' texels, red first). A gap (alpha 0) draws nothing; a palette glyph's texel holds
// an index in red, looked up in the palette's row; a direct colour is the texel; a solid
// rectangle has x of at most -2 in its palette, which holds its colour: minus (2 + red * 256 +
// green) in x and blue in y. Opaque, as the canvas' pixels are put over the 3D. The values reach
// 2048: the arithmetic needs full precision.
vec4 quad_pixel(vec2 texel, vec2 palette) {
    if (palette.x <= -2.0) {
        int packed_colour = int(-palette.x) - 2;
        return vec4(float(packed_colour >> 8) / 255.0, float(packed_colour & 255) / 255.0,
                    palette.y / 255.0, 1.0);
    }
    vec4 value = atlas_texel(ivec2(floor(texel)));
    if (value.a < 0.5) discard;
    if (palette.x >= 0.0) {
        int index = int(value.r * 255.0 + 0.5);
        value = palette_texel(ivec2(int(palette.x) + index, int(palette.y)));
    }
    return vec4(value.rgb, 1.0);
}
