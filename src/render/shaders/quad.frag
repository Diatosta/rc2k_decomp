#version 450
#extension GL_GOOGLE_include_directive : require
// The 2D atlas' texel of the rectangle's pixel: a gap (alpha 0) draws nothing; a palette glyph's
// texel holds an index in red, looked up in the palette's row of the same atlas; a direct
// colour is the texel; a solid rectangle has x of at most -2 in its palette, which holds its colour:
// minus (2 + red * 256 + green) in x and blue in y. Opaque, as the canvas' pixels are put over the 3D.
layout(location = 0) in vec2 texel;
layout(location = 1) flat in vec2 palette;
layout(location = 0) out vec4 result;
layout(set = 2, binding = 0) uniform sampler2D atlas;
// The palettes are rows of the atlas itself.
vec4 atlas_texel(ivec2 at) { return texelFetch(atlas, at, 0); }
vec4 palette_texel(ivec2 at) { return texelFetch(atlas, at, 0); }
#include "quad_rules.glsl"
void main() {
    result = quad_pixel(texel, palette);
}
