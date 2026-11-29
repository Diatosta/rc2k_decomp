// The texel of the frame a pixel of the smaller picture takes: the pixel's place scaled down in
// whole numbers (`x * frame width / picture width`: what the CPU's copy of the screen into a
// texture takes), so that the two pictures are the same pixels. Shared by `stretch.frag` and
// the handheld's GL ES program.
ivec2 stretch_source(ivec2 at, ivec2 frame, ivec2 picture) {
    return ivec2(at.x * frame.x / picture.x, at.y * frame.y / picture.y);
}
