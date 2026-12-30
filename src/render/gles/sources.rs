//! The GLSL ES sources of the OpenGL backend's programs.

use std::ffi::CStr;

/// A shader's text from literal parts, `include_str!`s among them, as the C string the driver
/// takes.
macro_rules! shader_text {
    ($($part:expr),+ $(,)?) => {
        match CStr::from_bytes_with_nul(concat!($($part,)+ "\0").as_bytes()) {
            Ok(text) => text,
            Err(_) => panic!("a shader's text holds a NUL"),
        }
    };
}

// The game's screen in clip space: as `scene.vert`, its depth put where the clip space's depths
// are (`DEPTH_FROM_ZERO`: from 0 to 1, else from -1 to 1; `depth::DepthForm`). There is no
// `noperspective` in ES 3.0: a value times W, interpolated with W and divided by it, comes out
// straight across the screen.
pub(super) const SCENE_VS: &CStr = c"#version 300 es
layout(location=0) in vec4 place; layout(location=1) in vec4 colour;
layout(location=2) in vec4 specular; layout(location=3) in vec2 uv;
layout(location=4) in vec4 colour2; layout(location=5) in vec4 specular2;
layout(location=6) in vec2 uv2; layout(location=7) in vec4 layers;
uniform vec2 size;
out highp vec4 v_colour; out highp float v_w;
#ifdef FIRST_TEXTURE
out highp vec2 v_uv; flat out lowp int v_unit; flat out highp float v_layer;
#endif
#ifdef FIRST_FOG
out highp float v_fog;
#endif
#ifdef SECOND
out highp vec4 v_colour2;
#ifdef SECOND_TEXTURE
out highp vec2 v_uv2; flat out lowp int v_unit2; flat out highp float v_layer2;
#endif
#ifdef SECOND_FOG
out highp float v_fog2;
#endif
#endif
void main() {
    float w = place.w > 0.0 ? 1.0 / place.w : 1.0;
    gl_Position = vec4(((place.x + 0.5) / size.x * 2.0 - 1.0) * w,
                       (1.0 - (place.y + 0.5) / size.y * 2.0) * w,
#ifdef DEPTH_FROM_ZERO
                       clamp(place.z, 0.0, 1.0) * w, w);
#else
                       (clamp(place.z, 0.0, 1.0) * 2.0 - 1.0) * w, w);
#endif
    v_colour = colour.bgra * w; v_w = w;
#ifdef FIRST_TEXTURE
    v_uv = uv; v_unit = int(layers.x); v_layer = layers.y;
#endif
#ifdef FIRST_FOG
    v_fog = specular.a * w;
#endif
#ifdef SECOND
    v_colour2 = colour2.bgra * w;
#ifdef SECOND_TEXTURE
    v_uv2 = uv2; v_unit2 = int(layers.z); v_layer2 = layers.w;
#endif
#ifdef SECOND_FOG
    v_fog2 = specular2.a * w;
#endif
#endif
}
";

/// A batch's pass; with `SECOND` in `flags`, a second pass blended over it by its alpha as the
/// target's blend would (`batches::Second`), the first's colour first held in bytes as the
/// target holds it.
///
/// The `#define`s put before it name its numbers (`ALPHA_*`, `MIXING_*`, `FLAG_*`, from the
/// same values the batches carry) and choose the kind of batch it is made for
/// (`ShaderKind::defines`): each pass's function, mixing and flags are constants, so nothing of
/// them is decided per pixel, and the passes and vertex values the kind does not have
/// (`FIRST_TEXTURE`, `FIRST_FOG`, `SECOND`, `SECOND_TEXTURE`, `SECOND_FOG`) are left out of both
/// shaders.
pub(super) const SCENE_FS: &CStr = shader_text!(
    "#version 300 es
#ifdef FETCH_FIRST
#extension GL_ARM_shader_framebuffer_fetch : require
#extension GL_ARM_shader_framebuffer_fetch_depth_stencil : require
#endif
precision mediump float;
in highp vec4 v_colour; in highp float v_w;
#ifdef FIRST_TEXTURE
in highp vec2 v_uv; flat in lowp int v_unit; flat in highp float v_layer;
#endif
#ifdef FIRST_FOG
in highp float v_fog;
#endif
#ifdef SECOND
in highp vec4 v_colour2;
#ifdef SECOND_TEXTURE
in highp vec2 v_uv2; flat in lowp int v_unit2; flat in highp float v_layer2;
#endif
#ifdef SECOND_FOG
in highp float v_fog2;
#endif
#endif
out vec4 result;
// The textures are layers of arrays (`TextureArray`), two bound for each pass: the vertex
// says which and which layer. A sampler without smaller levels reads the one level, so the
// level of detail `texture` works out changes nothing for it; the mipmapping sampler reads the
// smaller ones.
precision lowp sampler2DArray;
uniform sampler2DArray picture_a; uniform sampler2DArray picture_b;
uniform vec4 fog_colour; uniform float alpha_reference;
// The place of the page the first pass's picture repeats in (0: the whole page).
uniform highp vec4 window;
const int alpha_function = ALPHA_FUNCTION; const int mixing = MIXING; const int flags = FLAGS;
#ifdef SECOND
uniform sampler2DArray picture2_a; uniform sampler2DArray picture2_b;
uniform vec4 fog_colour2; uniform float alpha_reference2;
uniform highp vec4 window2;
const int alpha_function2 = ALPHA_FUNCTION2; const int mixing2 = MIXING2; const int flags2 = FLAGS2;
#endif
#ifdef FIRST_TEXTURE
// What the game paints into a texture with a big picture, over the first pass's picture:
// `paint` 1 as painted, 2 a tint (mud) drawn as specks one texel of the big picture each,
// `rc2k_core::gfx::paint_layer`. Both textures are the game's own copy's size.
uniform int paint;
uniform sampler2D paint_colour; uniform sampler2D paint_cover;
highp float cell_noise(ivec2 cell) {
    uvec2 c = uvec2(cell);
    uint h = c.x * 0x9E3779B1u ^ (c.y + 0x7F4A7C15u) * 0x85EBCA77u;
    h ^= h >> 15; h *= 0x2C1B3C6Du; h ^= h >> 12; h *= 0x297A2D39u; h ^= h >> 15;
    return float(h >> 8) * (1.0 / 16777216.0);
}
vec4 painted_over(vec4 texel, highp vec2 coord, highp vec2 slope_x, highp vec2 slope_y) {
    if (paint == 1) {
        return mix(texel, texture(paint_colour, coord).bgra, texture(paint_cover, coord).r);
    }
    ivec2 own = textureSize(paint_cover, 0);
    ivec2 big = textureSize(picture_a, 0).xy;
    highp vec2 inside = coord - floor(coord);
    ivec2 at = min(ivec2(inside * vec2(own)), own - 1);
    float cover = texelFetch(paint_cover, at, 0).r;
    if (cover <= 0.0) return texel;
    vec3 speck = texelFetch(paint_colour, at, 0).bgr;
    float footprint = max(length(slope_x * vec2(big)), length(slope_y * vec2(big)));
    float here = cell_noise(min(ivec2(inside * vec2(big)), big - 1)) < cover ? 1.0 : 0.0;
    float share = mix(here, cover, smoothstep(0.7, 1.4, footprint));
    return vec4(mix(texel.rgb, speck, share), texel.a);
}
#endif
vec4 fetch(sampler2DArray a, sampler2DArray b, int unit, highp vec3 at) {
#ifdef CUT_TEX
    return vec4(0.5);
#endif
#ifdef CUT_TEXHOT
    at = vec3(0.5, 0.5, at.z);
#endif
    return unit == 0 ? texture(a, at) : texture(b, at);
}
",
    include_str!("../shaders/pixel_rules.glsl"),
    "
// A texel read in the place of the page the picture repeats in, when the pass has one (`win`: the
// draw's own, so every pixel takes the same branch); the slopes are those of the face's own
// coordinate, which has no seam where the place repeats.
vec4 fetch_in(sampler2DArray a, sampler2DArray b, int unit, highp vec3 at, highp vec4 win) {
    if (window_is_set(win)) {
        highp vec2 slope_x = dFdx(at.xy);
        highp vec2 slope_y = dFdy(at.xy);
        highp vec2 texels = vec2(unit == 0 ? textureSize(a, 0).xy : textureSize(b, 0).xy);
        highp vec3 inside = vec3(wrapped_in_window(at.xy, win, texels), at.z);
        return unit == 0 ? textureGrad(a, inside, slope_x, slope_y)
                         : textureGrad(b, inside, slope_x, slope_y);
    }
    return fetch(a, b, unit, at);
}
// The alpha test and the fog, left out by the shader cuts.
bool passes(int function, float reference, float value) {
#ifdef CUT_ALPHA
    return true;
#else
    return alpha_passes(function, reference, value);
#endif
}
vec4 fog_applied(vec4 c, float fog, vec4 fog_colour, int flags) {
#ifdef CUT_FOG
    return c;
#else
    return fogged(c, fog, fog_colour, flags);
#endif
}
#ifdef CUT_SECOND
#define SECOND_PASS false
#else
#define SECOND_PASS ((flags & FLAG_SECOND) != 0)
#endif
// `source` blended onto `under` by its alpha (the target's alpha takes the same factors), or,
// with `adds`, added by it.
vec4 blended(vec4 source, vec4 under, bool adds) {
    return adds
        ? vec4(source.rgb * source.a + under.rgb, source.a * source.a + under.a)
        : vec4(source.rgb * source.a + under.rgb * (1.0 - source.a),
               source.a * source.a + under.a * (1.0 - source.a));
}
void main() {
    vec4 colour = v_colour / v_w;
    vec4 c = colour;
#ifdef CUT_FLAT
    result = c;
    return;
#endif
#ifdef FIRST_TEXTURE
    // uploaded as they are: blue first
    if ((flags & FLAG_TEXTURED) != 0) {
        vec4 texel = fetch_in(picture_a, picture_b, v_unit, vec3(v_uv, v_layer), window).bgra;
        if (paint != 0 && v_unit == 0) texel = painted_over(texel, v_uv, dFdx(v_uv), dFdy(v_uv));
        c = mixed(colour, texel, mixing, flags);
    }
#endif
#ifdef FETCH_FIRST
    // The first pass has an alpha of its own: its test fails for some pixels, which keep what the
    // target holds, and the pass is blended onto that here, the target being read.
    vec4 behind = gl_LastFragColorARM;
    bool first_kept = true;
#ifndef NO_DISCARD
    first_kept = alpha_function == 0 || passes(alpha_function, alpha_reference, c.a);
#endif
    // The draw writes depth for the first pass, but a pixel whose test failed leaves the depth as
    // it was, and the second pass over it is tested against that depth and writes none: the
    // depth test is the batch's nearer-or-equal, and nearer is greater.
    gl_FragDepth = gl_FragCoord.z;
    if (!first_kept) {
        highp float depth_behind = gl_LastFragDepthARM;
        if (gl_FragCoord.z < depth_behind) discard;
        gl_FragDepth = depth_behind;
    }
#else
#ifndef NO_DISCARD
    // Left out of the program for batches whose test cannot fail (`Batch::discard_free`): a
    // shader with a `discard` cannot have its hidden pixels rejected before it runs.
    if (alpha_function != 0 && !passes(alpha_function, alpha_reference, c.a)) discard;
#endif
#endif
#ifdef FIRST_FOG
    c = fog_applied(c, v_fog / v_w, fog_colour, flags);
#endif
#ifdef SECOND
    if (SECOND_PASS) {
#ifdef FETCH_FIRST
        // What the target holds once the first pass is drawn, in bytes as the target holds it.
        vec4 under = behind;
        if (first_kept) {
#ifdef FIRST_BLEND_BY_ALPHA
            c = blended(c, behind, false);
#endif
            under = floor(c * 255.0 + 0.5) / 255.0;
        }
#else
        vec4 under = floor(c * 255.0 + 0.5) / 255.0;
#endif
        vec4 colour2 = v_colour2 / v_w;
        vec4 d = colour2;
#ifdef SECOND_TEXTURE
        if ((flags2 & FLAG_TEXTURED) != 0) {
            vec4 texel = fetch_in(picture2_a, picture2_b, v_unit2, vec3(v_uv2, v_layer2), window2).bgra;
            d = mixed(colour2, texel, mixing2, flags2);
        }
#endif
        if (alpha_function2 == 0 || passes(alpha_function2, alpha_reference2, d.a)) {
#ifdef SECOND_FOG
            d = fog_applied(d, v_fog2 / v_w, fog_colour2, flags2);
#endif
#ifdef SECOND_ADDS
            c = blended(d, under, true);
#else
            c = blended(d, under, false);
#endif
        } else {
#ifdef FETCH_FIRST
            // Neither pass draws here: the pixel and its depth stay as they are.
            if (!first_kept) discard;
#endif
            c = under;
        }
    }
#endif
    result = c;
}
"
);

/// A picture over a rectangle of the target: `flip` for what the GL's own origin has upside
/// down (the frame buffer object's).
pub(super) const QUAD_VS: &CStr = c"#version 300 es
uniform float flip;
out vec2 v_uv;
void main() {
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_uv = vec2(corner.x, flip > 0.5 ? 1.0 - corner.y : corner.y);
    gl_Position = vec4(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}
";

/// A picture of the frame's shape in a window of another: `fit` is the picture's place as the
/// window's fractions (left, top, width, height).
pub(super) const FIT_VS: &CStr = c"#version 300 es
uniform float flip;
uniform vec4 fit;
out vec2 v_uv;
out vec2 v_win;
void main() {
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    v_win = corner;
    vec2 uv = (corner - fit.xy) / fit.zw;
    v_uv = vec2(uv.x, flip > 0.5 ? 1.0 - uv.y : uv.y);
    gl_Position = vec4(corner.x * 2.0 - 1.0, 1.0 - corner.y * 2.0, 0.0, 1.0);
}
";

/// The canvas's written pixels only.
pub(super) const OVERLAY_FS: &CStr = shader_text!(
    "#version 300 es
precision mediump float;
in vec2 v_uv; out vec4 result; uniform sampler2D canvas;
",
    include_str!("../shaders/overlay_rules.glsl"),
    "void main() {
    vec4 pixel = texture(canvas, v_uv); // blue first
    result = vec4(pixel.bgr, overlay_alpha(pixel));
}
"
);

/// The window beside a picture of the frame's shape (`v_uv` outside the texture): black (`bars`,
/// or no wash yet) or the menu's wash. The program declares `bars`, `has_wash`, `wash` and `v_win`
/// first.
macro_rules! beside_picture {
    () => {
        "vec4 beside_picture() {
    return (bars > 0.5 || has_wash < 0.5)
        ? vec4(0.0, 0.0, 0.0, 1.0) : vec4(texture(wash, v_win).bgr, 1.0);
}
"
    };
}

/// The program showing a picture of the frame's bytes, in the order of colours `$swizzle` names,
/// beside it as `beside_picture!`.
macro_rules! picture_fs {
    ($swizzle:literal) => {
        shader_text!(
            "#version 300 es
precision mediump float;
in vec2 v_uv; in vec2 v_win; out vec4 result;
uniform sampler2D canvas; uniform sampler2D wash; uniform float bars; uniform float has_wash;
",
            beside_picture!(),
            "void main() {
    if (v_uv != clamp(v_uv, 0.0, 1.0)) {
        result = beside_picture();
        return;
    }
    vec2 half_texel = 0.5 / vec2(textureSize(canvas, 0));
    result = vec4(texture(canvas, clamp(v_uv, half_texel, 1.0 - half_texel)).",
            $swizzle,
            ", 1.0);
}
"
        )
    };
}

/// A whole picture of the game's bytes (blue first).
///
/// Beside the picture the window shows black (`bars`, or no wash yet) or the menu's wash: its
/// background picture blurred and darkened, over the whole window (`v_win`).
pub(super) const CANVAS_FS: &CStr = picture_fs!("bgr");

/// The frame buffer object's picture of a menu whose 3D was drawn larger (`HighTarget`): where it
/// is still what it was when the 3D was drawn (`kept`) the larger 3D picture is taken, where the
/// game drew over it since (the text and the buttons) the frame's own picture, beside it as
/// `CANVAS_FS`.
pub(super) const MERGE_FS: &CStr = shader_text!(
    "#version 300 es
precision highp float;
in vec2 v_uv; in vec2 v_win; out vec4 result;
uniform sampler2D canvas; uniform sampler2D kept; uniform sampler2D high;
uniform sampler2D wash; uniform float bars; uniform float has_wash;
",
    beside_picture!(),
    "void main() {
    if (v_uv != clamp(v_uv, 0.0, 1.0)) {
        result = beside_picture();
        return;
    }
    ivec2 size = textureSize(canvas, 0);
    ivec2 source = min(ivec2(v_uv * vec2(size)), size - 1);
    vec2 half_texel = 0.5 / vec2(size);
    vec2 at = clamp(v_uv, half_texel, 1.0 - half_texel);
    if (texelFetch(canvas, source, 0) == texelFetch(kept, source, 0)) {
        result = vec4(texture(high, at).rgb, 1.0);
    } else {
        result = vec4(texture(canvas, at).rgb, 1.0);
    }
}
"
);

/// The frame buffer object's picture (red first), beside it as `CANVAS_FS`.
pub(super) const TARGET_FS: &CStr = picture_fs!("rgb");

/// The frame buffer object's picture stretched into a picture of `picture` pixels (the rear-view
/// mirror's): each pixel the frame's at its place scaled down in whole numbers, as the game's own
/// copy of the screen takes it, its alpha full, blue first as the game's textures are; the
/// picture's rows top first, the frame buffer object's bottom first.
pub(super) const STRETCH_FS: &CStr = shader_text!(
    "#version 300 es
precision highp float; precision highp int;
in vec2 v_uv; out vec4 result;
uniform sampler2D frame; uniform vec2 picture;
",
    include_str!("../shaders/stretch_rules.glsl"),
    "void main() {
    ivec2 from = textureSize(frame, 0);
    ivec2 source = stretch_source(ivec2(gl_FragCoord.xy), from, ivec2(picture));
    result = vec4(texelFetch(frame, ivec2(source.x, from.y - 1 - source.y), 0).bgr, 1.0);
}
"
);

/// A 3D drawn smaller than the screen enlarged over it with sharp scaling: each screen pixel
/// reads the four pixels of the small picture around `sharp_position` (the picture is the
/// corner of its texture, `sizes` the screen's width and height then its own) and takes their
/// bilinear mean. The same place in the picture's rows as the screen pixel has in the target's, as
/// the picture and the target both are frame buffer objects.
pub(super) const SHARP_FS: &CStr = shader_text!(
    "#version 300 es
precision highp float; precision highp int;
out vec4 result;
uniform sampler2D small_picture; uniform vec4 sizes;
",
    include_str!("../shaders/sharp_rules.glsl"),
    "void main() {
    vec2 place = sharp_position(floor(gl_FragCoord.xy), sizes.xy, sizes.zw) - 0.5;
    ivec2 first = ivec2(floor(place));
    vec2 across = place - vec2(first);
    ivec2 last = ivec2(sizes.zw) - 1;
    ivec2 a = clamp(first, ivec2(0), last);
    ivec2 b = clamp(first + 1, ivec2(0), last);
    vec4 low = mix(texelFetch(small_picture, a, 0), texelFetch(small_picture, ivec2(b.x, a.y), 0), across.x);
    vec4 high = mix(texelFetch(small_picture, ivec2(a.x, b.y), 0), texelFetch(small_picture, b, 0), across.x);
    result = mix(low, high, across.y);
}
"
);

/// The frame buffer object's picture copied as it is, pixel for pixel, into a target of the same
/// size (the colour a multisampled 3D draw starts from).
pub(super) const COPY_FS: &CStr = c"#version 300 es
precision highp float;
out vec4 result; uniform sampler2D frame;
void main() {
    result = texelFetch(frame, ivec2(gl_FragCoord.xy), 0);
}
";

/// A rectangle of the atlas at whole pixels of the screen: the corner's place on the screen in
/// pixels and its atlas texel, and the first texel of its palette (x of at most -2: a solid
/// colour).
pub(super) const LAYER2D_VS: &CStr = c"#version 300 es
layout(location=0) in vec4 corner;
layout(location=1) in vec2 palette;
uniform vec2 size;
out highp vec2 v_texel;
flat out highp vec2 v_palette;
void main() {
    gl_Position = vec4(corner.x / size.x * 2.0 - 1.0, 1.0 - corner.y / size.y * 2.0, 0.0, 1.0);
    v_texel = corner.zw;
    v_palette = palette;
}
";

/// The atlas' texel of the rectangle's pixel (`quad_pixel`). The palettes are a texture of their
/// own, not the atlas' first rows: they are rewritten every frame the highlighted font pulses,
/// and writing a texture the last frame still reads stalls the driver. The atlas holds the game's
/// bytes, blue first, and the target red first. The values reach 2048, which half precision
/// cannot tell apart: all of it is `highp`.
pub(super) const LAYER2D_FS: &CStr = shader_text!(
    "#version 300 es
precision highp float;
precision highp int;
in highp vec2 v_texel;
flat in highp vec2 v_palette;
out vec4 result;
uniform highp sampler2D atlas;
uniform highp sampler2D palettes;
vec4 atlas_texel(ivec2 at) { return texelFetch(atlas, at, 0).bgra; }
vec4 palette_texel(ivec2 at) { return texelFetch(palettes, at, 0).bgra; }
",
    include_str!("../shaders/quad_rules.glsl"),
    "void main() {
    result = quad_pixel(v_texel, v_palette);
}
"
);
