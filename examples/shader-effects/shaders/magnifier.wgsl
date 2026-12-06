// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: MIT

// A round lens that magnifies an element under it, which keeps rendering where it is.

struct Uniforms {
    center: vec2<f32>,
    radius: f32,
    zoom: f32,
    // The page's rectangle relative to the effect, which Slint fills in.
    page_rect: vec4<f32>,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var page: texture_2d<f32>;
@group(0) @binding(2) var page_sampler: sampler;

@fragment
fn main(@location(1) pos: vec2<f32>) -> @location(0) vec4<f32> {
    let delta = pos - uniforms.center;
    let dist = length(delta) / uniforms.radius;
    // Magnify most in the middle, like a convex lens.
    let bulge = mix(1.0 / uniforms.zoom, 1.0, dist * dist);
    let source_pos = uniforms.center + delta * bulge;
    let page_uv = (source_pos - uniforms.page_rect.xy) / uniforms.page_rect.zw;
    let color = textureSample(page, page_sampler, page_uv);

    let lens = 1.0 - smoothstep(0.97, 1.0, dist);
    let rim = smoothstep(0.88, 0.97, dist) * lens;
    let shadow = (1.0 - smoothstep(1.0, 1.15, dist)) * (1.0 - lens) * 0.35;
    let glass = mix(color, vec4(0.9, 0.95, 1.0, 1.0), rim * 0.7);
    return glass * lens + vec4(0.0, 0.0, 0.0, shadow);
}
