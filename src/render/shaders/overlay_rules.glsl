// The 2D layer's rule for a pixel of the canvas, shared by `overlay.frag` and the handheld's
// GL ES program: a pixel the game has not written still holds the mark (`gpu::UNWRITTEN`) and
// is not drawn; the alpha is full, except for a translucent white's (a button picture's edge:
// a top byte between 0 and 255).
float overlay_alpha(vec4 pixel) {
    uvec4 bytes = uvec4(pixel * 255.0 + 0.5);
    if (bytes == uvec4(0xFF, 0x00, 0xFF, 0xA5)) discard;
    return (bytes.a == 0u || bytes.a == 255u) ? 1.0 : pixel.a;
}
