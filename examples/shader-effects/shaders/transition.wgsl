// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: MIT

// Burns one texture away along a noise pattern, with a glowing edge, to reveal another.

struct Uniforms {
    progress: f32,
    edge_width: f32,
    edge_color: vec4<f32>,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var before: texture_2d<f32>;
@group(0) @binding(2) var after: texture_2d<f32>;
@group(0) @binding(3) var linear: sampler;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2(1.0, 0.0));
    let c = hash(i + vec2(0.0, 1.0));
    let d = hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

@fragment
fn main(@location(0) uv: vec2<f32>, @location(1) pos: vec2<f32>) -> @location(0) vec4<f32> {
    let from_color = textureSample(before, linear, uv);
    let to_color = textureSample(after, linear, uv);
    let n = noise(pos / 18.0) * 0.65 + noise(pos / 5.0) * 0.35;
    let threshold = uniforms.progress * (1.0 + uniforms.edge_width * 2.0) - uniforms.edge_width;
    let revealed = 1.0 - smoothstep(threshold - 0.01, threshold + 0.01, n);
    let edge = 1.0 - smoothstep(0.0, uniforms.edge_width, abs(n - threshold));
    let color = mix(from_color, to_color, revealed);
    return mix(color, vec4(uniforms.edge_color.rgb, 1.0) * color.a, edge);
}
