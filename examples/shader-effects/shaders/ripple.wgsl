// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: MIT

// Rings of waves that spread from `center` and refract the content.

struct Uniforms {
    time: f32,
    center: vec2<f32>,
    width: f32,
    height: f32,
    intensity: f32,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var source_sampler: sampler;

@fragment
fn main(@location(0) uv: vec2<f32>, @location(1) pos: vec2<f32>) -> @location(0) vec4<f32> {
    let delta = pos - uniforms.center;
    let dist = length(delta);
    let wave = sin(dist * 0.12 - uniforms.time * 0.006) * exp(-dist * 0.008) * uniforms.intensity;
    let direction = delta / max(dist, 0.001);
    let offset = direction * wave * 6.0 / vec2(uniforms.width, uniforms.height);
    let color = textureSample(source, source_sampler, uv + offset);
    // Brighten the crests and darken the troughs.
    return vec4(color.rgb * (1.0 + wave * 0.15), color.a);
}
