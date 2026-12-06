// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: MIT

// A pulsing halo around the content, drawn into the `extend` margins.

struct Uniforms {
    time: f32,
    glow_color: vec4<f32>,
    intensity: f32,
    source_rect: vec4<f32>,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var source_sampler: sampler;

const SAMPLES: i32 = 24;

/// The source at `pos`, transparent outside of it.
fn sample_source(pos: vec2<f32>) -> vec4<f32> {
    let uv = (pos - uniforms.source_rect.xy) / uniforms.source_rect.zw;
    let inside = all(uv >= vec2(0.0)) && all(uv <= vec2(1.0));
    return textureSample(source, source_sampler, uv) * select(0.0, 1.0, inside);
}

@fragment
fn main(@location(1) pos: vec2<f32>) -> @location(0) vec4<f32> {
    let color = sample_source(pos);
    var halo = 0.0;
    for (var i = 0; i < SAMPLES; i++) {
        let angle = f32(i) * 6.2831853 / f32(SAMPLES);
        let direction = vec2(cos(angle), sin(angle));
        halo += sample_source(pos + direction * 8.0).a;
        halo += sample_source(pos + direction * 18.0).a * 0.6;
        halo += sample_source(pos + direction * 30.0).a * 0.3;
    }
    let pulse = 0.75 + 0.25 * sin(uniforms.time * 0.004);
    let strength = clamp(halo / f32(SAMPLES) * 0.9 * pulse * uniforms.intensity, 0.0, 1.0);
    let glow = vec4(uniforms.glow_color.rgb, 1.0) * strength;
    // The content stays on top of its glow.
    return color + glow * (1.0 - color.a);
}
