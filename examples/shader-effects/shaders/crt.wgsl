// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: MIT

// An old CRT screen: curved glass, scanlines, a vignette, and some flicker.

struct Uniforms {
    time: f32,
    intensity: f32,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var source_sampler: sampler;

@fragment
fn main(@location(0) uv: vec2<f32>, @location(1) pos: vec2<f32>) -> @location(0) vec4<f32> {
    // Bulge the picture out from the center.
    let centered = uv * 2.0 - 1.0;
    let curved = centered * (1.0 + dot(centered, centered) * 0.08 * uniforms.intensity);
    let sample_uv = curved * 0.5 + 0.5;
    let color = textureSample(source, source_sampler, sample_uv);
    let inside = all(sample_uv >= vec2(0.0)) && all(sample_uv <= vec2(1.0));
    let scanline = 0.82 + 0.18 * sin(pos.y * 3.14159 * 0.8 + uniforms.time * 0.01);
    let vignette = 1.0 - dot(centered, centered) * 0.35 * uniforms.intensity;
    let flicker = 0.97 + 0.03 * sin(uniforms.time * 0.05);
    let tint = vec3(0.9, 1.05, 0.95);
    let rgb = color.rgb * tint * mix(1.0, scanline, uniforms.intensity) * vignette * flicker;
    return select(vec4(0.0), vec4(rgb, color.a), inside);
}
