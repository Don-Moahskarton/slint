// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: MIT

// Snaps the content to a grid of square cells.

struct Uniforms {
    cell_size: f32,
    width: f32,
    height: f32,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var source_sampler: sampler;

@fragment
fn main(@location(1) pos: vec2<f32>) -> @location(0) vec4<f32> {
    let size = vec2(uniforms.width, uniforms.height);
    let cell = max(uniforms.cell_size, 1.0);
    let center = (floor(pos / cell) + 0.5) * cell;
    let color = textureSample(source, source_sampler, clamp(center, vec2(0.0), size) / size);
    // A faint gap between the cells.
    let inner = abs(pos - center) < vec2(cell * 0.5 - 0.6);
    let gap = select(0.75, 1.0, all(inner) || cell < 3.0);
    return color * gap;
}
