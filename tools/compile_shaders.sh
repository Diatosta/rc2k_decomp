#!/usr/bin/env bash
# The renderer's shaders as SPIR-V, and from it as Metal's source for macOS (MSL, spirv-cross;
# its entry point is `main0`). Both committed, so that a build needs no shader compiler.
# The `*_rules.glsl` files (the pixel arithmetic, the 2D layer's rules) are `#include`d here and
# `include_str!`ed into the handheld's GL ES programs (`src/render/gles/sources.rs`): a rule is
# written once. Change one and run this script, then check the GL ES backend as well.
# MSL resources are numbered by their SPIR-V binding (`--msl-decoration-binding`), which is
# SDL's order on Metal: each stage's sampled textures and samplers, then uniform buffers, from
# [[texture(0)]], [[sampler(0)]], [[buffer(0)]]; the vertex buffer at [[buffer(14)]] (SDL's).
set -euo pipefail
cd "$(dirname "$0")/../src/render/shaders"
for s in scene.vert scene.frag overlay.vert overlay.frag merge.frag copy.frag nv12_y.frag nv12_uv.frag quad.vert quad.frag stretch.frag mip_down.frag sharp.frag; do
    glslc -O --target-env=vulkan1.0 "$s" -o "$s.spv"
    spirv-cross "$s.spv" --msl --msl-version 20100 --msl-decoration-binding --output "$s.msl"
done
