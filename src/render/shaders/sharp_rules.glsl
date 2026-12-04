// The place in a picture of `small` pixels (the first pixel's middle at 0.5) that the screen pixel
// `at` of `full` pixels reads when the picture is enlarged with sharp scaling: a pixel keeps its
// colour over the middle of its width and blends towards its neighbour only across its edge, in
// the width of one screen pixel. `rc2k_core::gfx::sharp_scaling::sharp_position` is the same
// arithmetic, which the software renderer takes its pixels from. Shared by `sharp.frag` and the GL
// program (`src/render/gles/sources.rs`).
vec2 sharp_position(vec2 at, vec2 full, vec2 small) {
    vec2 scale = full / small;
    vec2 place = (at + 0.5) / scale;
    vec2 whole = floor(place);
    vec2 blend_start = 0.5 - 0.5 / scale;
    vec2 from_middle = place - whole - 0.5;
    vec2 moved = from_middle - clamp(from_middle, -blend_start, blend_start);
    return clamp(whole + 0.5 + moved * scale, vec2(0.5), small - 0.5);
}
