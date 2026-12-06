// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: MIT

// A classic plasma, generated without any texture, in a rounded rectangle.

struct Uniforms {
    time: f32,
    width: f32,
    height: f32,
    intensity: f32,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

@fragment
fn main(@location(1) pos: vec2<f32>) -> @location(0) vec4<f32> {
    let p = pos / 40.0;
    let t = uniforms.time * 0.001 * (0.3 + uniforms.intensity);
    let v = sin(p.x + t)
        + sin(p.y * 0.8 - t * 1.3)
        + sin((p.x + p.y) * 0.6 + t * 0.7)
        + sin(length(p - vec2(3.0, 2.0)) * 1.5 - t * 1.6);
    let rgb = 0.5 + 0.5 * cos(v * 1.4 + vec3(0.0, 2.1, 4.2));

    // Rounded corners, like the other cards.
    let half_size = vec2(uniforms.width, uniforms.height) * 0.5;
    let corner = abs(pos - half_size) - half_size + vec2(14.0);
    let distance = length(max(corner, vec2(0.0))) + min(max(corner.x, corner.y), 0.0) - 14.0;
    let alpha = clamp(0.5 - distance, 0.0, 1.0);
    return vec4(rgb * alpha, alpha);
}
