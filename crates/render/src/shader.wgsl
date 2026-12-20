struct Globals {
    matrix: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(3) var smp: sampler;
@group(1) @binding(0) var chunk: texture_2d<f32>;

// Half a texel of a 512 px chunk: chunk samples stay inside the chunk (the sampler repeats).
const CHUNK_EDGE: f32 = 0.5 / 512.0;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) style: vec4<u32>,
};

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) style: vec4<u32>,
) -> VsOut {
    var out: VsOut;
    out.pos = globals.matrix * vec4<f32>(pos, 0.0, 1.0);
    // Vertex colours are sRGB bytes; targets are sRGB, so blend in linear light.
    out.color = vec4<f32>(srgb_to_linear(color.rgb), color.a);
    out.uv = uv;
    out.style = style;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Sample up front: sampling must stay in uniform control flow.
    let ch = textureSample(chunk, smp, clamp(in.uv, vec2<f32>(CHUNK_EDGE), vec2<f32>(1.0 - CHUNK_EDGE)));
    var out: vec4<f32>;
    if in.style.x == 2u {
        // A painted land chunk (premultiplied, fog already painted in).
        out = ch;
    } else {
        out = vec4<f32>(in.color.rgb * in.color.a, in.color.a);
    }
    return out;
}
